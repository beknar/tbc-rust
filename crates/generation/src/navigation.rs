use crate::{Point, Section, SECTION_TILES};
use std::collections::VecDeque;
use std::error::Error;
use std::fmt;

/// A route endpoint is outside the section or on a solid tile.
#[derive(Debug, PartialEq, Eq)]
pub enum PathError {
    InvalidStart(Point),
    InvalidDestination(Point),
}

impl fmt::Display for PathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStart(point) => write!(formatter, "invalid route start: {point:?}"),
            Self::InvalidDestination(point) => {
                write!(formatter, "invalid route destination: {point:?}")
            }
        }
    }
}

impl Error for PathError {}

impl Section {
    /// Find a shortest four-directional tile route, including both endpoints.
    ///
    /// Returns `Ok(None)` when valid endpoints are disconnected. For ties,
    /// neighbors are visited east, north, west, then south. This is prototype
    /// navigation, not a reconstruction of the source game's movement physics.
    pub fn shortest_path(
        &self,
        start: Point,
        destination: Point,
    ) -> Result<Option<Vec<Point>>, PathError> {
        if !self.is_walkable(start) {
            return Err(PathError::InvalidStart(start));
        }
        if !self.is_walkable(destination) {
            return Err(PathError::InvalidDestination(destination));
        }
        let index = |point: Point| point.y * SECTION_TILES + point.x;
        let point = |index: usize| Point {
            x: index % SECTION_TILES,
            y: index / SECTION_TILES,
        };
        let start_index = index(start);
        let destination_index = index(destination);
        let mut previous = vec![None; SECTION_TILES * SECTION_TILES];
        previous[start_index] = Some(start_index);
        let mut queue = VecDeque::from([start]);
        while let Some(current) = queue.pop_front() {
            let current_index = index(current);
            if current_index == destination_index {
                let mut path = vec![destination];
                let mut cursor = destination_index;
                while cursor != start_index {
                    // Every enqueued tile has a predecessor.
                    cursor = previous[cursor].expect("visited tile has a predecessor");
                    path.push(point(cursor));
                }
                path.reverse();
                return Ok(Some(path));
            }
            let neighbors = [
                (current.x + 1 < SECTION_TILES).then_some(Point {
                    x: current.x + 1,
                    y: current.y,
                }),
                (current.y + 1 < SECTION_TILES).then_some(Point {
                    x: current.x,
                    y: current.y + 1,
                }),
                current.x.checked_sub(1).map(|x| Point { x, y: current.y }),
                current.y.checked_sub(1).map(|y| Point { x: current.x, y }),
            ];
            for next in neighbors.into_iter().flatten() {
                let next_index = index(next);
                if self.is_walkable(next) && previous[next_index].is_none() {
                    previous[next_index] = Some(current_index);
                    queue.push_back(next);
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Seeds};

    fn map(points: &[Point]) -> Section {
        let mut section = Section {
            rooms: Vec::new(),
            links: Vec::new(),
            portals: Vec::new(),
            walkable: vec![false; SECTION_TILES * SECTION_TILES],
        };
        for &point in points {
            section.carve(point);
        }
        section
    }

    #[test]
    fn shortest_route_avoids_walls_and_has_stable_tie_order() {
        let p = |x, y| Point { x, y };
        let section = map(&[p(1, 1), p(2, 1), p(1, 2), p(2, 2), p(3, 2)]);
        assert_eq!(
            section.shortest_path(p(1, 1), p(3, 2)).unwrap(),
            Some(vec![p(1, 1), p(2, 1), p(2, 2), p(3, 2)])
        );
        assert_eq!(
            section.shortest_path(p(1, 1), p(1, 1)).unwrap(),
            Some(vec![p(1, 1)])
        );
    }

    #[test]
    fn rejects_bad_endpoints_and_reports_disconnected_tiles() {
        let a = Point { x: 0, y: 0 };
        let b = Point { x: 2, y: 0 };
        let wall = Point { x: 1, y: 0 };
        let outside = Point {
            x: SECTION_TILES,
            y: 0,
        };
        let section = map(&[a, b]);
        assert_eq!(section.shortest_path(a, b), Ok(None));
        assert_eq!(
            section.shortest_path(wall, b),
            Err(PathError::InvalidStart(wall))
        );
        assert_eq!(
            section.shortest_path(a, outside),
            Err(PathError::InvalidDestination(outside))
        );
    }

    #[test]
    fn generated_section_route_reaches_a_portal() {
        let section = generate(
            Seeds {
                start: 20261011,
                session: 13422,
            },
            (0, 0),
        );
        let start = section.rooms[24].lane;
        let end = section.portals[0];
        let route = section.shortest_path(start, end).unwrap().unwrap();
        assert_eq!(route.first(), Some(&start));
        assert_eq!(route.last(), Some(&end));
        for pair in route.windows(2) {
            assert!(section.is_walkable(pair[1]));
            assert_eq!(
                pair[0].x.abs_diff(pair[1].x) + pair[0].y.abs_diff(pair[1].y),
                1
            );
        }
    }
}
