use tbc_simulation::enemy::{Enemy, EnemyAction, EnemyConfig, EnemyError, Observation};

fn config() -> EnemyConfig {
    EnemyConfig {
        max_health: 30.0,
        aggro_distance: 1000.0,
        lose_distance: 1500.0,
        reach: 100.0,
        clip_length: 1.0,
        hit_time: 0.4,
        attack_interval: 0.8,
        flinch_duration: 0.3,
    }
}

fn observe() -> Observation {
    Observation {
        target_alive: true,
        distance: 500.0,
        gap: 428.0,
        vertical_span: 0.0,
        facing_dot: 1.0,
        same_tile: false,
        path_length: Some(900.0),
    }
}

#[test]
fn notices_only_when_close_and_path_is_not_too_long() {
    let mut enemy = Enemy::new(config()).unwrap();
    assert_eq!(
        enemy
            .step(
                0.1,
                Observation {
                    distance: 1001.0,
                    ..observe()
                }
            )
            .unwrap()
            .action,
        EnemyAction::Idle
    );
    assert_eq!(
        enemy
            .step(
                0.1,
                Observation {
                    path_length: None,
                    ..observe()
                }
            )
            .unwrap()
            .action,
        EnemyAction::Idle
    );
    assert_eq!(
        enemy
            .step(
                0.1,
                Observation {
                    path_length: Some(2200.1),
                    ..observe()
                }
            )
            .unwrap()
            .action,
        EnemyAction::Idle
    );
    assert_eq!(
        enemy
            .step(
                0.1,
                Observation {
                    vertical_span: 300.1,
                    ..observe()
                }
            )
            .unwrap()
            .action,
        EnemyAction::Idle
    );
    assert_eq!(
        enemy
            .step(
                0.1,
                Observation {
                    path_length: Some(2200.0),
                    ..observe()
                }
            )
            .unwrap()
            .action,
        EnemyAction::Chase
    );
    assert!(enemy.is_aggro());
    assert_eq!(
        enemy
            .step(
                0.1,
                Observation {
                    distance: 1501.0,
                    ..observe()
                }
            )
            .unwrap()
            .action,
        EnemyAction::Idle
    );
    assert!(!enemy.is_aggro());
}

#[test]
fn attack_hits_once_then_cooldown_starts_on_completion() {
    let mut enemy = Enemy::new(config()).unwrap();
    let close = Observation {
        distance: 100.0,
        gap: 70.0,
        ..observe()
    };
    assert!(
        !enemy
            .step(
                0.1,
                Observation {
                    facing_dot: 0.6,
                    ..close
                }
            )
            .unwrap()
            .attack_started
    );
    assert!(enemy.step(0.1, close).unwrap().attack_started);
    assert!(!enemy.step(0.2, close).unwrap().hit);
    let hit = enemy.step(0.2, close).unwrap();
    assert!(hit.hit);
    assert!(!enemy.step(0.1, close).unwrap().hit);
    assert!(enemy.step(0.5, close).unwrap().attack_finished);
    assert!(!enemy.step(0.4, close).unwrap().attack_started);
    assert!(enemy.step(0.4, close).unwrap().attack_started);
}

#[test]
fn swing_checks_range_height_and_facing_at_hit_time() {
    for miss in [
        Observation {
            gap: 130.01,
            ..observe()
        },
        Observation {
            vertical_span: 260.0,
            ..observe()
        },
        Observation {
            facing_dot: 0.3,
            ..observe()
        },
    ] {
        let mut enemy = Enemy::new(config()).unwrap();
        let close = Observation {
            distance: 100.0,
            gap: 70.0,
            ..observe()
        };
        assert!(enemy.step(0.1, close).unwrap().attack_started);
        assert!(!enemy.step(0.4, miss).unwrap().hit);
        assert!(!enemy.step(0.6, close).unwrap().hit);
    }
}

#[test]
fn damage_wakes_flinch_cancels_and_death_is_terminal() {
    let mut enemy = Enemy::new(config()).unwrap();
    let close = Observation {
        distance: 100.0,
        gap: 70.0,
        ..observe()
    };
    assert!(enemy.step(0.1, close).unwrap().attack_started);
    enemy.damage(5.0, true).unwrap();
    assert!(enemy.is_aggro());
    assert_eq!(enemy.health(), 25.0);
    assert_eq!(enemy.step(0.3, close).unwrap().action, EnemyAction::Stunned);
    assert!(!enemy.step(0.1, close).unwrap().attack_started);
    assert!(enemy.step(0.051, close).unwrap().attack_started);
    enemy.damage(100.0, true).unwrap();
    assert!(enemy.is_dead());
    assert_eq!(enemy.step(0.5, close).unwrap().action, EnemyAction::Dead);
    enemy.damage(1.0, true).unwrap();
    assert!(!enemy.is_aggro());
}

#[test]
fn invalid_inputs_are_rejected_without_state_change() {
    assert!(Enemy::new(EnemyConfig {
        clip_length: 0.0,
        ..config()
    })
    .is_err());
    assert!(Enemy::new(EnemyConfig {
        reach: f64::INFINITY,
        ..config()
    })
    .is_err());
    let mut enemy = Enemy::new(config()).unwrap();
    assert_eq!(enemy.step(-1.0, observe()), Err(EnemyError::InvalidElapsed));
    assert_eq!(
        enemy.step(
            0.1,
            Observation {
                facing_dot: 2.0,
                ..observe()
            }
        ),
        Err(EnemyError::InvalidObservation)
    );
    assert!(enemy.damage(f64::NAN, true).is_err());
    assert_eq!(enemy.health(), 30.0);
    assert!(!enemy.is_aggro());
}
