use tbc_generation::{generate, Point, PortalDestination, PortalError, Seeds, SECTION_TILES};

#[test]
fn all_generated_portals_connect_and_return_to_the_same_tile() {
    for seed in [0, 1, 13422, u64::MAX] {
        let seeds = Seeds {
            start: seed,
            session: seed,
        };
        for coord in [(0, 0), (1, -3), (-9, 2)] {
            let section = generate(seeds, coord);
            for portal in &section.portals {
                let destination = section.portal_destination(coord, *portal).unwrap();
                let next = generate(seeds, destination.section);
                assert!(destination.matches(&next), "{coord:?} {portal:?}");
                let back = next
                    .portal_destination(destination.section, destination.portal)
                    .unwrap();
                assert_eq!(back.section, coord);
                assert_eq!(back.portal, *portal);
                assert!(back.matches(&section));
                assert_eq!(next, generate(seeds, destination.section));
            }
        }
    }
}

#[test]
fn rejects_non_portals_and_overflow_in_each_direction() {
    let seeds = Seeds {
        start: 5,
        session: 8,
    };
    let section = generate(seeds, (0, 0));
    for portal in [
        Point { x: 0, y: 0 },
        Point { x: 4, y: 4 },
        Point {
            x: SECTION_TILES,
            y: 18,
        },
    ] {
        assert_eq!(
            section.portal_destination((0, 0), portal),
            Err(PortalError::InvalidPortal)
        );
    }
    for (coord, portal) in [
        ((i32::MIN, 0), Point { x: 0, y: 18 }),
        (
            (i32::MAX, 0),
            Point {
                x: SECTION_TILES - 1,
                y: 18,
            },
        ),
        ((0, i32::MIN), Point { x: 18, y: 0 }),
        (
            (0, i32::MAX),
            Point {
                x: 18,
                y: SECTION_TILES - 1,
            },
        ),
    ] {
        assert_eq!(
            section.portal_destination(coord, portal),
            Err(PortalError::CoordinateOverflow)
        );
    }
}

#[test]
fn missing_opposite_portal_is_not_a_match() {
    let seeds = Seeds {
        start: 3,
        session: 4,
    };
    let section = generate(seeds, (0, 0));
    let destination = section
        .portal_destination((0, 0), section.portals[0])
        .unwrap();
    let mut next = generate(seeds, destination.section);
    assert!(destination.matches(&next));
    next.portals.retain(|portal| *portal != destination.portal);
    assert!(!destination.matches(&next));
    let interior = next.rooms[24].lane;
    next.portals.push(interior);
    assert!(!PortalDestination {
        section: destination.section,
        portal: interior,
    }
    .matches(&next));
}
