use tbc_generation::Seeds;
use tbc_simulation::movement::Vec2;
use tbc_simulation::realtime::{Input, RealtimeGame, STEP};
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
fn enemy_pursues_and_attacks_without_player_input() {
    let mut game = RealtimeGame::new(SEEDS).unwrap();
    let initial_enemy = game.enemy().unwrap();
    for _ in 0..1500 {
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
    for _ in 0..1000 {
        game.step(input(0.0, 0.0, false)).unwrap();
        if game.status() == Status::Dead {
            break;
        }
    }
    assert_eq!(game.status(), Status::Dead);
    assert!(game.step(input(0.0, 0.0, false)).is_err());
}

fn encounter(seeds: Seeds) -> RealtimeGame {
    let mut game = RealtimeGame::new(seeds).unwrap();
    for _ in 0..10000 {
        game.step(input(0.0, 0.0, true)).unwrap();
        if game.loot().is_some() {
            break;
        }
        assert_eq!(game.status(), Status::Playing);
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
