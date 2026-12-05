//! Opt-in fixed-tick movement over the prototype section's solid tiles.

use std::error::Error;
use std::fmt;
use std::time::Duration;

use tbc_generation::{Point, Section, SECTION_TILES};

use crate::movement::{move_with_walls, MovementError, Vec2, Wall};

/// Caller-selected movement values; no source runtime defaults are assumed.
#[derive(Clone, Copy, Debug)]
pub struct MovementConfig {
    /// Duration of exactly one simulation tick; must be nonzero.
    pub step: Duration,
    /// Width and height of a generated tile in cm.
    pub tile_size_cm: f64,
    /// Square footprint half-width in cm, from zero to half a tile inclusive.
    pub radius_cm: f64,
    /// Maximum speeds in cm/s; both must be finite and nonnegative.
    pub walk_speed_cm_s: f64,
    pub run_speed_cm_s: f64,
}

/// Selects which configured speed is applied for this tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gait {
    Walk,
    Run,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SectionMovementError {
    InvalidConfig,
    OutsideSection,
    Movement(MovementError),
    TickOverflow,
}

impl fmt::Display for SectionMovementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig => write!(f, "invalid fixed-step movement configuration"),
            Self::OutsideSection => write!(f, "starting footprint is outside the section"),
            Self::Movement(error) => write!(f, "movement error: {error}"),
            Self::TickOverflow => write!(f, "movement tick counter overflow"),
        }
    }
}

impl Error for SectionMovementError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Movement(error) => Some(error),
            _ => None,
        }
    }
}

impl From<MovementError> for SectionMovementError {
    fn from(error: MovementError) -> Self {
        Self::Movement(error)
    }
}

/// Player position over a snapshot of a generated section, unrelated to `Game`.
///
/// The section occupies `[0, SECTION_TILES * tile_size_cm]` on each axis.
/// Tile `(x, y)` occupies `[x*size, (x+1)*size]` by `[y*size, (y+1)*size]`;
/// X points east and Y north. Positions are square-footprint centres in cm.
/// Out-of-section space is solid, including at portals: transitions are not
/// implemented. Solid tiles are converted to walls once at construction.
#[derive(Clone, Debug)]
pub struct SectionMovement {
    config: MovementConfig,
    walls: Vec<Wall>,
    position: Vec2,
    tick: u64,
}

impl SectionMovement {
    /// Construct from a section and an initial centre position. An overlapping
    /// or out-of-bounds footprint is rejected; contact with walls is allowed.
    pub fn new(
        section: &Section,
        config: MovementConfig,
        position: Vec2,
    ) -> Result<Self, SectionMovementError> {
        let size = config.tile_size_cm;
        let radius = config.radius_cm;
        let seconds = config.step.as_secs_f64();
        let extent = size * SECTION_TILES as f64;
        let outer = extent + size;
        if config.step.is_zero()
            || !size.is_finite()
            || size <= 0.0
            || size / 2.0 == 0.0
            || !radius.is_finite()
            || radius < 0.0
            || radius > size / 2.0
            || !config.walk_speed_cm_s.is_finite()
            || config.walk_speed_cm_s < 0.0
            || !config.run_speed_cm_s.is_finite()
            || config.run_speed_cm_s < 0.0
            || !(config.walk_speed_cm_s * seconds).is_finite()
            || !(config.run_speed_cm_s * seconds).is_finite()
            || !outer.is_finite()
            || !(outer + radius).is_finite()
        {
            return Err(SectionMovementError::InvalidConfig);
        }
        if !position.x.is_finite() || !position.y.is_finite() {
            return Err(SectionMovementError::Movement(MovementError::InvalidInput));
        }
        if position.x < radius
            || position.y < radius
            || position.x > extent - radius
            || position.y > extent - radius
        {
            return Err(SectionMovementError::OutsideSection);
        }

        let mut walls = Vec::new();
        for y in 0..SECTION_TILES {
            let mut x = 0;
            while x < SECTION_TILES {
                if section.is_walkable(Point { x, y }) {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < SECTION_TILES && !section.is_walkable(Point { x, y }) {
                    x += 1;
                }
                walls.push(Wall::new(
                    Vec2::new(start as f64 * size, y as f64 * size),
                    Vec2::new(x as f64 * size, (y + 1) as f64 * size),
                )?);
            }
        }
        for (min, max) in [
            (Vec2::new(-size, -size), Vec2::new(0.0, outer)),
            (Vec2::new(extent, -size), Vec2::new(outer, outer)),
            (Vec2::new(0.0, -size), Vec2::new(extent, 0.0)),
            (Vec2::new(0.0, extent), Vec2::new(extent, outer)),
        ] {
            walls.push(Wall::new(min, max)?);
        }

        move_with_walls(position, Vec2::new(0.0, 0.0), 0.0, seconds, radius, &walls)?;
        Ok(Self {
            config,
            walls,
            position,
            tick: 0,
        })
    }

    /// Advance exactly one configured interval with one input, or leave state
    /// unchanged on error. Input is a dimensionless direction/magnitude.
    pub fn step(&mut self, input: Vec2, gait: Gait) -> Result<(), SectionMovementError> {
        let next_tick = self
            .tick
            .checked_add(1)
            .ok_or(SectionMovementError::TickOverflow)?;
        let speed = match gait {
            Gait::Walk => self.config.walk_speed_cm_s,
            Gait::Run => self.config.run_speed_cm_s,
        };
        let position = move_with_walls(
            self.position,
            input,
            speed,
            self.config.step.as_secs_f64(),
            self.config.radius_cm,
            &self.walls,
        )?;
        self.position = position;
        self.tick = next_tick;
        Ok(())
    }

    /// Number of successfully completed movement ticks.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Current section-local centre in cm.
    pub fn position(&self) -> Vec2 {
        self.position
    }

    /// The fixed interval and movement values used by this instance.
    pub fn config(&self) -> MovementConfig {
        self.config
    }

    pub(crate) fn in_section(
        &self,
        section: &Section,
        position: Vec2,
    ) -> Result<Self, SectionMovementError> {
        let mut next = Self::new(section, self.config, position)?;
        next.tick = self.tick;
        Ok(next)
    }
}
