use tbc_simulation::combat::{Attack, AttackEvents, AttackInputs, CombatError, Health};

fn inputs() -> AttackInputs {
    AttackInputs {
        clip_length: 2.0,
        start: None,
        end: None,
        hit: None,
        play_rate: 1.0,
        haste: 0.0,
    }
}

#[test]
fn health_initialization_damage_and_death() {
    assert_eq!(Health::new(None).unwrap().current(), 100.0);
    let mut health = Health::new(Some(35.0)).unwrap();
    assert_eq!(health.max(), 35.0);
    health.apply_damage(0.0).unwrap();
    health.apply_damage(-3.0).unwrap();
    assert_eq!(health.current(), 35.0);
    health.apply_damage(12.5).unwrap();
    assert_eq!(health.current(), 22.5);
    health.apply_damage(50.0).unwrap();
    assert!(health.is_dead());
    assert_eq!(health.current(), 0.0);
    health.apply_damage(1.0).unwrap();
    assert_eq!(health.current(), 0.0);
    let mut zero = Health::new(Some(0.0)).unwrap();
    assert!(zero.is_dead());
    zero.apply_damage(1.0).unwrap();
    assert_eq!(zero.current(), 0.0);
}

#[test]
fn health_rejects_nonfinite_inputs_without_mutation() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        assert_eq!(Health::new(Some(value)), Err(CombatError::InvalidMaxHealth));
    }
    let mut health = Health::new(None).unwrap();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(health.apply_damage(value), Err(CombatError::InvalidDamage));
        assert_eq!(health.current(), 100.0);
    }
}

#[test]
fn timing_uses_selected_values_fallbacks_and_clamp() {
    let base = Attack::new(inputs()).unwrap();
    assert_eq!((base.duration(), base.hit_time()), (2.0, 1.0));
    let configured = Attack::new(AttackInputs {
        start: Some(0.5),
        end: Some(1.5),
        hit: Some(1.0),
        play_rate: 2.0,
        haste: 0.5,
        ..inputs()
    })
    .unwrap();
    assert_eq!(configured.duration(), 1.0 / 3.0);
    assert_eq!(configured.hit_time(), 0.5 / 3.0);
    let fallback = Attack::new(AttackInputs {
        start: Some(0.5),
        end: Some(0.5),
        play_rate: -1.0,
        haste: -0.5,
        hit: Some(-1.0),
        ..inputs()
    })
    .unwrap();
    assert_eq!(fallback.duration(), 30.0);
    assert_eq!(fallback.hit_time(), 0.05);
    let high_hit = Attack::new(AttackInputs {
        hit: Some(99.0),
        ..inputs()
    })
    .unwrap();
    assert_eq!(high_hit.hit_time(), high_hit.duration());
}

#[test]
fn exact_boundaries_emit_hit_once_and_finish() {
    let mut attack = Attack::new(inputs()).unwrap();
    assert_eq!(attack.advance(0.75).unwrap(), AttackEvents::default());
    assert_eq!(
        attack.advance(0.25).unwrap(),
        AttackEvents {
            hit: true,
            finished: false
        }
    );
    assert_eq!(attack.advance(0.0).unwrap(), AttackEvents::default());
    assert_eq!(
        attack.advance(1.0).unwrap(),
        AttackEvents {
            hit: false,
            finished: true
        }
    );
    assert_eq!(attack.advance(4.0).unwrap(), AttackEvents::default());
}

#[test]
fn large_tick_and_partitioned_ticks_emit_the_same_events() {
    let mut large = Attack::new(inputs()).unwrap();
    assert_eq!(
        large.advance(3.0).unwrap(),
        AttackEvents {
            hit: true,
            finished: true
        }
    );
    let mut partitioned = Attack::new(inputs()).unwrap();
    let mut hits = 0;
    let mut finishes = 0;
    for delta in [0.25, 0.75, 0.5, 0.5, 1.0] {
        let events = partitioned.advance(delta).unwrap();
        hits += u32::from(events.hit);
        finishes += u32::from(events.finished);
    }
    assert_eq!((hits, finishes), (1, 1));
    assert_eq!(large, partitioned);
}

#[test]
fn short_duration_preserves_source_clamp_and_tick_order() {
    let short = AttackInputs {
        clip_length: 0.04,
        ..inputs()
    };
    let mut split = Attack::new(short).unwrap();
    assert_eq!(split.hit_time(), 0.05);
    assert_eq!(
        split.advance(0.04).unwrap(),
        AttackEvents {
            hit: false,
            finished: true
        }
    );
    assert_eq!(split.advance(0.01).unwrap(), AttackEvents::default());
    let mut large = Attack::new(short).unwrap();
    assert_eq!(
        large.advance(0.05).unwrap(),
        AttackEvents {
            hit: true,
            finished: true
        }
    );
    let end_hit = Attack::new(AttackInputs {
        hit: Some(0.1),
        ..short
    })
    .unwrap();
    assert_eq!(end_hit.hit_time(), 0.05);
}

#[test]
fn invalid_timing_and_elapsed_are_rejected() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for input in [
            AttackInputs {
                clip_length: value,
                ..inputs()
            },
            AttackInputs {
                start: Some(value),
                ..inputs()
            },
            AttackInputs {
                end: Some(value),
                ..inputs()
            },
            AttackInputs {
                hit: Some(value),
                ..inputs()
            },
            AttackInputs {
                play_rate: value,
                ..inputs()
            },
            AttackInputs {
                haste: value,
                ..inputs()
            },
        ] {
            assert_eq!(Attack::new(input), Err(CombatError::InvalidTiming));
        }
    }
    for input in [
        AttackInputs {
            clip_length: -1.0,
            ..inputs()
        },
        AttackInputs {
            clip_length: 0.0,
            ..inputs()
        },
        AttackInputs {
            start: Some(2.0),
            ..inputs()
        },
        AttackInputs {
            haste: -1.0,
            ..inputs()
        },
        AttackInputs {
            haste: -2.0,
            ..inputs()
        },
        AttackInputs {
            play_rate: f64::MAX,
            haste: f64::MAX,
            ..inputs()
        },
        AttackInputs {
            start: Some(-f64::MAX),
            end: Some(f64::MAX),
            ..inputs()
        },
        AttackInputs {
            hit: Some(f64::MAX),
            play_rate: 0.0,
            ..inputs()
        },
    ] {
        assert_eq!(Attack::new(input), Err(CombatError::InvalidTiming));
    }
    let mut attack = Attack::new(inputs()).unwrap();
    let before = attack;
    for value in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(attack.advance(value), Err(CombatError::InvalidElapsed));
        assert_eq!(attack, before);
    }
}
