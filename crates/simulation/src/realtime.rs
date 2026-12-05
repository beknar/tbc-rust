//! A fixed-tick, real-time prototype encounter. Rules are placeholders.

use std::error::Error;
use std::fmt;
use std::time::Duration;

use tbc_generation::{generate, PathError, Point, Section, Seeds, SECTION_TILES};

mod world;
pub use world::{RealtimeWorld, WorldError};

use crate::combat::{AttackInputs, CombatError, Health};
use crate::enemy::{Enemy, EnemyAction, EnemyConfig, EnemyError, Observation};
use crate::melee::{self, AttackController, DamageInputs, MeleeError, Strike, Target};
use crate::movement::Vec2;
use crate::section_movement::{Gait, MovementConfig, SectionMovement, SectionMovementError};
use crate::Status;

/// The prototype runs at 50 fixed updates per simulated second.
pub const STEP: Duration = Duration::from_millis(20);
/// Width of a generated tile in section-local centimetres.
pub const TILE_SIZE_CM: f64 = 300.0;
const PLAYER_SPEED: f64 = 376.70;
const ENEMY_SPEED: f64 = 240.0;
const PLAYER_REACH: f64 = 240.0;
const ACTOR_RADIUS: f64 = 36.0;
const LOOT_REACH: f64 = 90.0;
const AGGRO_DISTANCE: f64 = 1000.0;

/// One tick's movement and attack input. Holding attack repeats when ready.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub movement: Vec2,
    pub attack: bool,
}

#[derive(Debug)]
pub enum RealtimeError {
    Movement(SectionMovementError),
    Combat(CombatError),
    Melee(MeleeError),
    Enemy(EnemyError),
    Navigation(PathError),
    EnemyUnreachable,
    LootCountOverflow,
    Finished,
}

impl fmt::Display for RealtimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Movement(error) => write!(f, "movement: {error}"),
            Self::Combat(error) => write!(f, "combat: {error}"),
            Self::Melee(error) => write!(f, "melee: {error}"),
            Self::Enemy(error) => write!(f, "enemy: {error}"),
            Self::Navigation(error) => write!(f, "navigation: {error}"),
            Self::EnemyUnreachable => write!(f, "enemy cannot reach the player"),
            Self::LootCountOverflow => write!(f, "loot count overflow"),
            Self::Finished => write!(f, "encounter is finished; restart to play again"),
        }
    }
}

impl Error for RealtimeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Movement(error) => Some(error),
            Self::Combat(error) => Some(error),
            Self::Melee(error) => Some(error),
            Self::Enemy(error) => Some(error),
            Self::Navigation(error) => Some(error),
            Self::EnemyUnreachable | Self::LootCountOverflow | Self::Finished => None,
        }
    }
}
impl From<SectionMovementError> for RealtimeError {
    fn from(error: SectionMovementError) -> Self {
        Self::Movement(error)
    }
}
impl From<CombatError> for RealtimeError {
    fn from(error: CombatError) -> Self {
        Self::Combat(error)
    }
}
impl From<MeleeError> for RealtimeError {
    fn from(error: MeleeError) -> Self {
        Self::Melee(error)
    }
}
impl From<EnemyError> for RealtimeError {
    fn from(error: EnemyError) -> Self {
        Self::Enemy(error)
    }
}
impl From<PathError> for RealtimeError {
    fn from(error: PathError) -> Self {
        Self::Navigation(error)
    }
}

fn centre(point: Point) -> Vec2 {
    Vec2::new(
        (point.x as f64 + 0.5) * TILE_SIZE_CM,
        (point.y as f64 + 0.5) * TILE_SIZE_CM,
    )
}

fn tile(position: Vec2) -> Point {
    Point {
        x: ((position.x / TILE_SIZE_CM) as usize).min(SECTION_TILES - 1),
        y: ((position.y / TILE_SIZE_CM) as usize).min(SECTION_TILES - 1),
    }
}

fn distance(a: Vec2, b: Vec2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn direction(value: Vec2) -> Option<Vec2> {
    let largest = value.x.abs().max(value.y.abs());
    if largest == 0.0 {
        return None;
    }
    let x = value.x / largest;
    let y = value.y / largest;
    let length = x.hypot(y);
    Some(Vec2::new(x / length, y / length))
}

fn config(speed: f64) -> MovementConfig {
    MovementConfig {
        step: STEP,
        tile_size_cm: TILE_SIZE_CM,
        radius_cm: ACTOR_RADIUS,
        walk_speed_cm_s: speed,
        run_speed_cm_s: speed,
    }
}

/// Provisional enemy inputs; asset-derived Rat measurements are not available.
pub fn prototype_enemy_config() -> EnemyConfig {
    EnemyConfig {
        max_health: 30.0,
        aggro_distance: AGGRO_DISTANCE,
        lose_distance: 2200.0,
        reach: 100.0,
        clip_length: 1.0,
        hit_time: 0.45,
        attack_interval: 1.6,
        flinch_duration: 0.3,
    }
}

/// One generated section, player, enemy and loot; deterministic for tick inputs.
/// This is not a port of the source's enemy AI or combat balance.
#[derive(Clone, Debug)]
pub struct RealtimeGame {
    section: Section,
    player: SectionMovement,
    facing: Vec2,
    health: Health,
    enemy_motion: Option<SectionMovement>,
    enemy_combat: Enemy,
    enemy_aggro_distance: f64,
    enemy_action: EnemyAction,
    waypoint: Option<Vec2>,
    attacks: AttackController,
    loot: Option<Vec2>,
    loot_collected: u64,
    winning_loot: bool,
    status: Status,
}

impl RealtimeGame {
    pub fn new(seeds: Seeds) -> Result<Self, RealtimeError> {
        Self::with_enemy_config(seeds, prototype_enemy_config())
    }

    /// Create an encounter with explicit enemy combat inputs.
    pub fn with_enemy_config(
        seeds: Seeds,
        enemy_config: EnemyConfig,
    ) -> Result<Self, RealtimeError> {
        Self::in_section(seeds, (0, 0), enemy_config, true)
    }

    fn in_section(
        seeds: Seeds,
        coord: (i32, i32),
        enemy_config: EnemyConfig,
        winning_loot: bool,
    ) -> Result<Self, RealtimeError> {
        let section = generate(seeds, coord);
        let player = SectionMovement::new(
            &section,
            config(PLAYER_SPEED),
            centre(section.rooms[24].lane),
        )?;
        let enemy = SectionMovement::new(
            &section,
            config(ENEMY_SPEED),
            centre(section.rooms[25].lane),
        )?;
        Ok(Self {
            section,
            player,
            facing: Vec2::new(1.0, 0.0),
            health: Health::new(None)?,
            enemy_motion: Some(enemy),
            enemy_combat: Enemy::new(enemy_config)?,
            enemy_aggro_distance: enemy_config.aggro_distance,
            enemy_action: EnemyAction::Idle,
            waypoint: None,
            attacks: AttackController::new(),
            loot: None,
            loot_collected: 0,
            winning_loot,
            status: Status::Playing,
        })
    }

    pub fn section(&self) -> &Section {
        &self.section
    }
    pub fn player(&self) -> Vec2 {
        self.player.position()
    }
    pub fn health(&self) -> f64 {
        self.health.current()
    }
    /// Last nonzero movement direction, or the target selected when an attack starts.
    pub fn facing(&self) -> Vec2 {
        self.facing
    }
    pub fn enemy(&self) -> Option<Vec2> {
        self.enemy_motion.as_ref().map(SectionMovement::position)
    }
    pub fn enemy_health(&self) -> f64 {
        self.enemy_combat.health()
    }
    /// The enemy's last fixed-tick decision, including death.
    pub fn enemy_action(&self) -> EnemyAction {
        self.enemy_action
    }
    /// Whether the player's current attack timeline is active.
    pub fn is_attacking(&self) -> bool {
        self.attacks.is_attacking()
    }
    pub fn loot(&self) -> Option<Vec2> {
        self.loot
    }
    /// Number of prototype loot pickups in the current run.
    pub fn loot_collected(&self) -> u64 {
        self.loot_collected
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn tick(&self) -> u64 {
        self.player.tick()
    }

    /// Apply one tick. Any returned error must halt the caller; a failed tick
    /// can have partially advanced the encounter.
    pub fn step(&mut self, input: Input) -> Result<(), RealtimeError> {
        if self.status != Status::Playing {
            return Err(RealtimeError::Finished);
        }
        self.player.step(input.movement, Gait::Run)?;
        if let Some(direction) = direction(input.movement) {
            self.facing = direction;
        }
        if input.attack {
            let started = self.attacks.start(
                "prototype-sword",
                AttackInputs {
                    clip_length: 0.6,
                    start: None,
                    end: None,
                    hit: None,
                    play_rate: 1.0,
                    haste: 0.0,
                },
                0.0,
                true,
            )?;
            if started {
                self.aim_at_enemy();
            }
        }
        let events = self.attacks.advance(STEP.as_secs_f64())?;
        if events.hit && self.player_hits_enemy()? {
            let damage = melee::damage(DamageInputs {
                weapon_damage: 10.0,
                melee_bonus: 0.0,
                other_multiplier: 1.0,
                mana_blade_bonus: 0.0,
            })?;
            self.enemy_combat.damage(damage, true)?;
            if self.enemy_combat.is_dead() {
                self.loot = self.enemy_motion.take().map(|enemy| enemy.position());
                self.enemy_action = EnemyAction::Dead;
            }
        }
        if let Some(loot) = self.loot {
            if distance(self.player(), loot) <= LOOT_REACH {
                self.loot_collected = self
                    .loot_collected
                    .checked_add(1)
                    .ok_or(RealtimeError::LootCountOverflow)?;
                self.loot = None;
                if self.winning_loot {
                    self.status = Status::Won;
                    return Ok(());
                }
            }
        }

        if let Some(enemy) = self.enemy() {
            let player = self.player();
            let distance = distance(enemy, player);
            let from = tile(enemy);
            let to = tile(player);
            let path = if distance <= self.enemy_aggro_distance || self.enemy_combat.is_aggro() {
                self.section.shortest_path(from, to)?
            } else {
                None
            };
            let observation = Observation {
                target_alive: !self.health.is_dead(),
                distance,
                gap: distance - 2.0 * ACTOR_RADIUS,
                vertical_span: 0.0,
                facing_dot: if distance > 0.0 { 1.0 } else { 0.0 },
                same_tile: from == to,
                path_length: path.as_ref().map(|p| p.len() as f64 * TILE_SIZE_CM),
            };
            let result = self.enemy_combat.step(STEP.as_secs_f64(), observation)?;
            self.enemy_action = result.action;
            if result.hit {
                self.health.apply_damage(8.0)?;
                if self.health.is_dead() {
                    self.attacks.interrupt();
                    self.status = Status::Dead;
                }
            }
            if result.action == EnemyAction::Chase {
                self.move_enemy()?;
            } else {
                self.waypoint = None;
            }
        }
        Ok(())
    }

    fn aim_at_enemy(&mut self) {
        let Some(enemy) = self.enemy() else {
            return;
        };
        let player = self.player();
        let offset = Vec2::new(enemy.x - player.x, enemy.y - player.y);
        let gap = distance(player, enemy) - ACTOR_RADIUS;
        if let Some(aim) = direction(offset) {
            let dot = aim.x * self.facing.x + aim.y * self.facing.y;
            if gap < PLAYER_REACH + 160.0 && dot > -0.2 {
                self.facing = aim;
            }
        }
    }

    fn player_hits_enemy(&self) -> Result<bool, RealtimeError> {
        let Some(enemy) = self.enemy() else {
            return Ok(false);
        };
        Ok(melee::hits(
            Strike {
                position: self.player(),
                facing: self.facing,
                reach: PLAYER_REACH,
                arc_degrees: 90.0,
            },
            Target {
                position: enemy,
                radius: ACTOR_RADIUS,
                vertical_span: 0.0,
                alive: !self.enemy_combat.is_dead(),
            },
        )?)
    }

    fn move_enemy(&mut self) -> Result<(), RealtimeError> {
        let enemy_pos = self.enemy().expect("enemy exists");
        if self.waypoint.is_none() {
            let path = self
                .section
                .shortest_path(tile(enemy_pos), tile(self.player()))?
                .ok_or(RealtimeError::EnemyUnreachable)?;
            self.waypoint = Some(if path.len() > 1 {
                centre(path[1])
            } else {
                self.player()
            });
        }
        let target = self.waypoint.expect("waypoint was set");
        let dx = target.x - enemy_pos.x;
        let dy = target.y - enemy_pos.y;
        let length = dx.hypot(dy);
        let max_distance = ENEMY_SPEED * STEP.as_secs_f64();
        let scale = if length > max_distance {
            1.0 / length
        } else {
            1.0 / max_distance
        };
        self.enemy_motion
            .as_mut()
            .expect("enemy exists")
            .step(Vec2::new(dx * scale, dy * scale), Gait::Run)?;
        if distance(self.enemy().expect("enemy exists"), target) < 1e-6 {
            self.waypoint = None;
        }

        Ok(())
    }
}
