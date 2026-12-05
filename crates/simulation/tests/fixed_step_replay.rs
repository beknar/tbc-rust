use std::time::Duration;

use tbc_generation::Seeds;
use tbc_simulation::{Action, Direction, Game, Replay, ReplayError, ReplayRunner, Status};

fn seeds() -> Seeds {
    Seeds {
        start: 20261011,
        session: 13422,
    }
}

fn replay() -> Replay {
    let mut replay = Replay::new();
    replay.record(1, Action::Move(Direction::North)).unwrap();
    replay.record(3, Action::Move(Direction::East)).unwrap();
    replay.record(7, Action::Wait).unwrap();
    replay
}

#[test]
fn replay_is_independent_of_elapsed_frame_partitioning() {
    let mut one_large_frame =
        ReplayRunner::new(seeds(), Duration::from_millis(10), replay()).unwrap();
    let report = one_large_frame.advance(Duration::from_millis(70)).unwrap();
    assert_eq!(report.ticks_advanced, 7);
    assert_eq!(report.actions_applied, 3);
    assert_eq!(report.tick, 7);

    let mut partitioned =
        ReplayRunner::new(seeds(), Duration::from_millis(10), replay()).unwrap();
    let mut actions_applied = 0;
    for frame in [
        Duration::from_millis(15),
        Duration::from_millis(25),
        Duration::from_millis(30),
    ] {
        actions_applied += partitioned.advance(frame).unwrap().actions_applied;
    }
    assert_eq!(actions_applied, 3);
    assert_eq!(partitioned.tick(), 7);
    assert_eq!(partitioned.game(), one_large_frame.game());
    assert_eq!(partitioned.game().turns(), 3);
    assert!(partitioned.is_complete());
}

#[test]
fn replay_waits_for_tick_boundaries_and_preserves_turn_based_game_rules() {
    let mut runner = ReplayRunner::new(seeds(), Duration::from_millis(10), replay()).unwrap();
    let initial = Game::new(seeds());
    assert_eq!(runner.advance(Duration::from_millis(9)).unwrap().tick, 0);
    assert_eq!(runner.game(), &initial);

    let report = runner.advance(Duration::from_millis(11)).unwrap();
    assert_eq!(report.tick, 2);
    assert_eq!(report.actions_applied, 1);
    assert_eq!(runner.game().turns(), 1);

    let report = runner.advance(Duration::from_millis(50)).unwrap();
    assert_eq!(report.tick, 7);
    assert_eq!(report.actions_applied, 2);
    assert_eq!(runner.game().turns(), 3);
    assert_ne!(runner.game().player(), initial.player());
}

#[test]
fn replay_halts_and_reports_gameplay_errors() {
    let mut replay = Replay::new();
    for tick in 1..=200 {
        replay.record(tick, Action::Wait).unwrap();
    }
    let mut runner = ReplayRunner::new(seeds(), Duration::from_millis(1), replay).unwrap();
    let error = runner.advance(Duration::from_millis(200)).unwrap_err();
    assert!(matches!(error, ReplayError::Game(_)));
    assert_eq!(runner.game().status(), Status::Dead);
    assert!(matches!(
        runner.advance(Duration::ZERO),
        Err(ReplayError::Halted)
    ));
}
