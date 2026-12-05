//! Source-informed, single-foe enemy combat decisions without movement or rendering.

use std::error::Error;
use std::fmt;

use crate::combat::{Attack, AttackInputs, CombatError, Health};

/// Measured or explicitly provisional runtime settings, in centimetres and seconds.
#[derive(Clone, Copy, Debug)]
pub struct EnemyConfig {
    pub max_health: f64,
    pub aggro_distance: f64,
    pub lose_distance: f64,
    pub reach: f64,
    pub clip_length: f64,
    pub hit_time: f64,
    pub attack_interval: f64,
    /// Hit reaction duration; source uses 0.3 without a hit clip.
    pub flinch_duration: f64,
}

/// Caller-supplied geometry and path information at the beginning of a tick.
/// `path_length` is the number of path tiles multiplied by the tile size;
/// `None` means no path. `gap` may be negative for overlapping footprints.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub target_alive: bool,
    pub distance: f64,
    pub gap: f64,
    pub vertical_span: f64,
    pub facing_dot: f64,
    pub same_tile: bool,
    pub path_length: Option<f64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyAction {
    Idle,
    Chase,
    Engaged,
    Swing,
    Stunned,
    Dead,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnemyTick {
    pub action: EnemyAction,
    pub attack_started: bool,
    pub hit: bool,
    pub attack_finished: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnemyError {
    InvalidConfig,
    InvalidObservation,
    InvalidElapsed,
    Combat(CombatError),
}

impl fmt::Display for EnemyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig => write!(f, "invalid enemy combat configuration"),
            Self::InvalidObservation => write!(f, "invalid enemy observation"),
            Self::InvalidElapsed => write!(f, "invalid elapsed time"),
            Self::Combat(error) => write!(f, "enemy combat: {error}"),
        }
    }
}

impl Error for EnemyError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Combat(error) => Some(error),
            _ => None,
        }
    }
}

impl From<CombatError> for EnemyError {
    fn from(error: CombatError) -> Self {
        Self::Combat(error)
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    config: EnemyConfig,
    health: Health,
    aggro: bool,
    attack: Option<Attack>,
    cooldown: f64,
    stun: f64,
}

impl Enemy {
    pub fn new(config: EnemyConfig) -> Result<Self, EnemyError> {
        if [
            config.max_health,
            config.aggro_distance,
            config.lose_distance,
            config.reach,
            config.clip_length,
            config.hit_time,
            config.attack_interval,
            config.flinch_duration,
        ]
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0)
            || config.max_health <= 0.0
            || !(config.reach + 30.0).is_finite()
        {
            return Err(EnemyError::InvalidConfig);
        }
        Self::make_attack(config).map_err(|_| EnemyError::InvalidConfig)?;
        Ok(Self {
            config,
            health: Health::new(Some(config.max_health))?,
            aggro: false,
            attack: None,
            cooldown: 0.0,
            stun: 0.0,
        })
    }

    fn make_attack(config: EnemyConfig) -> Result<Attack, CombatError> {
        Attack::new(AttackInputs {
            clip_length: config.clip_length,
            start: None,
            end: None,
            hit: Some(config.hit_time),
            play_rate: 1.0,
            haste: 0.0,
        })
    }

    pub fn health(&self) -> f64 {
        self.health.current()
    }
    pub fn is_aggro(&self) -> bool {
        self.aggro
    }
    pub fn is_dead(&self) -> bool {
        self.health.is_dead()
    }

    /// Apply already-resolved damage. Positive hits wake the enemy. Flinching
    /// cancels a swing and sets a minimum 0.45-second cooldown; death cancels both.
    pub fn damage(&mut self, amount: f64, flinch: bool) -> Result<(), EnemyError> {
        let was_dead = self.health.is_dead();
        self.health.apply_damage(amount)?;
        if amount <= 0.0 || was_dead {
            return Ok(());
        }
        if self.health.is_dead() {
            self.aggro = false;
            self.attack = None;
            self.stun = 0.0;
        } else {
            self.aggro = true;
            if flinch {
                self.attack = None;
                self.cooldown = self.cooldown.max(0.45);
                self.stun = self.config.flinch_duration;
            }
        }
        Ok(())
    }

    /// Advance exactly one supplied duration. Animation, facing, pursuit path,
    /// and damage application are performed by the caller.
    pub fn step(&mut self, dt: f64, observation: Observation) -> Result<EnemyTick, EnemyError> {
        if !dt.is_finite() || dt < 0.0 {
            return Err(EnemyError::InvalidElapsed);
        }
        if !observation.distance.is_finite()
            || observation.distance < 0.0
            || !(observation.distance * 2.0 + 1200.0).is_finite()
            || !observation.gap.is_finite()
            || !observation.vertical_span.is_finite()
            || observation.vertical_span < 0.0
            || !observation.facing_dot.is_finite()
            || !(-1.0..=1.0).contains(&observation.facing_dot)
            || observation
                .path_length
                .is_some_and(|p| !p.is_finite() || p < 0.0)
        {
            return Err(EnemyError::InvalidObservation);
        }
        let mut result = EnemyTick {
            action: EnemyAction::Idle,
            attack_started: false,
            hit: false,
            attack_finished: false,
        };
        if self.health.is_dead() {
            result.action = EnemyAction::Dead;
            return Ok(result);
        }
        self.cooldown = (self.cooldown - dt).max(0.0);
        if self.stun > 0.0 {
            self.stun = (self.stun - dt).max(0.0);
            result.action = EnemyAction::Stunned;
            return Ok(result);
        }
        if !observation.target_alive {
            self.aggro = false;
            self.attack = None;
            return Ok(result);
        }
        if let Some(attack) = &mut self.attack {
            result.action = EnemyAction::Swing;
            let events = attack.advance(dt)?;
            result.hit = events.hit
                && observation.gap <= self.config.reach + 30.0
                && observation.vertical_span < 260.0
                && observation.facing_dot > 0.3;
            if events.finished {
                result.attack_finished = true;
                self.attack = None;
                self.cooldown = self.config.attack_interval;
            }
            return Ok(result);
        }
        if !self.aggro {
            let path_ok = observation.same_tile
                || observation
                    .path_length
                    .is_some_and(|p| p <= observation.distance * 2.0 + 1200.0);
            if observation.distance > self.config.aggro_distance
                || observation.vertical_span > 300.0
                || !path_ok
            {
                return Ok(result);
            }
            self.aggro = true;
        }
        if observation.distance > self.config.lose_distance || observation.vertical_span > 400.0 {
            self.aggro = false;
            return Ok(result);
        }
        if observation.gap <= self.config.reach * 0.7 {
            result.action = EnemyAction::Engaged;
            if self.cooldown <= 0.0 && observation.facing_dot > 0.6 {
                self.attack = Some(Self::make_attack(self.config)?);
                result.attack_started = true;
                result.action = EnemyAction::Swing;
            }
        } else if observation.same_tile || observation.path_length.is_some() {
            result.action = EnemyAction::Chase;
        } else {
            self.aggro = false;
        }
        Ok(result)
    }
}
