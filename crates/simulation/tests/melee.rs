use tbc_simulation::combat::{AttackEvents, AttackInputs};
use tbc_simulation::melee::{
    damage, hits, AttackController, DamageInputs, MeleeError, Strike, Target,
};
use tbc_simulation::movement::Vec2;

fn strike() -> Strike {
    Strike {
        position: Vec2::new(0.0, 0.0),
        facing: Vec2::new(1.0, 0.0),
        reach: 100.0,
        arc_degrees: 90.0,
    }
}

fn target(x: f64, y: f64) -> Target {
    Target {
        position: Vec2::new(x, y),
        radius: 20.0,
        vertical_span: 0.0,
        alive: true,
    }
}

fn timing() -> AttackInputs {
    AttackInputs {
        clip_length: 1.0,
        start: None,
        end: None,
        hit: Some(0.5),
        play_rate: 1.0,
        haste: 0.0,
    }
}

#[test]
fn reaches_target_surface_and_respects_vertical_and_dead_boundaries() {
    assert!(hits(strike(), target(120.0, 0.0)).unwrap());
    assert!(!hits(strike(), target(120.01, 0.0)).unwrap());
    assert!(hits(
        strike(),
        Target {
            vertical_span: 260.0,
            ..target(80.0, 0.0)
        }
    )
    .unwrap());
    assert!(!hits(
        strike(),
        Target {
            vertical_span: 260.01,
            ..target(80.0, 0.0)
        }
    )
    .unwrap());
    assert!(!hits(
        strike(),
        Target {
            alive: false,
            ..target(80.0, 0.0)
        }
    )
    .unwrap());
}

#[test]
fn arc_applies_to_distant_targets_but_not_close_surfaces() {
    assert!(hits(strike(), target(80.0, 40.0)).unwrap());
    assert!(!hits(strike(), target(40.0, 80.0)).unwrap());
    assert!(!hits(strike(), target(-61.0, 0.0)).unwrap());
    assert!(hits(strike(), target(-60.0, 0.0)).unwrap());
    assert!(hits(strike(), target(0.0, 0.0)).unwrap());
    let wide = Strike {
        arc_degrees: 360.0,
        ..strike()
    };
    assert!(hits(wide, target(-100.0, 0.0)).unwrap());
    let scaled = Strike {
        facing: Vec2::new(f64::MAX, 0.0),
        ..strike()
    };
    assert!(hits(scaled, target(80.0, 0.0)).unwrap());
}

#[test]
fn each_candidate_is_evaluated_independently() {
    let candidates = [target(80.0, 0.0), target(-100.0, 0.0), target(120.0, 0.0)];
    let results: Vec<_> = candidates
        .into_iter()
        .map(|candidate| hits(strike(), candidate).unwrap())
        .collect();
    assert_eq!(results, [true, false, true]);
}

#[test]
fn invalid_geometry_is_reported() {
    for bad in [
        Strike {
            facing: Vec2::new(0.0, 0.0),
            ..strike()
        },
        Strike {
            facing: Vec2::new(f64::NAN, 1.0),
            ..strike()
        },
        Strike {
            reach: -1.0,
            ..strike()
        },
        Strike {
            arc_degrees: 361.0,
            ..strike()
        },
        Strike {
            position: Vec2::new(-f64::MAX, 0.0),
            ..strike()
        },
    ] {
        let target = if bad.position.x == -f64::MAX {
            target(f64::MAX, 0.0)
        } else {
            target(0.0, 0.0)
        };
        assert_eq!(hits(bad, target), Err(MeleeError::InvalidGeometry));
    }
    assert_eq!(
        hits(
            strike(),
            Target {
                radius: -1.0,
                ..target(1.0, 0.0)
            }
        ),
        Err(MeleeError::InvalidGeometry)
    );
}

#[test]
fn attack_gate_uses_per_weapon_cooldown_from_start() {
    let mut controller = AttackController::new();
    assert!(!controller.start("sword", timing(), 2.0, false).unwrap());
    assert!(controller.start("sword", timing(), 2.0, true).unwrap());
    assert!(!controller.start("axe", timing(), 0.0, true).unwrap());
    assert_eq!(
        controller.advance(0.5).unwrap(),
        AttackEvents {
            hit: true,
            finished: false
        }
    );
    assert_eq!(
        controller.advance(0.5).unwrap(),
        AttackEvents {
            hit: false,
            finished: true
        }
    );
    assert!(!controller.start("sword", timing(), 2.0, true).unwrap());
    assert!(controller.start("axe", timing(), 0.0, true).unwrap());
    controller.interrupt();
    assert!(!controller.start("sword", timing(), 2.0, true).unwrap());
    controller.advance(1.0).unwrap();
    assert!(controller.start("sword", timing(), 2.0, true).unwrap());
    controller.interrupt();
    assert!(!controller.start("sword", timing(), 2.0, true).unwrap());
}

#[test]
fn invalid_timing_and_time_do_not_change_active_attack() {
    let mut controller = AttackController::new();
    assert_eq!(
        controller.start("", timing(), 1.0, true),
        Err(MeleeError::InvalidWeapon)
    );
    assert_eq!(
        controller.start("sword", timing(), f64::NAN, true),
        Err(MeleeError::InvalidWeapon)
    );
    assert!(controller.start("sword", timing(), 1.0, true).unwrap());
    assert_eq!(
        controller.advance(f64::INFINITY),
        Err(MeleeError::InvalidElapsed)
    );
    assert!(controller.is_attacking());
    assert_eq!(
        controller.advance(0.5).unwrap(),
        AttackEvents {
            hit: true,
            finished: false
        }
    );
}

#[test]
fn damage_applies_resolved_modifiers_and_rejects_bad_values() {
    let input = DamageInputs {
        weapon_damage: 20.0,
        melee_bonus: 0.25,
        other_multiplier: 1.2,
        mana_blade_bonus: 3.0,
    };
    assert_eq!(damage(input), Ok(33.0));
    for bad in [
        DamageInputs {
            weapon_damage: -1.0,
            ..input
        },
        DamageInputs {
            melee_bonus: -1.1,
            ..input
        },
        DamageInputs {
            other_multiplier: f64::NAN,
            ..input
        },
        DamageInputs {
            mana_blade_bonus: f64::INFINITY,
            ..input
        },
        DamageInputs {
            weapon_damage: f64::MAX,
            other_multiplier: 2.0,
            ..input
        },
    ] {
        assert_eq!(damage(bad), Err(MeleeError::InvalidDamage));
    }
}
