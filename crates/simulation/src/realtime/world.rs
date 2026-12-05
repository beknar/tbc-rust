use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use tbc_data::{Consumable, ConsumableTable, ConsumableTiers};
use tbc_generation::{Point, PortalError, Seeds, Stream, SECTION_TILES};

use super::{
    centre, prototype_enemy_config, tile, EnemyConfig, Input, RealtimeError, RealtimeGame,
    ACTOR_RADIUS, TILE_SIZE_CM,
};
use crate::inventory::{ConsumableInventory, InventoryError};
use crate::loot::{ConsumablePool, LootError};
use crate::Status;

/// Failure to advance the world or move through a portal.
#[derive(Debug)]
pub enum WorldError {
    Game(RealtimeError),
    Portal(PortalError),
    NotAtPortal,
    MismatchedPortal,
    Loot(LootError),
    Inventory(InventoryError),
    MissingDrop,
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Game(error) => write!(f, "world simulation: {error}"),
            Self::Portal(error) => write!(f, "portal: {error}"),
            Self::NotAtPortal => write!(f, "player is not on the selected portal tile"),
            Self::MismatchedPortal => write!(f, "neighbor has no matching open portal"),
            Self::Loot(error) => write!(f, "consumable loot: {error}"),
            Self::Inventory(error) => write!(f, "inventory: {error}"),
            Self::MissingDrop => write!(f, "collected loot has no selected consumable"),
        }
    }
}

impl Error for WorldError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Game(error) => Some(error),
            Self::Portal(error) => Some(error),
            Self::Loot(error) => Some(error),
            Self::Inventory(error) => Some(error),
            Self::NotAtPortal | Self::MismatchedPortal | Self::MissingDrop => None,
        }
    }
}

/// Engine-independent multi-section prototype; inactive sections are paused.
#[derive(Clone, Debug)]
pub struct RealtimeWorld {
    seeds: Seeds,
    enemy_config: EnemyConfig,
    coord: (i32, i32),
    current: RealtimeGame,
    visited: BTreeMap<(i32, i32), RealtimeGame>,
    consumables: Option<ConsumableDrops>,
}

#[derive(Clone, Debug)]
struct ConsumableDrops {
    table: Arc<ConsumableTable>,
    tiers: Arc<ConsumableTiers>,
    tier: u32,
    random: Stream,
    pending: BTreeMap<(i32, i32), Consumable>,
    inventory: ConsumableInventory,
}

impl RealtimeWorld {
    /// Start a world with the provisional enemy settings.
    pub fn new(seeds: Seeds) -> Result<Self, RealtimeError> {
        Self::with_enemy_config(seeds, prototype_enemy_config())
    }

    /// Start a world with explicit enemy combat settings.
    pub fn with_enemy_config(
        seeds: Seeds,
        enemy_config: EnemyConfig,
    ) -> Result<Self, RealtimeError> {
        Ok(Self {
            seeds,
            enemy_config,
            coord: (0, 0),
            current: RealtimeGame::in_section(seeds, (0, 0), enemy_config, false)?,
            visited: BTreeMap::new(),
            consumables: None,
        })
    }

    /// Opt in to prototype consumable drops using validated source-format tables.
    pub fn with_consumable_drops(
        seeds: Seeds,
        enemy_config: EnemyConfig,
        table: ConsumableTable,
        tiers: ConsumableTiers,
        tier: u32,
        loot_seed: u64,
    ) -> Result<Self, WorldError> {
        ConsumablePool::new(&table, &tiers, tier).map_err(WorldError::Loot)?;
        let mut world = Self::with_enemy_config(seeds, enemy_config).map_err(WorldError::Game)?;
        world.consumables = Some(ConsumableDrops {
            table: Arc::new(table),
            tiers: Arc::new(tiers),
            tier,
            random: Stream::new(loot_seed),
            pending: BTreeMap::new(),
            inventory: ConsumableInventory::default(),
        });
        Ok(world)
    }

    /// Inventory in opt-in consumable mode, otherwise `None`.
    pub fn inventory(&self) -> Option<&ConsumableInventory> {
        self.consumables.as_ref().map(|drops| &drops.inventory)
    }

    /// Selected consumable at the current section's visible loot, if any.
    pub fn loot_item(&self) -> Option<&str> {
        self.consumables
            .as_ref()?
            .pending
            .get(&self.coord)
            .map(|item| item.name.as_str())
    }

    pub fn coord(&self) -> (i32, i32) {
        self.coord
    }

    pub fn current(&self) -> &RealtimeGame {
        &self.current
    }

    pub fn visited_count(&self) -> usize {
        self.visited.len() + 1
    }

    /// Apply one fixed tick, crossing an open edge when movement reaches it.
    /// As with the underlying encounter, an error can follow a partial tick.
    pub fn step(&mut self, input: Input) -> Result<(), WorldError> {
        let was_alive = self.current.enemy().is_some();
        let previous_count = self.current.loot_collected();
        self.current.step(input).map_err(WorldError::Game)?;
        if let Some(drops) = &mut self.consumables {
            if was_alive && self.current.enemy().is_none() {
                let pool = ConsumablePool::new(&drops.table, &drops.tiers, drops.tier)
                    .map_err(WorldError::Loot)?;
                drops
                    .pending
                    .insert(self.coord, pool.draw(&mut drops.random).clone());
            }
            if self.current.loot_collected() != previous_count {
                let item = drops
                    .pending
                    .get(&self.coord)
                    .ok_or(WorldError::MissingDrop)?;
                drops
                    .inventory
                    .add(item, 1)
                    .map_err(WorldError::Inventory)?;
                drops.pending.remove(&self.coord);
            }
        }
        if self.current.status != Status::Playing {
            return Ok(());
        }
        let player = self.current.player();
        let portal = tile(player);
        let last = SECTION_TILES - 1;
        let extent = SECTION_TILES as f64 * TILE_SIZE_CM;
        let outward = (portal.x == 0 && input.movement.x < 0.0 && player.x <= ACTOR_RADIUS)
            || (portal.x == last && input.movement.x > 0.0 && player.x >= extent - ACTOR_RADIUS)
            || (portal.y == 0 && input.movement.y < 0.0 && player.y <= ACTOR_RADIUS)
            || (portal.y == last && input.movement.y > 0.0 && player.y >= extent - ACTOR_RADIUS);
        if outward && self.current.section.portals.contains(&portal) {
            self.enter_portal(portal)?;
        }
        Ok(())
    }

    /// Enter an adjacent section from the player's current portal tile.
    /// Errors leave the current section and stored state unchanged.
    pub fn enter_portal(&mut self, portal: Point) -> Result<(), WorldError> {
        if self.current.status != Status::Playing {
            return Err(WorldError::Game(RealtimeError::Finished));
        }
        let destination = self
            .current
            .section
            .portal_destination(self.coord, portal)
            .map_err(WorldError::Portal)?;
        if tile(self.current.player()) != portal {
            return Err(WorldError::NotAtPortal);
        }
        let mut next = match self.visited.get(&destination.section) {
            Some(section) => section.clone(),
            None => {
                RealtimeGame::in_section(self.seeds, destination.section, self.enemy_config, false)
                    .map_err(WorldError::Game)?
            }
        };
        if !destination.matches(&next.section) {
            return Err(WorldError::MismatchedPortal);
        }
        next.player = self
            .current
            .player
            .in_section(&next.section, centre(destination.portal))
            .map_err(|error| WorldError::Game(RealtimeError::Movement(error)))?;
        next.facing = self.current.facing;
        next.health = self.current.health;
        next.attacks = self.current.attacks.clone();
        next.loot_collected = self.current.loot_collected;
        next.status = self.current.status;
        self.visited.remove(&destination.section);
        let previous = std::mem::replace(&mut self.current, next);
        self.visited.insert(self.coord, previous);
        self.coord = destination.section;
        Ok(())
    }
}
