//! Standalone health and player-attack timing rules; not wired into `Game`.

use std::error::Error;
use std::fmt;

/// Invalid input to the standalone combat model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatError {
    InvalidMaxHealth,
    InvalidDamage,
    InvalidTiming,
    InvalidElapsed,
}

impl fmt::Display for CombatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidMaxHealth => "maximum health must be finite and nonnegative",
            Self::InvalidDamage => "damage must be finite",
            Self::InvalidTiming => "attack timing must be finite with a positive rate and duration",
            Self::InvalidElapsed => "elapsed time must be finite and nonnegative",
        })
    }
}

impl Error for CombatError {}

/// Health after defenses have been resolved. Zero health is treated as dead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Health {
    max: f64,
    current: f64,
}

impl Health {
    /// Use the selected player's maximum, or the source's fallback of 100.
    pub fn new(player_max: Option<f64>) -> Result<Self, CombatError> {
        let max = player_max.unwrap_or(100.0);
        if !max.is_finite() || max < 0.0 {
            return Err(CombatError::InvalidMaxHealth);
        }
        Ok(Self { max, current: max })
    }

    pub fn max(&self) -> f64 {
        self.max
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }

    /// Apply finite, post-defense damage. Nonpositive damage and damage to a
    /// dead player have no effect.
    pub fn apply_damage(&mut self, amount: f64) -> Result<(), CombatError> {
        if !amount.is_finite() {
            return Err(CombatError::InvalidDamage);
        }
        if amount > 0.0 && !self.is_dead() {
            self.current = (self.current - amount).max(0.0);
        }
        Ok(())
    }
}

/// One selected clip's timing inputs, in seconds, and its rate modifiers.
/// Optional values represent missing entries in the source weapon arrays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackInputs {
    pub clip_length: f64,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub hit: Option<f64>,
    pub play_rate: f64,
    pub haste: f64,
}

/// Events emitted by one advance, with hit processed before completion.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AttackEvents {
    pub hit: bool,
    pub finished: bool,
}

/// A single attack timeline; callers decide whether an attack may start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attack {
    duration: f64,
    hit_time: f64,
    elapsed: f64,
    hit_done: bool,
    finished: bool,
}

impl Attack {
    /// Reject non-finite inputs, negative clip lengths, and nonpositive or
    /// non-finite computed rates/durations. Timestamps otherwise remain
    /// unrestricted; an invalid configured end falls back to the clip length.
    pub fn new(input: AttackInputs) -> Result<Self, CombatError> {
        if !input.clip_length.is_finite()
            || input.clip_length < 0.0
            || !input.play_rate.is_finite()
            || !input.haste.is_finite()
            || input.start.is_some_and(|v| !v.is_finite())
            || input.end.is_some_and(|v| !v.is_finite())
            || input.hit.is_some_and(|v| !v.is_finite())
        {
            return Err(CombatError::InvalidTiming);
        }
        let start = input.start.unwrap_or(0.0);
        let end = input
            .end
            .filter(|end| *end > start)
            .unwrap_or(input.clip_length);
        let rate = input.play_rate.max(0.1) * (1.0 + input.haste);
        let span = end - start;
        let duration = span / rate;
        if !rate.is_finite()
            || rate <= 0.0
            || !span.is_finite()
            || !duration.is_finite()
            || duration <= 0.0
        {
            return Err(CombatError::InvalidTiming);
        }
        let hit = input.hit.unwrap_or(start + span * 0.5);
        let relative_hit = (hit - start) / rate;
        if !hit.is_finite() || !relative_hit.is_finite() {
            return Err(CombatError::InvalidTiming);
        }
        // The source clamp returns 0.05 even when the duration is shorter.
        let hit_time = relative_hit.min(duration).max(0.05);
        Ok(Self {
            duration,
            hit_time,
            elapsed: 0.0,
            hit_done: false,
            finished: false,
        })
    }

    pub fn duration(&self) -> f64 {
        self.duration
    }

    pub fn hit_time(&self) -> f64 {
        self.hit_time
    }

    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Advance by finite nonnegative seconds. An oversized tick may emit both
    /// events; subsequent ticks are no-ops. Errors leave the state unchanged.
    pub fn advance(&mut self, delta: f64) -> Result<AttackEvents, CombatError> {
        if !delta.is_finite() || delta < 0.0 {
            return Err(CombatError::InvalidElapsed);
        }
        if self.finished {
            return Ok(AttackEvents::default());
        }
        let elapsed = self.elapsed + delta;
        let hit = !self.hit_done && elapsed >= self.hit_time;
        let finished = elapsed >= self.duration;
        self.hit_done |= hit;
        self.finished = finished;
        self.elapsed = elapsed.min(self.duration);
        Ok(AttackEvents { hit, finished })
    }
}
