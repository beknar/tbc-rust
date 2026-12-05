use tbc_data::{parse_consumable_tiers, parse_consumables};
use tbc_generation::{Point, Seeds};
use tbc_simulation::movement::Vec2;
use tbc_simulation::realtime::{
    prototype_enemy_config, Input, RealtimeWorld, WorldError, STEP, TILE_SIZE_CM,
};
use tbc_simulation::Status;

const SEEDS: Seeds = Seeds {
    start: 20261011,
    session: 13422,
};

#[derive(Clone, Copy)]
enum Action {
    Step(Input),
    Enter(Point),
}

fn apply(world: &mut RealtimeWorld, actions: &mut Vec<Action>, action: Action) {
    match action {
        Action::Step(input) => world.step(input).unwrap(),
        Action::Enter(portal) => world.enter_portal(portal).unwrap(),
    }
    actions.push(action);
}

fn tile(pos: Vec2) -> Point {
    Point {
        x: (pos.x / TILE_SIZE_CM) as usize,
        y: (pos.y / TILE_SIZE_CM) as usize,
    }
}

fn walk(
    world: &mut RealtimeWorld,
    actions: &mut Vec<Action>,
    target: Point,
    stop_near_enemy: bool,
) {
    let path = world
        .current()
        .section()
        .shortest_path(tile(world.current().player()), target)
        .unwrap()
        .expect("reachable tile");
    for point in path.iter().skip(1) {
        let target = Vec2::new(
            (point.x as f64 + 0.5) * TILE_SIZE_CM,
            (point.y as f64 + 0.5) * TILE_SIZE_CM,
        );
        for _ in 0..100 {
            let pos = world.current().player();
            if stop_near_enemy {
                let enemy = world.current().enemy().expect("living enemy");
                if (pos.x - enemy.x).hypot(pos.y - enemy.y) <= 220.0 {
                    return;
                }
            }
            let dx = target.x - pos.x;
            let dy = target.y - pos.y;
            let length = dx.hypot(dy);
            if length < 0.001 {
                break;
            }
            let scale = 1.0 / length.max(376.70 * STEP.as_secs_f64());
            apply(
                world,
                actions,
                Action::Step(Input {
                    movement: Vec2::new(dx * scale, dy * scale),
                    attack: false,
                }),
            );
            assert_eq!(world.current().status(), Status::Playing);
        }
    }
}

#[test]
fn combat_loot_and_player_state_survive_round_trip_and_replay() {
    let mut config = prototype_enemy_config();
    config.aggro_distance = 0.0;
    let mut world = RealtimeWorld::with_enemy_config(SEEDS, config).unwrap();
    let mut actions = Vec::new();
    let enemy_tile = tile(world.current().enemy().unwrap());
    walk(&mut world, &mut actions, enemy_tile, true);
    apply(
        &mut world,
        &mut actions,
        Action::Step(Input {
            movement: Vec2::new(0.0, 0.0),
            attack: true,
        }),
    );
    for _ in 0..400 {
        if world.current().health() < 100.0 {
            break;
        }
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: false,
            }),
        );
    }
    assert!(world.current().health() < 100.0);
    for _ in 0..1000 {
        if world.current().enemy().is_none() {
            break;
        }
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: true,
            }),
        );
    }
    assert!(world.current().enemy().is_none());
    if let Some(loot) = world.current().loot() {
        for _ in 0..200 {
            if world.current().loot().is_none() {
                break;
            }
            let pos = world.current().player();
            apply(
                &mut world,
                &mut actions,
                Action::Step(Input {
                    movement: Vec2::new(loot.x - pos.x, loot.y - pos.y),
                    attack: false,
                }),
            );
        }
    }
    assert_eq!(world.current().loot_collected(), 1);
    assert_eq!(world.current().status(), Status::Playing);
    let portal = world.current().section().portals[0];
    walk(&mut world, &mut actions, portal, false);
    assert_eq!(tile(world.current().player()), portal);
    apply(
        &mut world,
        &mut actions,
        Action::Step(Input {
            movement: Vec2::new(0.0, 0.0),
            attack: true,
        }),
    );
    assert!(world.current().is_attacking());
    let health = world.current().health();
    let facing = world.current().facing();
    let before_tick = world.current().tick();
    apply(&mut world, &mut actions, Action::Enter(portal));
    assert_eq!(world.visited_count(), 2);
    assert_eq!(world.current().health(), health);
    assert_eq!(world.current().facing(), facing);
    assert_eq!(world.current().loot_collected(), 1);
    assert_eq!(world.current().tick(), before_tick);
    assert!(world.current().is_attacking());
    let back = tile(world.current().player());
    apply(
        &mut world,
        &mut actions,
        Action::Step(Input {
            movement: Vec2::new(0.0, 0.0),
            attack: false,
        }),
    );
    apply(&mut world, &mut actions, Action::Enter(back));
    assert_eq!(world.coord(), (0, 0));
    assert_eq!(world.current().tick(), before_tick + 1);
    assert_eq!(world.current().health(), health);
    assert_eq!(world.current().loot_collected(), 1);
    assert!(world.current().enemy().is_none());
    assert!(world.current().loot().is_none());
    let mut replay = RealtimeWorld::with_enemy_config(SEEDS, config).unwrap();
    for action in actions {
        match action {
            Action::Step(input) => replay.step(input).unwrap(),
            Action::Enter(portal) => replay.enter_portal(portal).unwrap(),
        }
    }
    assert_eq!(world.coord(), replay.coord());
    assert_eq!(world.current().player(), replay.current().player());
    assert_eq!(world.current().health(), replay.current().health());
    assert_eq!(world.current().tick(), replay.current().tick());
    assert_eq!(
        world.current().enemy_health(),
        replay.current().enemy_health()
    );
    assert_eq!(
        world.current().loot_collected(),
        replay.current().loot_collected()
    );
}

#[test]
fn invalid_entry_leaves_world_unchanged() {
    let mut world = RealtimeWorld::new(SEEDS).unwrap();
    let portal = world.current().section().portals[0];
    let before = world.current().player();
    assert!(matches!(
        world.enter_portal(portal),
        Err(WorldError::NotAtPortal)
    ));
    assert!(matches!(
        world.enter_portal(Point { x: 5, y: 5 }),
        Err(WorldError::Portal(_))
    ));
    assert_eq!(world.coord(), (0, 0));
    assert_eq!(world.visited_count(), 1);
    assert_eq!(world.current().player(), before);
    assert_eq!(world.current().tick(), 0);
}

#[test]
fn round_trips_work_on_every_edge_for_multiple_seeds() {
    let mut config = prototype_enemy_config();
    config.aggro_distance = 0.0;
    for seeds in [
        SEEDS,
        Seeds {
            start: 17,
            session: 98,
        },
    ] {
        for edge in 0..4 {
            let mut world = RealtimeWorld::with_enemy_config(seeds, config).unwrap();
            let mut actions = Vec::new();
            let last = tbc_generation::SECTION_TILES - 1;
            let portal = *world
                .current()
                .section()
                .portals
                .iter()
                .find(|p| match edge {
                    0 => p.x == 0,
                    1 => p.x == last,
                    2 => p.y == 0,
                    _ => p.y == last,
                })
                .unwrap();
            let destination = world
                .current()
                .section()
                .portal_destination((0, 0), portal)
                .unwrap();
            walk(&mut world, &mut actions, portal, false);
            apply(&mut world, &mut actions, Action::Enter(portal));
            assert_eq!(world.coord(), destination.section);
            assert_eq!(tile(world.current().player()), destination.portal);
            apply(&mut world, &mut actions, Action::Enter(destination.portal));
            assert_eq!(world.coord(), (0, 0));
            assert_eq!(tile(world.current().player()), portal);
            assert_eq!(world.visited_count(), 2);
        }
    }
}

#[test]
fn movement_crosses_portals_only_at_the_outer_boundary() {
    let mut config = prototype_enemy_config();
    config.aggro_distance = 0.0;
    for edge in 0..4 {
        let mut world = RealtimeWorld::with_enemy_config(SEEDS, config).unwrap();
        let mut actions = Vec::new();
        let last = tbc_generation::SECTION_TILES - 1;
        let portal = *world
            .current()
            .section()
            .portals
            .iter()
            .find(|p| match edge {
                0 => p.x == 0,
                1 => p.x == last,
                2 => p.y == 0,
                _ => p.y == last,
            })
            .unwrap();
        let destination = world
            .current()
            .section()
            .portal_destination((0, 0), portal)
            .unwrap();
        walk(&mut world, &mut actions, portal, false);
        assert_eq!(world.coord(), (0, 0));
        let direction = match edge {
            0 => Vec2::new(-1.0, 0.0),
            1 => Vec2::new(1.0, 0.0),
            2 => Vec2::new(0.0, -1.0),
            _ => Vec2::new(0.0, 1.0),
        };
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: direction,
                attack: false,
            }),
        );
        assert_eq!(world.coord(), (0, 0));
        for _ in 0..100 {
            if world.coord() != (0, 0) {
                break;
            }
            apply(
                &mut world,
                &mut actions,
                Action::Step(Input {
                    movement: direction,
                    attack: false,
                }),
            );
        }
        assert_eq!(world.coord(), destination.section);
        assert_eq!(tile(world.current().player()), destination.portal);
        for _ in 0..100 {
            if world.coord() == (0, 0) {
                break;
            }
            apply(
                &mut world,
                &mut actions,
                Action::Step(Input {
                    movement: Vec2::new(-direction.x, -direction.y),
                    attack: false,
                }),
            );
        }
        assert_eq!(world.coord(), (0, 0));
        assert_eq!(tile(world.current().player()), portal);
        let mut replay = RealtimeWorld::with_enemy_config(SEEDS, config).unwrap();
        for action in actions {
            match action {
                Action::Step(input) => replay.step(input).unwrap(),
                Action::Enter(portal) => replay.enter_portal(portal).unwrap(),
            }
        }
        assert_eq!(replay.coord(), world.coord());
        assert_eq!(replay.current().player(), world.current().player());
        assert_eq!(replay.current().tick(), world.current().tick());
    }
}
#[test]
fn damaged_enemy_is_paused_while_in_another_section() {
    let mut config = prototype_enemy_config();
    config.aggro_distance = 0.0;
    let mut world = RealtimeWorld::with_enemy_config(SEEDS, config).unwrap();
    let mut actions = Vec::new();
    let enemy_tile = tile(world.current().enemy().unwrap());
    walk(&mut world, &mut actions, enemy_tile, true);
    for _ in 0..100 {
        if world.current().enemy_health() < config.max_health {
            break;
        }
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: true,
            }),
        );
    }
    assert!(world.current().enemy_health() > 0.0);
    assert!(world.current().enemy_health() < config.max_health);
    let portal = world.current().section().portals[0];
    walk(&mut world, &mut actions, portal, false);
    let enemy_health = world.current().enemy_health();
    let enemy_position = world.current().enemy();
    let enemy_action = world.current().enemy_action();
    apply(&mut world, &mut actions, Action::Enter(portal));
    let back = tile(world.current().player());
    for _ in 0..50 {
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: false,
            }),
        );
    }
    apply(&mut world, &mut actions, Action::Enter(back));
    assert_eq!(world.current().enemy_health(), enemy_health);
    assert_eq!(world.current().enemy(), enemy_position);
    assert_eq!(world.current().enemy_action(), enemy_action);
}

#[test]
fn uncollected_loot_remains_in_its_section() {
    let mut config = prototype_enemy_config();
    config.aggro_distance = 0.0;
    config.max_health = 10.0;
    let mut world = RealtimeWorld::with_enemy_config(SEEDS, config).unwrap();
    let mut actions = Vec::new();
    let enemy_tile = tile(world.current().enemy().unwrap());
    walk(&mut world, &mut actions, enemy_tile, true);
    for _ in 0..100 {
        if world.current().enemy().is_none() {
            break;
        }
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: true,
            }),
        );
    }
    let loot = world.current().loot().expect("uncollected loot");
    let portal = world.current().section().portals[0];
    walk(&mut world, &mut actions, portal, false);
    assert_eq!(world.current().loot(), Some(loot));
    apply(&mut world, &mut actions, Action::Enter(portal));
    let back = tile(world.current().player());
    apply(&mut world, &mut actions, Action::Enter(back));
    assert_eq!(world.current().loot(), Some(loot));
    assert_eq!(world.current().loot_collected(), 0);
}

fn consumable_world() -> RealtimeWorld {
    let mut config = prototype_enemy_config();
    config.aggro_distance = 0.0;
    config.max_health = 10.0;
    let items = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
    let tiers =
        parse_consumable_tiers(r#"{"tiers":{"Example red":[1],"Example food":[1]}}"#).unwrap();
    RealtimeWorld::with_consumable_drops(SEEDS, config, items, tiers, 1, 0).unwrap()
}

#[test]
fn selected_drop_survives_travel_and_pickup_replays() {
    let mut world = consumable_world();
    let mut actions = Vec::new();
    let enemy_tile = tile(world.current().enemy().unwrap());
    walk(&mut world, &mut actions, enemy_tile, true);
    for _ in 0..100 {
        if world.current().enemy().is_none() {
            break;
        }
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: true,
            }),
        );
    }
    let loot = world.current().loot().expect("uncollected loot");
    let selected = world.loot_item().expect("selected item").to_owned();
    assert_eq!(selected, "Example food");
    let portal = world.current().section().portals[0];
    walk(&mut world, &mut actions, portal, false);
    assert_eq!(world.loot_item(), Some(selected.as_str()));
    apply(&mut world, &mut actions, Action::Enter(portal));
    assert_eq!(world.loot_item(), None);
    let back = tile(world.current().player());
    apply(&mut world, &mut actions, Action::Enter(back));
    assert_eq!(world.loot_item(), Some(selected.as_str()));
    walk(&mut world, &mut actions, tile(loot), false);
    assert!(world.current().loot().is_none());
    assert_eq!(world.loot_item(), None);
    let inventory = world.inventory().unwrap();
    assert_eq!(inventory.stacks().len(), 1);
    assert_eq!(inventory.stacks()[0].name(), selected);
    assert_eq!(inventory.stacks()[0].count(), 1);
    let mut replay = consumable_world();
    for action in actions {
        match action {
            Action::Step(input) => replay.step(input).unwrap(),
            Action::Enter(portal) => replay.enter_portal(portal).unwrap(),
        }
    }
    assert_eq!(replay.inventory(), world.inventory());
    assert_eq!(replay.current().loot(), world.current().loot());
}

#[test]
fn consumable_mode_rejects_an_empty_tier_and_legacy_mode_is_unchanged() {
    let items = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
    let tiers =
        parse_consumable_tiers(include_str!("../../../fixtures/consumable-tiers.json")).unwrap();
    assert!(matches!(
        RealtimeWorld::with_consumable_drops(SEEDS, prototype_enemy_config(), items, tiers, 3, 0),
        Err(WorldError::Loot(_))
    ));
    let legacy = RealtimeWorld::new(SEEDS).unwrap();
    assert!(legacy.inventory().is_none());
    assert!(legacy.loot_item().is_none());
}

#[test]
fn drop_can_be_picked_up_on_the_killing_tick() {
    let mut world = consumable_world();
    let mut actions = Vec::new();
    let enemy_tile = tile(world.current().enemy().unwrap());
    walk(&mut world, &mut actions, enemy_tile, false);
    for _ in 0..100 {
        if world.current().enemy().is_none() {
            break;
        }
        apply(
            &mut world,
            &mut actions,
            Action::Step(Input {
                movement: Vec2::new(0.0, 0.0),
                attack: true,
            }),
        );
    }
    assert!(world.current().enemy().is_none());
    assert!(world.current().loot().is_none());
    assert!(world.loot_item().is_none());
    assert_eq!(
        world.inventory().unwrap().stacks()[0].name(),
        "Example food"
    );
    assert_eq!(world.inventory().unwrap().stacks()[0].count(), 1);
}

#[test]
fn stream_and_inventory_continue_across_two_sections() {
    let mut world = consumable_world();
    let mut actions = Vec::new();
    for section in 0..2 {
        let enemy_tile = tile(world.current().enemy().unwrap());
        walk(&mut world, &mut actions, enemy_tile, false);
        for _ in 0..100 {
            if world.current().enemy().is_none() {
                break;
            }
            apply(
                &mut world,
                &mut actions,
                Action::Step(Input {
                    movement: Vec2::new(0.0, 0.0),
                    attack: true,
                }),
            );
        }
        assert!(world.current().enemy().is_none());
        if section == 0 {
            let portal = world.current().section().portals[0];
            walk(&mut world, &mut actions, portal, false);
            apply(&mut world, &mut actions, Action::Enter(portal));
        }
    }
    let stacks = world.inventory().unwrap().stacks();
    assert_eq!(
        stacks
            .iter()
            .map(|stack| (stack.name(), stack.count()))
            .collect::<Vec<_>>(),
        vec![("Example food", 1), ("Example red", 1)]
    );
    let mut replay = consumable_world();
    for action in actions {
        match action {
            Action::Step(input) => replay.step(input).unwrap(),
            Action::Enter(portal) => replay.enter_portal(portal).unwrap(),
        }
    }
    assert_eq!(replay.inventory(), world.inventory());
}

#[test]
#[ignore = "manual release-mode performance probe"]
fn consumable_world_idle_performance_probe() {
    let mut world = consumable_world();
    let input = Input {
        movement: Vec2::new(0.0, 0.0),
        attack: false,
    };
    let started = std::time::Instant::now();
    for _ in 0..100_000 {
        world.step(std::hint::black_box(input)).unwrap();
    }
    eprintln!(
        "100,000 idle consumable-world ticks: {:?}",
        started.elapsed()
    );
    assert_eq!(world.current().tick(), 100_000);
}
