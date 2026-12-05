use std::time::Duration;

use tbc_generation::{generate, Point, Section, Seeds, SECTION_TILES};
use tbc_simulation::movement::{MovementError, Vec2};
use tbc_simulation::section_movement::{
    Gait, MovementConfig, SectionMovement, SectionMovementError,
};
use tbc_simulation::FixedStepClock;

fn section(seed: u64) -> Section {
    generate(
        Seeds {
            start: seed,
            session: 13422,
        },
        (0, 0),
    )
}

fn config() -> MovementConfig {
    MovementConfig {
        step: Duration::from_millis(100),
        tile_size_cm: 300.0,
        radius_cm: 36.0,
        walk_speed_cm_s: 117.82,
        run_speed_cm_s: 376.70,
    }
}

fn centre(point: Point) -> Vec2 {
    Vec2::new(
        (point.x as f64 + 0.5) * 300.0,
        (point.y as f64 + 0.5) * 300.0,
    )
}

fn near(actual: Vec2, expected: Vec2) {
    assert!(
        (actual.x - expected.x).abs() < 1e-8,
        "{actual:?} != {expected:?}"
    );
    assert!(
        (actual.y - expected.y).abs() < 1e-8,
        "{actual:?} != {expected:?}"
    );
}

#[test]
fn open_room_uses_fixed_time_and_selected_speed() {
    let section = section(20261011);
    let start = centre(section.rooms[24].lane);
    let mut player = SectionMovement::new(&section, config(), start).unwrap();
    player.step(Vec2::new(1.0, 0.0), Gait::Walk).unwrap();
    near(player.position(), Vec2::new(start.x + 11.782, start.y));
    player.step(Vec2::new(0.0, 0.5), Gait::Run).unwrap();
    near(
        player.position(),
        Vec2::new(start.x + 11.782, start.y + 18.835),
    );
    player.step(Vec2::new(0.0, 0.0), Gait::Run).unwrap();
    assert_eq!(player.tick(), 3);
    near(
        player.position(),
        Vec2::new(start.x + 11.782, start.y + 18.835),
    );
}

#[test]
fn solid_neighbour_blocks_large_sweep_in_each_direction() {
    for seed in [20261011, 42] {
        let section = section(seed);
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let mut found = None;
            'search: for y in 1..SECTION_TILES - 1 {
                for x in 1..SECTION_TILES - 1 {
                    let neighbour = Point {
                        x: (x as isize + dx) as usize,
                        y: (y as isize + dy) as usize,
                    };
                    if section.is_walkable(Point { x, y }) && !section.is_walkable(neighbour) {
                        found = Some(Point { x, y });
                        break 'search;
                    }
                }
            }
            let start = centre(found.expect("generated layout has a wall in this direction"));
            let mut fast = config();
            fast.run_speed_cm_s = 1_000_000.0;
            let mut player = SectionMovement::new(&section, fast, start).unwrap();
            player
                .step(Vec2::new(dx as f64, dy as f64), Gait::Run)
                .unwrap();
            let travel = 150.0 - fast.radius_cm;
            near(
                player.position(),
                Vec2::new(start.x + dx as f64 * travel, start.y + dy as f64 * travel),
            );
        }
    }
}

#[test]
fn portals_do_not_allow_leaving_generated_section() {
    let section = section(20261011);
    let mut fast = config();
    fast.run_speed_cm_s = 1_000_000.0;
    let extent = SECTION_TILES as f64 * fast.tile_size_cm;
    for portal in &section.portals {
        let (input, expected) = if portal.x == 0 {
            (
                Vec2::new(-1.0, 0.0),
                Vec2::new(fast.radius_cm, centre(*portal).y),
            )
        } else if portal.x == SECTION_TILES - 1 {
            (
                Vec2::new(1.0, 0.0),
                Vec2::new(extent - fast.radius_cm, centre(*portal).y),
            )
        } else if portal.y == 0 {
            (
                Vec2::new(0.0, -1.0),
                Vec2::new(centre(*portal).x, fast.radius_cm),
            )
        } else {
            assert_eq!(portal.y, SECTION_TILES - 1);
            (
                Vec2::new(0.0, 1.0),
                Vec2::new(centre(*portal).x, extent - fast.radius_cm),
            )
        };
        let mut player = SectionMovement::new(&section, fast, centre(*portal)).unwrap();
        player.step(input, Gait::Run).unwrap();
        near(player.position(), expected);
    }
}

#[test]
fn generated_solid_corner_stops_both_axes() {
    let section = section(20261011);
    let (point, dx, dy) = (1..SECTION_TILES - 1)
        .flat_map(|y| (1..SECTION_TILES - 1).map(move |x| Point { x, y }))
        .find_map(|p| {
            if !section.is_walkable(p) {
                return None;
            }
            for (dx, dy) in [(-1_isize, -1_isize), (-1, 1), (1, -1), (1, 1)] {
                let beside_x = Point {
                    x: (p.x as isize + dx) as usize,
                    y: p.y,
                };
                let beside_y = Point {
                    x: p.x,
                    y: (p.y as isize + dy) as usize,
                };
                if !section.is_walkable(beside_x) && !section.is_walkable(beside_y) {
                    return Some((p, dx, dy));
                }
            }
            None
        })
        .expect("generated layout has a solid corner");
    let start = centre(point);
    let mut fast = config();
    fast.run_speed_cm_s = 1_000_000.0;
    let mut player = SectionMovement::new(&section, fast, start).unwrap();
    player
        .step(Vec2::new(dx as f64, dy as f64), Gait::Run)
        .unwrap();
    let travel = 150.0 - fast.radius_cm;
    near(
        player.position(),
        Vec2::new(start.x + dx as f64 * travel, start.y + dy as f64 * travel),
    );
}

fn replay(section: &Section, frames: &[u64]) -> SectionMovement {
    let start_tile = (1..SECTION_TILES - 1)
        .flat_map(|y| (1..SECTION_TILES - 1).map(move |x| Point { x, y }))
        .find(|p| section.is_walkable(*p) && !section.is_walkable(Point { x: p.x + 1, y: p.y }))
        .unwrap();
    let start = centre(start_tile);
    let settings = MovementConfig {
        run_speed_cm_s: 800.0,
        ..config()
    };
    let mut player = SectionMovement::new(section, settings, start).unwrap();
    let mut clock = FixedStepClock::new(settings.step).unwrap();
    for frame in frames {
        let due = clock.advance(Duration::from_millis(*frame)).unwrap();
        for _ in 0..due {
            let (input, gait) = match player.tick() {
                0..=2 => (Vec2::new(1.0, 0.0), Gait::Run),
                3..=5 => (Vec2::new(-1.0, 0.0), Gait::Walk),
                _ => (Vec2::new(0.0, -1.0), Gait::Run),
            };
            player.step(input, gait).unwrap();
            if player.tick() == 3 {
                near(
                    player.position(),
                    Vec2::new(start.x + 150.0 - settings.radius_cm, start.y),
                );
            }
        }
    }
    assert_eq!(clock.tick(), player.tick());
    player
}

#[test]
fn fixed_tick_replay_is_repeatable_across_frame_partitions() {
    let section = section(20261011);
    let first = replay(&section, &[1000]);
    let partitioned = replay(&section, &[50, 170, 80, 310, 390]);
    let repeated = replay(&section, &[1000]);
    assert_eq!(first.tick(), 10);
    assert_eq!(first.position(), partitioned.position());
    assert_eq!(first.position(), repeated.position());
}

#[test]
fn bad_configuration_and_positions_are_rejected_and_tick_errors_are_atomic() {
    let section = section(20261011);
    let start = centre(section.rooms[24].lane);
    for bad in [
        MovementConfig {
            step: Duration::ZERO,
            ..config()
        },
        MovementConfig {
            tile_size_cm: 0.0,
            ..config()
        },
        MovementConfig {
            tile_size_cm: f64::INFINITY,
            ..config()
        },
        MovementConfig {
            radius_cm: -1.0,
            ..config()
        },
        MovementConfig {
            radius_cm: 151.0,
            ..config()
        },
        MovementConfig {
            walk_speed_cm_s: f64::NAN,
            ..config()
        },
        MovementConfig {
            run_speed_cm_s: -1.0,
            ..config()
        },
        MovementConfig {
            run_speed_cm_s: f64::MAX,
            step: Duration::from_secs(2),
            ..config()
        },
    ] {
        assert!(matches!(
            SectionMovement::new(&section, bad, start),
            Err(SectionMovementError::InvalidConfig)
        ));
    }
    assert!(matches!(
        SectionMovement::new(&section, config(), Vec2::new(-1.0, 0.0)),
        Err(SectionMovementError::OutsideSection)
    ));
    assert!(matches!(
        SectionMovement::new(&section, config(), Vec2::new(f64::NAN, 1.0)),
        Err(SectionMovementError::Movement(MovementError::InvalidInput))
    ));
    let solid = (0..SECTION_TILES)
        .flat_map(|y| (0..SECTION_TILES).map(move |x| Point { x, y }))
        .find(|point| !section.is_walkable(*point))
        .unwrap();
    assert!(matches!(
        SectionMovement::new(&section, config(), centre(solid)),
        Err(SectionMovementError::Movement(
            MovementError::StartInsideWall
        ))
    ));
    let mut player = SectionMovement::new(&section, config(), start).unwrap();
    assert!(player.step(Vec2::new(f64::NAN, 0.0), Gait::Walk).is_err());
    assert_eq!(player.position(), start);
    assert_eq!(player.tick(), 0);
}
