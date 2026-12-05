//! Engine-independent, source-informed player melee rules.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use crate::combat::{Attack, AttackEvents, AttackInputs, CombatError};
use crate::movement::Vec2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeleeError {
    InvalidGeometry,
    InvalidWeapon,
    InvalidDamage,
    InvalidElapsed,
    Combat(CombatError),
}

impl fmt::Display for MeleeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeometry => write!(f, "invalid melee targeting geometry"),
            Self::InvalidWeapon => write!(f, "invalid weapon identifier or cooldown"),
            Self::InvalidDamage => write!(f, "invalid or overflowing melee damage"),
            Self::InvalidElapsed => write!(f, "invalid or overflowing elapsed time"),
            Self::Combat(error) => write!(f, "attack timing: {error}"),
        }
    }
}

/// Explicitly resolved inputs to the source melee damage formula. The caller
/// combines all other multiplicative effects into `other_multiplier`.
#[derive(Clone, Copy, Debug)]
pub struct DamageInputs {
    pub weapon_damage: f64,
    pub melee_bonus: f64,
    pub other_multiplier: f64,
    pub mana_blade_bonus: f64,
}

/// Compute pre-defense damage. This does not resolve equipment, type bonuses,
/// status effects, durability, or consume mana.
pub fn damage(input: DamageInputs) -> Result<f64, MeleeError> {
    if !input.weapon_damage.is_finite()
        || input.weapon_damage < 0.0
        || !input.melee_bonus.is_finite()
        || input.melee_bonus < -1.0
        || !input.other_multiplier.is_finite()
        || input.other_multiplier < 0.0
        || !input.mana_blade_bonus.is_finite()
        || input.mana_blade_bonus < 0.0
    {
        return Err(MeleeError::InvalidDamage);
    }
    let result = input.weapon_damage * (1.0 + input.melee_bonus) * input.other_multiplier
        + input.mana_blade_bonus;
    if !result.is_finite() {
        return Err(MeleeError::InvalidDamage);
    }
    Ok(result)
}

impl Error for MeleeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Combat(error) => Some(error),
            _ => None,
        }
    }
}

impl From<CombatError> for MeleeError {
    fn from(error: CombatError) -> Self {
        Self::Combat(error)
    }
}

/// Player position and facing in the section plane, and weapon reach and arc.
/// Coordinates and reach are cm; arc is the full angle in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub position: Vec2,
    pub facing: Vec2,
    pub reach: f64,
    pub arc_degrees: f64,
}

/// A potential target's centre, horizontal radius and vertical span from the
/// attacker's height, in cm. Dead targets cannot be hit.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub position: Vec2,
    pub radius: f64,
    pub vertical_span: f64,
    pub alive: bool,
}

/// Test one target as `RDCombat::Strike` does, without visibility or effects.
/// A finite nonzero facing is required. Invalid arithmetic is an error.
pub fn hits(strike: Strike, target: Target) -> Result<bool, MeleeError> {
    let values = [
        strike.position.x,
        strike.position.y,
        strike.facing.x,
        strike.facing.y,
        strike.reach,
        strike.arc_degrees,
        target.position.x,
        target.position.y,
        target.radius,
        target.vertical_span,
    ];
    if values.iter().any(|value| !value.is_finite())
        || strike.reach < 0.0
        || !(0.0..=360.0).contains(&strike.arc_degrees)
        || target.radius < 0.0
        || target.vertical_span < 0.0
    {
        return Err(MeleeError::InvalidGeometry);
    }
    let largest = strike.facing.x.abs().max(strike.facing.y.abs());
    if largest == 0.0 {
        return Err(MeleeError::InvalidGeometry);
    }
    let fx = strike.facing.x / largest;
    let fy = strike.facing.y / largest;
    let flen = fx.hypot(fy);
    let dx = target.position.x - strike.position.x;
    let dy = target.position.y - strike.position.y;
    let distance = dx.hypot(dy);
    let gap = distance - target.radius;
    if !distance.is_finite() || !gap.is_finite() {
        return Err(MeleeError::InvalidGeometry);
    }
    if !target.alive || gap > strike.reach || target.vertical_span > 260.0 {
        return Ok(false);
    }
    if gap <= 40.0 {
        return Ok(true);
    }
    let dot = (dx / distance) * (fx / flen) + (dy / distance) * (fy / flen);
    Ok(dot >= (strike.arc_degrees.to_radians() * 0.5).cos())
}

/// Timing gate for attacks and per-weapon cooldowns. Time is simulation time;
/// the caller supplies other eligibility (life, roll, blocking, etc.).
#[derive(Clone, Debug, Default)]
pub struct AttackController {
    elapsed: f64,
    active: Option<Attack>,
    ready_at: BTreeMap<String, f64>,
}

impl AttackController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_attacking(&self) -> bool {
        self.active.is_some()
    }

    /// Attempt to begin an attack. A refused attempt does not consume cooldown.
    /// Weapon IDs are stable caller-owned identifiers, not display names.
    pub fn start(
        &mut self,
        weapon: &str,
        timing: AttackInputs,
        cooldown: f64,
        eligible: bool,
    ) -> Result<bool, MeleeError> {
        if weapon.trim().is_empty() || !cooldown.is_finite() || cooldown < 0.0 {
            return Err(MeleeError::InvalidWeapon);
        }
        let attack = Attack::new(timing)?;
        let ready_at = self.elapsed + cooldown;
        if !ready_at.is_finite() {
            return Err(MeleeError::InvalidWeapon);
        }
        if !eligible
            || self.active.is_some()
            || self
                .ready_at
                .get(weapon)
                .is_some_and(|ready| *ready > self.elapsed)
        {
            return Ok(false);
        }
        self.active = Some(attack);
        if cooldown > 0.0 {
            self.ready_at.insert(weapon.to_owned(), ready_at);
        } else {
            self.ready_at.remove(weapon);
        }
        Ok(true)
    }

    /// Advance the clock and active attack. Hit is emitted before finish.
    pub fn advance(&mut self, delta: f64) -> Result<AttackEvents, MeleeError> {
        let elapsed = self.elapsed + delta;
        if !delta.is_finite() || delta < 0.0 || !elapsed.is_finite() {
            return Err(MeleeError::InvalidElapsed);
        }
        let events = if let Some(attack) = &mut self.active {
            attack.advance(delta)?
        } else {
            AttackEvents::default()
        };
        if events.finished {
            self.active = None;
        }
        self.elapsed = elapsed;
        Ok(events)
    }

    /// Interrupt an attack; a weapon cooldown already started is retained.
    pub fn interrupt(&mut self) {
        self.active = None;
    }
}
