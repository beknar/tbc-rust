use std::collections::BTreeSet;

use tbc_data::{parse_ue5_parity_baseline, Ue5ParityBaseline};
use tbc_generation::{generate, Point, Seeds, BLOCK_TILES, SECTION_TILES};
use tbc_simulation::combat::{Attack, AttackInputs, Health};
use tbc_simulation::enemy::{Enemy, EnemyAction, EnemyConfig, Observation};
use tbc_simulation::melee::{self, Strike, Target};
use tbc_simulation::movement::Vec2;
use tbc_simulation::realtime::TILE_SIZE_CM;

fn baseline() -> Ue5ParityBaseline {
    parse_ue5_parity_baseline(include_str!("../../../fixtures/ue5-parity-baseline.json"))
        .expect("checked-in UE5 parity baseline must parse")
}

#[test]
fn start_section_topology_and_portals_match_ue5_baseline() {
    let ue = baseline();
    assert_eq!(SECTION_TILES, ue.generator.section_tiles);
    assert_eq!(BLOCK_TILES, ue.generator.block_tiles);
    assert!((TILE_SIZE_CM - ue.generator.tile_size_cm).abs() < 1e-6);

    let seeds = Seeds {
        start: ue.generator.start_seed as u64,
        session: ue.generator.fixed_session_seed as u64,
    };
    let rust_section = generate(seeds, (0, 0));

    assert_eq!(rust_section.rooms.len(), ue.start_section.num_rooms);
    assert_eq!(ue.start_section.reachable_rooms, ue.start_section.num_rooms);

    let ue_portals: BTreeSet<(usize, usize)> = ue
        .start_section
        .portals
        .iter()
        .map(|p| (p.tile[0], p.tile[1]))
        .collect();
    let rust_portals: BTreeSet<(usize, usize)> =
        rust_section.portals.iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(
        rust_portals, ue_portals,
        "all 12 edge portal tile coordinates must match UE5"
    );

    // Verify all 12 portals are reachable from the start room lane in Rust just as in UE5.
    let start_lane = rust_section.rooms[24].lane;
    for &(px, py) in &ue_portals {
        let path = rust_section
            .shortest_path(start_lane, Point { x: px, y: py })
            .expect("portal path query should succeed");
        assert!(path.is_some(), "portal ({px}, {py}) must be reachable");
    }
}

#[test]
fn warrior_dagger_timing_and_damage_match_ue5_measured_trace() {
    let ue = baseline();
    let dagger = &ue.player.weapons[0];
    assert_eq!(dagger.name, "Dagger");
    let trace = ue
        .route
        .player_attack_trace
        .as_ref()
        .expect("player_attack_trace must be present");

    let inputs = AttackInputs {
        clip_length: dagger.attack_clip_durations_s[0].expect("clip length"),
        start: Some(dagger.attack_starts_s[0]),
        end: Some(dagger.attack_ends_s[0]),
        hit: Some(dagger.hit_times_s[0]),
        play_rate: dagger.play_rate,
        haste: 0.0,
    };
    let mut attack = Attack::new(inputs).expect("UE5 Dagger timing must be valid");
    let mut elapsed = 0.0;
    let mut hit_at = None;
    let dt = 0.005;
    while elapsed < 2.0 {
        let events = attack.advance(dt).expect("advance must succeed");
        elapsed += dt;
        if events.hit && hit_at.is_none() {
            hit_at = Some(elapsed);
        }
        if events.finished {
            break;
        }
    }
    let hit_at = hit_at.expect("Dagger swing must fire a hit");
    let ue_hit = trace.first_hit_time_s.expect("UE5 hit time");
    // Within one UE5 PIE frame (~20 ms) of the live PIE measurement.
    assert!(
        (hit_at - ue_hit).abs() < 0.03,
        "Rust hit time {hit_at:.4}s vs UE5 {ue_hit:.4}s"
    );
    assert!(
        (elapsed - trace.first_attack_duration_s).abs() < 0.03,
        "Rust duration {elapsed:.4}s vs UE5 {:.4}s",
        trace.first_attack_duration_s
    );

    // Verify melee reach & arc with UE5's measured Dagger and target capsule radius.
    let target_monster = ue
        .start_section
        .monsters
        .iter()
        .find(|m| m.spawn_index == trace.spawn_index)
        .expect("target monster must be in start_section");
    let strike = Strike {
        position: Vec2::new(0.0, 0.0),
        facing: Vec2::new(1.0, 0.0),
        reach: dagger.reach_cm,
        arc_degrees: dagger.arc_deg,
    };
    // Center distance <= reach + target_radius (150 + 40 = 190 cm) hits.
    assert!(melee::hits(
        strike,
        Target {
            position: Vec2::new(185.0, 0.0),
            radius: target_monster.capsule_radius_cm,
            vertical_span: 0.0,
            alive: true,
        }
    )
    .unwrap());

    // Verify 4 hits at Warrior's measured 14.3 damage kill the 49 HP Half_Creature_05
    // with exact total damage 57.2 (matching UE5 player_damage_dealt_total).
    let mut hp = Health::new(Some(trace.monster_max_hp)).unwrap();
    let mut total_dealt = 0.0;
    let mut hits_landed = 0;
    while !hp.is_dead() {
        hp.apply_damage(trace.first_hit_damage).unwrap();
        total_dealt += trace.first_hit_damage;
        hits_landed += 1;
    }
    assert_eq!(hits_landed, 4);
    assert!((total_dealt - trace.player_damage_dealt_total).abs() < 1e-6);
}

#[test]
fn rat_enemy_state_machine_accepts_measured_ue5_definition() {
    let ue = baseline();
    let rat = ue
        .rat_definition
        .as_ref()
        .expect("Rat definition must be present");
    let tier1_interval = ue.generator.tier_attack_interval[0];
    let cfg = EnemyConfig {
        max_health: (ue.generator.player_max_health
            * ue.generator.tier_health[0]
            * rat.health_factor)
            .round(),
        aggro_distance: ue.generator.aggro_distance_cm,
        lose_distance: ue.generator.lose_distance_cm,
        reach: rat.attack_reach_cm,
        clip_length: rat.attack_clip_durations_s[0].expect("rat clip length"),
        hit_time: rat.attack_hit_times_s[0],
        attack_interval: rat.attack_interval_s * tier1_interval,
        flinch_duration: 0.3,
    };
    let mut enemy = Enemy::new(cfg).expect("UE5 Rat config must be valid");

    // Step 1: within aggro distance and engagement reach (gap <= 0.7 * 95 = 66.5 cm).
    let close = Observation {
        target_alive: true,
        distance: 136.0,
        gap: 60.0,
        vertical_span: 0.0,
        facing_dot: 1.0,
        same_tile: true,
        path_length: Some(136.0),
    };
    let mut started_at = None;
    let mut hit_time = None;
    let mut elapsed = 0.0;
    let dt = 0.02;
    while elapsed < 2.0 {
        let out = enemy.step(dt, close).expect("step must succeed");
        elapsed += dt;
        if out.attack_started && started_at.is_none() {
            started_at = Some(elapsed);
        }
        if out.hit && hit_time.is_none() {
            hit_time = Some(elapsed - started_at.expect("attack must start before hit"));
            break;
        }
        assert!(matches!(
            out.action,
            EnemyAction::Swing | EnemyAction::Chase | EnemyAction::Engaged | EnemyAction::Idle
        ));
    }
    let hit_time = hit_time.expect("UE5 Rat must land a hit in reach");
    assert!(
        (hit_time - rat.attack_hit_times_s[0]).abs() <= dt + 1e-6,
        "Rat hit landed at {hit_time:.3}s vs UE5 hit_time {:.3}s",
        rat.attack_hit_times_s[0]
    );
}
