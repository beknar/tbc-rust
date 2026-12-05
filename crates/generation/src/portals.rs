use std::error::Error;
use std::fmt;

use crate::{Point, Section, SECTION_TILES};

/// Opposite edge tile and section coordinates for a portal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PortalDestination {
    pub section: (i32, i32),
    pub portal: Point,
}

/// Failure to identify a valid portal or represent its neighboring coordinate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortalError {
    InvalidPortal,
    CoordinateOverflow,
}

impl fmt::Display for PortalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPortal => write!(f, "tile is not a valid open edge portal"),
            Self::CoordinateOverflow => write!(f, "neighboring section coordinate overflows"),
        }
    }
}

impl Error for PortalError {}

impl Section {
    /// Resolve a portal to the adjacent section and opposite edge tile.
    ///
    /// The caller must generate or load the returned section and check
    /// `PortalDestination::matches` before using it. This does not move an actor.
    pub fn portal_destination(
        &self,
        coord: (i32, i32),
        portal: Point,
    ) -> Result<PortalDestination, PortalError> {
        if !self.portals.contains(&portal) || !self.is_walkable(portal) {
            return Err(PortalError::InvalidPortal);
        }
        let last = SECTION_TILES - 1;
        let (dx, dy, opposite) = match (portal.x, portal.y) {
            (0, y) if y > 0 && y < last => (-1, 0, Point { x: last, y }),
            (x, y) if x == last && y > 0 && y < last => (1, 0, Point { x: 0, y }),
            (x, 0) if x > 0 && x < last => (0, -1, Point { x, y: last }),
            (x, y) if y == last && x > 0 && x < last => (0, 1, Point { x, y: 0 }),
            _ => return Err(PortalError::InvalidPortal),
        };
        let x = coord
            .0
            .checked_add(dx)
            .ok_or(PortalError::CoordinateOverflow)?;
        let y = coord
            .1
            .checked_add(dy)
            .ok_or(PortalError::CoordinateOverflow)?;
        Ok(PortalDestination {
            section: (x, y),
            portal: opposite,
        })
    }
}

impl PortalDestination {
    /// Check that the supplied destination section contains the matching open
    /// portal. The caller is responsible for loading `self.section`.
    pub fn matches(self, section: &Section) -> bool {
        section
            .portal_destination(self.section, self.portal)
            .is_ok()
    }
}
