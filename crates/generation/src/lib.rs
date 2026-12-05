//! Deterministic, engine-independent prototype of the Mistward section topology.
//!
//! This uses its own random stream and rectangular rooms. It is not a source
//! layout reproduction; see the repository README for the parity limitations.

pub const BLOCK_TILES: usize = 12;
pub const BLOCKS: usize = 7;
pub const SECTION_TILES: usize = BLOCK_TILES * BLOCKS;

mod navigation;
mod portals;
pub use navigation::PathError;
pub use portals::{PortalDestination, PortalError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Point {
    pub x: usize,
    pub y: usize,
}

/// Coordinates local to a section, with the upper bounds exclusive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Room {
    pub min: Point,
    pub max: Point,
    pub lane: Point,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Section {
    /// Rows of seven rooms, from south to north, and west to east.
    pub rooms: Vec<Room>,
    /// Connected room indices, including the spanning tree and extra loops.
    pub links: Vec<(usize, usize)>,
    /// Open edge tiles, in local tile coordinates.
    pub portals: Vec<Point>,
    walkable: Vec<bool>,
}

impl Section {
    /// Returns false for coordinates outside the section.
    pub fn is_walkable(&self, point: Point) -> bool {
        point.x < SECTION_TILES
            && point.y < SECTION_TILES
            && self.walkable[point.y * SECTION_TILES + point.x]
    }

    fn carve(&mut self, p: Point) {
        self.walkable[p.y * SECTION_TILES + p.x] = true;
    }

    fn carve_line(&mut self, a: Point, b: Point) {
        debug_assert!(a.x == b.x || a.y == b.y);
        for y in a.y.min(b.y)..=a.y.max(b.y) {
            for x in a.x.min(b.x)..=a.x.max(b.x) {
                self.carve(Point { x, y });
            }
        }
    }
}

/// Explicit seed inputs. The start section uses `start`; others use `session`.
#[derive(Clone, Copy, Debug)]
pub struct Seeds {
    pub start: u64,
    pub session: u64,
}

/// SplitMix64 stream used by the prototype, not Unreal's random stream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Stream(u64);

impl Stream {
    /// Create a reproducible stream from its state.
    pub fn new(state: u64) -> Self {
        Self(state)
    }

    /// Current state, which may be saved and passed to `new` to resume.
    pub fn state(self) -> u64 {
        self.0
    }

    /// Draw a uniformly distributed 53-bit fraction in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^ (value >> 31)
    }

    fn below(&mut self, limit: u64) -> usize {
        let threshold = limit.wrapping_neg() % limit;
        loop {
            let value = self.next();
            if value >= threshold {
                return (value % limit) as usize;
            }
        }
    }
}

fn root(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

/// Produce a connected rectangular section for explicit seeds and section coordinates.
///
/// The dimensions, center start-room size, spanning-tree-plus-loops topology and edge
/// portal positions follow source rules; layouts are not source-identical.
pub fn generate(seeds: Seeds, coord: (i32, i32)) -> Section {
    let start = coord == (0, 0);
    let mut random = Stream(if start { seeds.start } else { seeds.session });
    random.0 ^= (coord.0 as u32 as u64) << 32 | coord.1 as u32 as u64;
    let mut section = Section {
        rooms: Vec::with_capacity(BLOCKS * BLOCKS),
        links: Vec::new(),
        portals: Vec::with_capacity(12),
        walkable: vec![false; SECTION_TILES * SECTION_TILES],
    };

    for by in 0..BLOCKS {
        for bx in 0..BLOCKS {
            let hall = start && bx == BLOCKS / 2 && by == BLOCKS / 2;
            let width = if hall { 10 } else { 5 + random.below(6) };
            let height = if hall { 10 } else { 5 + random.below(6) };
            let min_x = 1_usize.max((BLOCK_TILES / 2 + 1).saturating_sub(width));
            let max_x = (BLOCK_TILES / 2).min(BLOCK_TILES - 1 - width);
            let min_y = 1_usize.max((BLOCK_TILES / 2 + 1).saturating_sub(height));
            let max_y = (BLOCK_TILES / 2).min(BLOCK_TILES - 1 - height);
            let x = bx * BLOCK_TILES + min_x + random.below((max_x - min_x + 1) as u64);
            let y = by * BLOCK_TILES + min_y + random.below((max_y - min_y + 1) as u64);
            let room = Room {
                min: Point { x, y },
                max: Point {
                    x: x + width,
                    y: y + height,
                },
                lane: Point {
                    x: bx * BLOCK_TILES + BLOCK_TILES / 2,
                    y: by * BLOCK_TILES + BLOCK_TILES / 2,
                },
            };
            for y in room.min.y..room.max.y {
                for x in room.min.x..room.max.x {
                    section.carve(Point { x, y });
                }
            }
            section.rooms.push(room);
        }
    }

    let mut edges = Vec::new();
    for y in 0..BLOCKS {
        for x in 0..BLOCKS {
            let a = y * BLOCKS + x;
            if x + 1 < BLOCKS {
                edges.push((a, a + 1));
            }
            if y + 1 < BLOCKS {
                edges.push((a, a + BLOCKS));
            }
        }
    }
    for i in (1..edges.len()).rev() {
        let j = random.below((i + 1) as u64);
        edges.swap(i, j);
    }
    let mut parent: Vec<_> = (0..BLOCKS * BLOCKS).collect();
    for (a, b) in edges {
        let ra = root(&mut parent, a);
        let rb = root(&mut parent, b);
        if ra != rb || random.below(10) < 3 {
            parent[ra] = rb;
            section.links.push((a, b));
            section.carve_line(section.rooms[a].lane, section.rooms[b].lane);
        }
    }
    for block in [1, 3, 5] {
        let lane = block * BLOCK_TILES + BLOCK_TILES / 2;
        for (portal, room) in [
            (Point { x: 0, y: lane }, block * BLOCKS),
            (
                Point {
                    x: SECTION_TILES - 1,
                    y: lane,
                },
                block * BLOCKS + BLOCKS - 1,
            ),
            (Point { x: lane, y: 0 }, block),
            (
                Point {
                    x: lane,
                    y: SECTION_TILES - 1,
                },
                (BLOCKS - 1) * BLOCKS + block,
            ),
        ] {
            section.carve_line(portal, section.rooms[room].lane);
            section.portals.push(portal);
        }
    }
    section
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn reachable(section: &Section) -> Vec<bool> {
        let mut seen = vec![false; SECTION_TILES * SECTION_TILES];
        let start = section.rooms[0].lane;
        let mut queue = VecDeque::from([start]);
        seen[start.y * SECTION_TILES + start.x] = true;
        while let Some(p) = queue.pop_front() {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let x = p.x as isize + dx;
                let y = p.y as isize + dy;
                if x < 0 || y < 0 {
                    continue;
                }
                let next = Point {
                    x: x as usize,
                    y: y as usize,
                };
                if section.is_walkable(next) && !seen[next.y * SECTION_TILES + next.x] {
                    seen[next.y * SECTION_TILES + next.x] = true;
                    queue.push_back(next);
                }
            }
        }
        seen
    }

    #[test]
    fn layouts_are_repeatable_and_start_ignores_session_seed() {
        let seeds = Seeds {
            start: 20261011,
            session: 13422,
        };
        assert_eq!(generate(seeds, (-2, 1)), generate(seeds, (-2, 1)));
        assert_eq!(
            generate(seeds, (0, 0)),
            generate(
                Seeds {
                    session: 99,
                    ..seeds
                },
                (0, 0)
            )
        );
        assert_ne!(
            generate(seeds, (1, 0)),
            generate(
                Seeds {
                    session: 99,
                    ..seeds
                },
                (1, 0)
            )
        );
        assert_ne!(generate(seeds, (1, 0)), generate(seeds, (0, 1)));
    }

    #[test]
    fn prototype_start_layout_snapshot() {
        let section = generate(
            Seeds {
                start: 20261011,
                session: 13422,
            },
            (0, 0),
        );
        let hash = section
            .walkable
            .iter()
            .fold(0xcbf29ce484222325_u64, |hash, cell| {
                (hash ^ u64::from(*cell)).wrapping_mul(0x100000001b3)
            });
        assert_eq!(hash, 0x3c18aaf4bcb49613);
        assert_eq!(section.links.len(), 61);
    }

    #[test]
    fn every_walkable_tile_and_portal_is_connected() {
        for seed in [0, 1, 13422, u64::MAX] {
            for coord in [(0, 0), (-1, 1), (1, 0)] {
                let section = generate(
                    Seeds {
                        start: seed,
                        session: seed,
                    },
                    coord,
                );
                assert_eq!(section.rooms.len(), 49);
                assert!(section.links.len() >= 48);
                assert_eq!(section.portals.len(), 12);
                let seen = reachable(&section);
                assert_eq!(section.walkable, seen);
                assert!(section.portals.iter().all(|p| section.is_walkable(*p)));
                if coord == (0, 0) {
                    let hall = &section.rooms[24];
                    assert_eq!((hall.max.x - hall.min.x, hall.max.y - hall.min.y), (10, 10));
                }
                assert!(!section.is_walkable(Point {
                    x: SECTION_TILES,
                    y: 0
                }));
            }
        }
    }

    #[test]
    fn neighboring_portals_align() {
        let section = generate(
            Seeds {
                start: 3,
                session: 4,
            },
            (2, -3),
        );
        let other = generate(
            Seeds {
                start: 3,
                session: 4,
            },
            (3, -3),
        );
        for y in 0..SECTION_TILES {
            assert_eq!(
                section.is_walkable(Point {
                    x: SECTION_TILES - 1,
                    y
                }),
                other.is_walkable(Point { x: 0, y })
            );
        }
        let north = generate(
            Seeds {
                start: 3,
                session: 4,
            },
            (2, -2),
        );
        for x in 0..SECTION_TILES {
            assert_eq!(
                section.is_walkable(Point {
                    x,
                    y: SECTION_TILES - 1
                }),
                north.is_walkable(Point { x, y: 0 })
            );
        }
    }
}
