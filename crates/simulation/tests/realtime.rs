use tbc_generation::{Point, Seeds};
use tbc_simulation::enemy::EnemyAction;
use tbc_simulation::movement::Vec2;
use tbc_simulation::realtime::{prototype_enemy_config, Input, RealtimeGame, STEP, TILE_SIZE_CM};
use tbc_simulation::{FixedStepClock, Status};

const SEEDS: Seeds = Seeds {
    start: 20261011,
    session: 13422,
};

fn input(x: f64, y: f64, attack: bool) -> Input {
    Input {
        movement: Vec2::new(x, y),
        attack,
    }
}

#[test]
fn enemy_pursues_and_attacks_after_noticing_an_idle_player() {
    let mut game = RealtimeGame::new(SEEDS).unwrap();
    let initial_enemy = game.enemy().unwrap();
    for _ in 0..100 {
        game.step(input(0.0, 0.0, false)).unwrap();
    }
    assert_eq!(game.enemy(), Some(initial_enemy));
    approach(&mut game, 850.0);
    for _ in 0..1000 {
        game.step(input(0.0, 0.0, false)).unwrap();
        if game.health() < 100.0 {
            break;
        }
    }
    assert_ne!(game.enemy().unwrap(), initial_enemy);
    assert!(
        game.health() < 100.0,
        "enemy did not reach and attack player"
    );
    assert_eq!(game.status(), Status::Playing);
    for _ in 0..2500 {
        game.step(input(0.0, 0.0, false)).unwrap();
        if game.status() == Status::Dead {
            break;
        }
    }
    assert_eq!(game.status(), Status::Dead);
    assert!(game.step(input(0.0, 0.0, false)).is_err());
}

#[test]
fn enemy_configuration_changes_real_time_detection_and_health() {
    let mut config = prototype_enemy_config();
    config.max_health = 42.0;
    config.aggro_distance = 0.0;
    let mut game = RealtimeGame::with_enemy_config(SEEDS, config).unwrap();
    let start = game.enemy();
    approach(&mut game, 500.0);
    for _ in 0..50 {
        game.step(input(0.0, 0.0, false)).unwrap();
    }
    assert_eq!(game.enemy(), start);
    assert_eq!(game.enemy_health(), 42.0);
    assert_eq!(game.enemy_action(), EnemyAction::Idle);
    config.max_health = 0.0;
    assert!(RealtimeGame::with_enemy_config(SEEDS, config).is_err());
}

#[test]
fn attack_misses_an_enemy_behind_the_player() {
    let mut game = RealtimeGame::new(SEEDS).unwrap();
    approach(&mut game, 220.0);
    let player = game.player();
    let enemy = game.enemy().unwrap();
    game.step(input(player.x - enemy.x, player.y - enemy.y, false))
        .unwrap();
    game.step(input(0.0, 0.0, true)).unwrap();
    for _ in 0..30 {
        game.step(input(0.0, 0.0, false)).unwrap();
    }
    assert_eq!(game.enemy_health(), 30.0);
}

#[test]
fn player_hit_interrupts_enemy_windup_before_damage() {
    let mut game = RealtimeGame::new(SEEDS).unwrap();
    approach(&mut game, 140.0);
    for _ in 0..100 {
        if game.enemy_action() == EnemyAction::Swing {
            break;
        }
        game.step(input(0.0, 0.0, false)).unwrap();
    }
    assert_eq!(game.enemy_action(), EnemyAction::Swing);
    let health = game.health();
    game.step(input(0.0, 0.0, true)).unwrap();
    assert!(game.is_attacking());
    for _ in 0..20 {
        if game.enemy_health() < 30.0 {
            break;
        }
        game.step(input(0.0, 0.0, false)).unwrap();
    }
    assert_eq!(game.enemy_health(), 20.0);
    assert_eq!(game.enemy_action(), EnemyAction::Stunned);
    for _ in 0..10 {
        game.step(input(0.0, 0.0, false)).unwrap();
    }
    assert_eq!(game.health(), health);
}

fn tile(position: Vec2) -> Point {
    Point {
        x: (position.x / TILE_SIZE_CM) as usize,
        y: (position.y / TILE_SIZE_CM) as usize,
    }
}

fn approach(game: &mut RealtimeGame, threshold: f64) -> Vec<Input> {
    let mut waypoint: Option<Vec2> = None;
    let mut inputs = Vec::new();
    for _ in 0..15000 {
        let player = game.player();
        let enemy = game.enemy().expect("living enemy");
        if (enemy.x - player.x).hypot(enemy.y - player.y) <= threshold {
            return inputs;
        }
        let target = match waypoint {
            Some(target) => target,
            None => {
                let path = game
                    .section()
                    .shortest_path(tile(player), tile(enemy))
                    .unwrap()
                    .expect("reachable enemy");
                let point = path.get(1).copied().unwrap_or_else(|| tile(enemy));
                let target = Vec2::new(
                    (point.x as f64 + 0.5) * TILE_SIZE_CM,
                    (point.y as f64 + 0.5) * TILE_SIZE_CM,
                );
                waypoint = Some(target);
                target
            }
        };
        let dx = target.x - player.x;
        let dy = target.y - player.y;
        let length = dx.hypot(dy);
        if length < 0.001 {
            waypoint = None;
            continue;
        }
        let scale = 1.0 / length.max(376.70 * STEP.as_secs_f64());
        let command = input(dx * scale, dy * scale, false);
        game.step(command).unwrap();
        inputs.push(command);
        assert_eq!(game.status(), Status::Playing);
    }
    panic!("failed to reach the enemy");
}

#[test]
fn recorded_inputs_replay_combat_from_seed() {
    let mut original = RealtimeGame::new(SEEDS).unwrap();
    let mut commands = approach(&mut original, 220.0);
    for _ in 0..1000 {
        if original.status() != Status::Playing || original.enemy().is_none() {
            break;
        }
        let command = input(0.0, 0.0, true);
        original.step(command).unwrap();
        commands.push(command);
    }
    assert!(original.enemy().is_none());
    let mut replay = RealtimeGame::new(SEEDS).unwrap();
    for command in commands {
        replay.step(command).unwrap();
    }
    assert_eq!(original.tick(), replay.tick());
    assert_eq!(original.player(), replay.player());
    assert_eq!(original.facing(), replay.facing());
    assert_eq!(original.health(), replay.health());
    assert_eq!(original.enemy_health(), replay.enemy_health());
    assert_eq!(original.enemy_action(), replay.enemy_action());
    assert_eq!(original.loot(), replay.loot());
    assert_eq!(original.status(), replay.status());
}

fn encounter(seeds: Seeds) -> RealtimeGame {
    let mut game = RealtimeGame::new(seeds).unwrap();
    approach(&mut game, 220.0);
    for _ in 0..1000 {
        game.step(input(0.0, 0.0, true)).unwrap();
        if game.loot().is_some() || game.status() == Status::Won {
            break;
        }
        assert_eq!(game.status(), Status::Playing);
    }
    if game.status() == Status::Won {
        return game;
    }
    let loot = game.loot().unwrap_or_else(|| panic!("enemy should be defeated for seed {}: player {:?}, enemy {:?}, health {}, enemy health {}, tick {}", seeds.start, game.player(), game.enemy(), game.health(), game.enemy_health(), game.tick()));
    for _ in 0..200 {
        let player = game.player();
        game.step(input(loot.x - player.x, loot.y - player.y, false))
            .unwrap();
        if game.status() == Status::Won {
            return game;
        }
    }
    panic!("loot was not reached");
}

#[test]
fn real_time_encounter_and_loot_are_repeatable() {
    let first = encounter(SEEDS);
    let second = encounter(SEEDS);
    assert_eq!(first.status(), Status::Won);
    assert_eq!(first.tick(), second.tick());
    assert_eq!(first.player(), second.player());
    assert_eq!(first.health(), second.health());
    assert!(first.enemy().is_none());
    assert!(first.loot().is_none());
}

#[test]
fn enemy_pursuit_and_encounter_work_across_generated_sections() {
    for seed in [42, 123, 12345, 20261205] {
        assert_eq!(
            encounter(Seeds {
                start: seed,
                session: 13422
            })
            .status(),
            Status::Won
        );
    }
}

#[test]
fn player_moves_continuously_and_invalid_input_does_not_move() {
    let mut game = RealtimeGame::new(SEEDS).unwrap();
    let start = game.player();
    game.step(input(1.0, 0.0, false)).unwrap();
    assert!(game.player().x > start.x);
    assert!(game.player().x < start.x + 10.0);
    let before = game.player();
    let tick = game.tick();
    assert!(game.step(input(f64::NAN, 0.0, false)).is_err());
    assert_eq!(game.player(), before);
    assert_eq!(game.tick(), tick);
}

#[test]
fn fixed_tick_inputs_are_independent_of_frame_partitioning() {
    fn run(frames: &[u64]) -> RealtimeGame {
        let mut game = RealtimeGame::new(SEEDS).unwrap();
        let mut clock = FixedStepClock::new(STEP).unwrap();
        for frame in frames {
            let ticks = clock
                .advance(std::time::Duration::from_millis(*frame))
                .unwrap();
            for _ in 0..ticks {
                let command = if game.tick() < 30 {
                    input(1.0, 0.0, false)
                } else {
                    input(0.0, 0.0, true)
                };
                game.step(command).unwrap();
            }
        }
        game
    }
    let a = run(&[1000]);
    let b = run(&[17, 103, 210, 70, 600]);
    assert_eq!(a.tick(), 50);
    assert_eq!(a.player(), b.player());
    assert_eq!(a.enemy(), b.enemy());
    assert_eq!(a.health(), b.health());
    assert_eq!(a.enemy_health(), b.enemy_health());
}

#[test]
#[ignore = "manual release-mode performance probe"]
fn realtime_performance_probe() {
    let start = std::time::Instant::now();
    let mut ticks = 0;
    for _ in 0..20 {
        let mut game = RealtimeGame::new(SEEDS).unwrap();
        for _ in 0..300 {
            game.step(input(0.0, 0.0, false)).unwrap();
            ticks += 1;
        }
    }
    let elapsed = start.elapsed();
    println!("{ticks} ticks across 20 generated encounters in {elapsed:?}; {:.0} ns/tick including generation", elapsed.as_nanos() as f64 / ticks as f64);
}

#[test]
#[ignore = "manual release-mode performance probe"]
fn realtime_combat_performance_probe() {
    let start = std::time::Instant::now();
    let mut ticks = 0;
    for seed in [42, 123, 12345, 20261205].into_iter().cycle().take(8) {
        let game = encounter(Seeds {
            start: seed,
            session: 13422,
        });
        ticks += game.tick();
    }
    let elapsed = start.elapsed();
    println!(
        "{ticks} ticks across 8 scripted encounters in {elapsed:?}; {:.0} ns/tick including generation and test navigation",
        elapsed.as_nanos() as f64 / ticks as f64
    );
}
