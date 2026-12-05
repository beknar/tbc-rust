//! A standalone, kinematic 2D movement approximation; not connected to `Game`.

use std::error::Error;
use std::fmt;

/// A point or vector in the horizontal plane, measured in centimetres for positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    /// Create a vector; validity is checked by the operation that consumes it.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// A solid, axis-aligned rectangle in centimetres. Its edges must have positive length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    min: Vec2,
    max: Vec2,
}

impl Wall {
    /// Construct a wall with finite, strictly increasing bounds in centimetres.
    pub fn new(min: Vec2, max: Vec2) -> Result<Self, MovementError> {
        if !min.finite() || !max.finite() || min.x >= max.x || min.y >= max.y {
            return Err(MovementError::InvalidWall);
        }
        Ok(Self { min, max })
    }

    fn expanded(self, radius: f64) -> Result<Self, MovementError> {
        let min = Vec2::new(self.min.x - radius, self.min.y - radius);
        let max = Vec2::new(self.max.x + radius, self.max.y + radius);
        if !min.finite() || !max.finite() {
            return Err(MovementError::OutOfRange);
        }
        Ok(Self { min, max })
    }

    fn contains_interior(self, point: Vec2) -> bool {
        point.x > self.min.x
            && point.x < self.max.x
            && point.y > self.min.y
            && point.y < self.max.y
    }
}

/// Invalid arguments, arithmetic outside the finite range, or an embedded start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MovementError {
    InvalidWall,
    InvalidInput,
    OutOfRange,
    StartInsideWall,
}

impl fmt::Display for MovementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidWall => "wall must have finite, increasing bounds",
            Self::InvalidInput => "movement arguments must be finite and nonnegative where required",
            Self::OutOfRange => "movement arithmetic exceeded the finite range",
            Self::StartInsideWall => "starting footprint overlaps a wall",
        };
        f.write_str(message)
    }
}

impl Error for MovementError {}

/// Move a square footprint through explicit solid walls.
///
/// `position` and `radius` are centimetres, `speed` is cm/s, and `seconds`
/// is elapsed time. `input` is a dimensionless direction/magnitude; its length
/// is capped at one, preserving sub-unit analog input. Radius, speed and time
/// must be finite and nonnegative; all coordinates and input must be finite.
///
/// The footprint is the square `position +/- radius`, not a capsule or circle.
/// Walls are expanded by the radius and each axis is swept in X-then-Y order.
/// Tangency is allowed and the free component slides along walls. An embedded
/// start is rejected rather than resolved. Returns a new position, so errors
/// cannot partially update a caller's state.
pub fn move_with_walls(
    position: Vec2,
    input: Vec2,
    speed: f64,
    seconds: f64,
    radius: f64,
    walls: &[Wall],
) -> Result<Vec2, MovementError> {
    if !position.finite()
        || !input.finite()
        || !speed.is_finite()
        || !seconds.is_finite()
        || !radius.is_finite()
        || speed < 0.0
        || seconds < 0.0
        || radius < 0.0
    {
        return Err(MovementError::InvalidInput);
    }

    // Scale first so even finite inputs near f64::MAX can be normalized.
    let largest = input.x.abs().max(input.y.abs());
    let direction = if largest > 1.0 {
        let x = input.x / largest;
        let y = input.y / largest;
        let length = x.hypot(y);
        Vec2::new(x / length, y / length)
    } else {
        let length = input.x.hypot(input.y).max(1.0);
        Vec2::new(input.x / length, input.y / length)
    };
    let distance = speed * seconds;
    let end = Vec2::new(
        position.x + direction.x * distance,
        position.y + direction.y * distance,
    );
    if !distance.is_finite() || !end.finite() {
        return Err(MovementError::OutOfRange);
    }

    for wall in walls {
        if wall.expanded(radius)?.contains_interior(position) {
            return Err(MovementError::StartInsideWall);
        }
    }

    let mut x = end.x;
    for wall in walls {
        let wall = wall.expanded(radius)?;
        if position.y > wall.min.y && position.y < wall.max.y {
            x = clamp_axis(position.x, x, wall.min.x, wall.max.x);
        }
    }
    let mut y = end.y;
    for wall in walls {
        let wall = wall.expanded(radius)?;
        if x > wall.min.x && x < wall.max.x {
            y = clamp_axis(position.y, y, wall.min.y, wall.max.y);
        }
    }
    Ok(Vec2::new(x, y))
}

fn clamp_axis(start: f64, end: f64, min: f64, max: f64) -> f64 {
    if start <= min && end > min {
        min
    } else if start >= max && end < max {
        max
    } else {
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    #[test]
    fn zero_analog_and_diagonal_input() {
        assert_eq!(
            move_with_walls(v(1.0, 2.0), v(0.0, 0.0), 10.0, 1.0, 1.0, &[]),
            Ok(v(1.0, 2.0))
        );
        assert_eq!(
            move_with_walls(v(0.0, 0.0), v(0.5, 0.0), 10.0, 1.0, 0.0, &[]),
            Ok(v(5.0, 0.0))
        );
        let diagonal =
            move_with_walls(v(0.0, 0.0), v(1.0, 1.0), 10.0, 1.0, 0.0, &[]).unwrap();
        assert!((diagonal.x.hypot(diagonal.y) - 10.0).abs() < 1e-12);
        let huge = move_with_walls(
            v(0.0, 0.0), v(f64::MAX, f64::MAX), 10.0, 1.0, 0.0, &[],
        )
        .unwrap();
        assert_eq!(huge, diagonal);
    }

    #[test]
    fn invalid_arguments_and_embedded_start_are_rejected() {
        let wall = Wall::new(v(2.0, 2.0), v(3.0, 3.0)).unwrap();
        assert_eq!(
            Wall::new(v(0.0, 0.0), v(0.0, 1.0)),
            Err(MovementError::InvalidWall)
        );
        assert_eq!(
            Wall::new(v(f64::NAN, 0.0), v(1.0, 1.0)),
            Err(MovementError::InvalidWall)
        );
        for (input, speed, time, radius) in [
            (v(f64::NAN, 0.0), 1.0, 1.0, 1.0),
            (v(0.0, 0.0), -1.0, 1.0, 1.0),
            (v(0.0, 0.0), 1.0, -1.0, 1.0),
            (v(0.0, 0.0), 1.0, 1.0, f64::INFINITY),
            (v(0.0, 0.0), 1.0, 1.0, -1.0),
        ] {
            assert_eq!(
                move_with_walls(v(0.0, 0.0), input, speed, time, radius, &[]),
                Err(MovementError::InvalidInput)
            );
        }
        assert_eq!(
            move_with_walls(v(f64::INFINITY, 0.0), v(0.0, 0.0), 1.0, 1.0, 0.0, &[]),
            Err(MovementError::InvalidInput)
        );
        assert_eq!(
            move_with_walls(v(2.0, 2.0), v(0.0, 0.0), 1.0, 1.0, 1.0, &[wall]),
            Err(MovementError::StartInsideWall)
        );
        assert_eq!(
            move_with_walls(v(0.0, 0.0), v(1.0, 0.0), f64::MAX, 2.0, 0.0, &[]),
            Err(MovementError::OutOfRange)
        );
        let extreme = Wall::new(v(-f64::MAX, -1.0), v(f64::MAX, 1.0)).unwrap();
        assert_eq!(
            move_with_walls(v(0.0, 0.0), v(0.0, 0.0), 1.0, 1.0, f64::MAX, &[extreme]),
            Err(MovementError::OutOfRange)
        );
    }
}
