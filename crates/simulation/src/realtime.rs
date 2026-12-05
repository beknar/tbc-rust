//! A fixed-tick, real-time prototype encounter. Rules are placeholders.

use std::error::Error;
use std::fmt;
use std::time::Duration;

use tbc_generation::{generate, PathError, Point, Section, Seeds, SECTION_TILES};

use crate::combat::{Attack, AttackInputs, CombatError, Health};
use crate::movement::Vec2;
use crate::section_movement::{Gait, MovementConfig, SectionMovement, SectionMovementError};
use crate::Status;

/// The prototype runs at 50 fixed updates per simulated second.
pub const STEP: Duration = Duration::from_millis(20);
/// Width of a generated tile in section-local centimetres.
pub const TILE_SIZE_CM: f64 = 300.0;
const PLAYER_SPEED: f64 = 376.70;
const ENEMY_SPEED: f64 = 240.0;
const REACH: f64 = 240.0;
const LOOT_REACH: f64 = 90.0;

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
    Navigation(PathError),
    EnemyUnreachable,
    Finished,
}

impl fmt::Display for RealtimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Movement(error) => write!(f, "movement: {error}"),
            Self::Combat(error) => write!(f, "combat: {error}"),
            Self::Navigation(error) => write!(f, "navigation: {error}"),
            Self::EnemyUnreachable => write!(f, "enemy cannot reach the player"),
            Self::Finished => write!(f, "encounter is finished; restart to play again"),
        }
    }
}

impl Error for RealtimeError {}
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

fn config(speed: f64) -> MovementConfig {
    MovementConfig {
        step: STEP,
        tile_size_cm: TILE_SIZE_CM,
        radius_cm: 36.0,
        walk_speed_cm_s: speed,
        run_speed_cm_s: speed,
    }
}

/// One generated section, player, enemy and loot; deterministic for tick inputs.
/// This is not a port of the source's enemy AI or combat balance.
#[derive(Clone, Debug)]
pub struct RealtimeGame {
    section: Section,
    player: SectionMovement,
    health: Health,
    enemy: Option<SectionMovement>,
    enemy_health: Health,
    waypoint: Option<Vec2>,
    enemy_cooldown: u32,
    attack: Option<Attack>,
    loot: Option<Vec2>,
    status: Status,
}

impl RealtimeGame {
    pub fn new(seeds: Seeds) -> Result<Self, RealtimeError> {
        let section = generate(seeds, (0, 0));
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
            health: Health::new(None)?,
            enemy: Some(enemy),
            enemy_health: Health::new(Some(30.0))?,
            waypoint: None,
            enemy_cooldown: 0,
            attack: None,
            loot: None,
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
    pub fn enemy(&self) -> Option<Vec2> {
        self.enemy.as_ref().map(SectionMovement::position)
    }
    pub fn enemy_health(&self) -> f64 {
        self.enemy_health.current()
    }
    pub fn loot(&self) -> Option<Vec2> {
        self.loot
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
        if input.attack && self.attack.is_none() {
            self.attack = Some(Attack::new(AttackInputs {
                clip_length: 0.6,
                start: None,
                end: None,
                hit: None,
                play_rate: 1.0,
                haste: 0.0,
            })?);
        }
        if let Some(attack) = &mut self.attack {
            let events = attack.advance(STEP.as_secs_f64())?;
            if events.finished {
                self.attack = None;
            }
            if events.hit && self.enemy_in_reach()? {
                self.enemy_health.apply_damage(10.0)?;
                if self.enemy_health.is_dead() {
                    self.loot = self.enemy.take().map(|enemy| enemy.position());
                }
            }
        }
        if let Some(loot) = self.loot {
            if distance(self.player(), loot) <= LOOT_REACH {
                self.loot = None;
                self.status = Status::Won;
                return Ok(());
            }
        }
        if self.enemy.is_some() {
            self.enemy_cooldown = self.enemy_cooldown.saturating_sub(1);
            if self.enemy_in_reach()? {
                self.waypoint = None;
                if self.enemy_cooldown == 0 {
                    self.health.apply_damage(8.0)?;
                    self.enemy_cooldown = 50;
                    if self.health.is_dead() {
                        self.status = Status::Dead;
                    }
                }
            } else {
                self.move_enemy()?;
            }
        }
        Ok(())
    }

    fn enemy_in_reach(&self) -> Result<bool, RealtimeError> {
        let Some(enemy) = self.enemy() else {
            return Ok(false);
        };
        if distance(self.player(), enemy) > REACH {
            return Ok(false);
        }
        let route = self
            .section
            .shortest_path(tile(enemy), tile(self.player()))?;
        Ok(route.is_some_and(|path| path.len() <= 2))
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
        self.enemy
            .as_mut()
            .expect("enemy exists")
            .step(Vec2::new(dx * scale, dy * scale), Gait::Run)?;
        if distance(self.enemy().expect("enemy exists"), target) < 1e-6 {
            self.waypoint = None;
        }
        Ok(())
    }
}
