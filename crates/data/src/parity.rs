//! Schema and validation for measured Unreal Engine 5 parity baseline fixtures.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

/// Measured UE5 parity baseline captured from a deterministic PIE run.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ue5ParityBaseline {
    pub schema_version: u32,
    pub engine_version: String,
    pub level: String,
    pub generator: GeneratorBaseline,
    pub rat_definition: Option<MonsterDefBaseline>,
    pub tier1_monster_definitions: Vec<MonsterDefBaseline>,
    pub player: PlayerBaseline,
    pub start_section: SectionBaseline,
    pub adjacent_section_east: Option<SectionBaseline>,
    pub route: RouteBaseline,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorBaseline {
    pub tile_size_cm: f64,
    pub section_tiles: usize,
    pub block_tiles: usize,
    pub room_height_cm: f64,
    pub corridor_height_cm: f64,
    pub start_seed: i64,
    pub fixed_session_seed: i64,
    pub monster_coverage: f64,
    pub b_combat: bool,
    pub player_max_health: f64,
    pub start_monster_health: f64,
    pub start_monster_damage: f64,
    pub runtime_monster_health: f64,
    pub runtime_monster_damage: f64,
    pub aggro_distance_cm: f64,
    pub lose_distance_cm: f64,
    pub chase_speed_scale: f64,
    pub max_chase_speed_cm_s: f64,
    pub regen_delay_s: f64,
    pub regen_per_second: f64,
    pub respawn_seconds: f64,
    pub container_loot_chance: f64,
    pub max_items_per_container: usize,
    pub tier_health: Vec<f64>,
    pub tier_damage: Vec<f64>,
    pub tier_speed: Vec<f64>,
    pub tier_attack_interval: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonsterDefBaseline {
    pub name: String,
    pub title: String,
    pub tier: u32,
    pub health_factor: f64,
    pub damage_factor: f64,
    pub walk_speed_cm_s: f64,
    pub capsule_radius_cm: f64,
    pub capsule_half_height_cm: f64,
    pub attack_reach_cm: f64,
    pub attack_interval_s: f64,
    pub attack_clip_durations_s: Vec<Option<f64>>,
    pub attack_hit_times_s: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerBaseline {
    pub hero_name: String,
    pub pawn_class: String,
    pub capsule_radius_cm: f64,
    pub capsule_half_height_cm: f64,
    pub max_walk_speed_cm_s: f64,
    pub start_location_cm: [f64; 3],
    pub start_room_center_cm: [f64; 3],
    pub start_room_index: i32,
    pub health: f64,
    pub max_health: f64,
    pub weapon_index: usize,
    pub weapon_name: String,
    pub weapons: Vec<WeaponDefBaseline>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDefBaseline {
    pub name: String,
    pub label: String,
    pub damage: f64,
    pub reach_cm: f64,
    pub arc_deg: f64,
    pub play_rate: f64,
    pub is_spell: bool,
    pub attack_clip_durations_s: Vec<Option<f64>>,
    pub attack_starts_s: Vec<f64>,
    pub attack_ends_s: Vec<f64>,
    pub hit_times_s: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionBaseline {
    pub coord: [i32; 2],
    pub seed: i64,
    pub section_min_cm: [f64; 2],
    pub num_rooms: usize,
    pub reachable_rooms: usize,
    pub num_doors: usize,
    pub num_containers: usize,
    pub monsters_planned: usize,
    pub portals: Vec<PortalBaseline>,
    pub rooms: Vec<RoomBaseline>,
    pub monsters: Vec<SpawnedMonsterBaseline>,
    pub sample_containers: Vec<ContainerBaseline>,
    pub walkable_tile_count: Option<usize>,
    pub walkable_rows: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortalBaseline {
    pub world_cm: [f64; 3],
    pub tile: [usize; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomBaseline {
    pub index: usize,
    pub kind: String,
    pub shape: String,
    pub center_cm: [f64; 3],
    pub bounds_min_cm: [f64; 2],
    pub bounds_max_cm: [f64; 2],
    pub free_tile_count: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnedMonsterBaseline {
    pub spawn_index: i32,
    pub name: String,
    pub title: String,
    pub tier: u32,
    pub room_index: i32,
    pub location_cm: [f64; 3],
    pub capsule_radius_cm: f64,
    pub capsule_half_height_cm: f64,
    pub reach_radius_cm: f64,
    pub health: f64,
    pub max_health: f64,
    pub damage: f64,
    pub walk_speed_cm_s: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContainerBaseline {
    pub index: usize,
    pub kind: String,
    pub room_index: i32,
    pub location_cm: [f64; 3],
    pub looted: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteBaseline {
    pub wall_traces_from_start_center: BTreeMap<String, WallTraceBaseline>,
    pub player_attack_trace: Option<PlayerAttackTrace>,
    pub enemy_attack_trace: Option<EnemyAttackTrace>,
    pub carry_state_lines: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallTraceBaseline {
    pub hit: bool,
    pub distance_cm: Option<f64>,
    pub impact_cm: Option<[f64; 3]>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerAttackTrace {
    pub spawn_index: i32,
    pub monster_name: String,
    pub monster_title: String,
    pub center_distance_cm: f64,
    pub attack_started: bool,
    pub first_hit_time_s: Option<f64>,
    pub first_attack_duration_s: f64,
    pub monster_hp_before: f64,
    pub monster_max_hp: f64,
    pub monster_hp_after_first_hit: f64,
    pub first_hit_damage: f64,
    pub swings_to_kill: usize,
    pub monster_dead: bool,
    pub player_kills_after: usize,
    pub player_damage_dealt_total: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyAttackTrace {
    pub spawn_index: i32,
    pub monster_name: String,
    pub monster_title: String,
    pub monster_damage_stat: f64,
    pub player_hp_before: f64,
    pub player_hp_after: f64,
    pub damage_taken: f64,
    pub notice_time_s: Option<f64>,
    pub hit_time_s: Option<f64>,
    pub enemy_attacks_made: usize,
    pub enemy_hits_landed: usize,
}

/// A malformed JSON document or an invalid UE5 parity baseline fixture.
#[derive(Debug)]
pub enum ParityBaselineError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ParityBaselineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid UE5 parity baseline JSON: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid UE5 parity baseline: {message}"),
        }
    }
}

impl Error for ParityBaselineError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Parse and validate a captured UE5 parity baseline JSON fixture.
pub fn parse_ue5_parity_baseline(json: &str) -> Result<Ue5ParityBaseline, ParityBaselineError> {
    let data: Ue5ParityBaseline = serde_json::from_str(json).map_err(ParityBaselineError::Json)?;
    if data.schema_version != 1 {
        return Err(ParityBaselineError::Invalid(format!(
            "unsupported schema_version {}",
            data.schema_version
        )));
    }
    if data.engine_version.trim().is_empty() || data.level.trim().is_empty() {
        return Err(ParityBaselineError::Invalid(
            "engine_version and level must not be empty".into(),
        ));
    }
    if data.generator.tile_size_cm <= 0.0
        || !data.generator.tile_size_cm.is_finite()
        || data.generator.section_tiles == 0
        || data.generator.block_tiles == 0
        || data.generator.section_tiles % data.generator.block_tiles != 0
    {
        return Err(ParityBaselineError::Invalid(
            "generator tile/section/block dimensions must be positive and divisible".into(),
        ));
    }
    if data.player.capsule_radius_cm <= 0.0
        || data.player.max_health <= 0.0
        || data.player.max_walk_speed_cm_s <= 0.0
        || data.player.weapons.is_empty()
    {
        return Err(ParityBaselineError::Invalid(
            "player baseline must have positive capsule, health, speed and at least one weapon"
                .into(),
        ));
    }
    let sec = &data.start_section;
    if sec.num_rooms == 0 || sec.rooms.len() != sec.num_rooms {
        return Err(ParityBaselineError::Invalid(
            "start_section room count does not match rooms list".into(),
        ));
    }
    if let Some(rows) = &sec.walkable_rows {
        let side = data.generator.section_tiles;
        if rows.len() != side {
            return Err(ParityBaselineError::Invalid(format!(
                "walkable_rows length {} does not match section_tiles {side}",
                rows.len()
            )));
        }
        let mut count = 0usize;
        for (row_idx, row) in rows.iter().enumerate() {
            if row.len() != side {
                return Err(ParityBaselineError::Invalid(format!(
                    "walkable_rows[{row_idx}] width {} does not match section_tiles {side}",
                    row.len()
                )));
            }
            for byte in row.bytes() {
                match byte {
                    b'.' => count += 1,
                    b'#' => {}
                    other => {
                        return Err(ParityBaselineError::Invalid(format!(
                            "walkable_rows[{row_idx}] contains invalid tile byte {other:?}"
                        )));
                    }
                }
            }
        }
        if sec.walkable_tile_count != Some(count) {
            return Err(ParityBaselineError::Invalid(format!(
                "walkable_tile_count {:?} does not match counted walkable tiles {count}",
                sec.walkable_tile_count
            )));
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsupported_schema_version() {
        let fixture = include_str!("../../../fixtures/ue5-parity-baseline.json");
        let modified = fixture.replace("\"schema_version\": 1", "\"schema_version\": 99");
        assert!(matches!(
            parse_ue5_parity_baseline(&modified),
            Err(ParityBaselineError::Invalid(_))
        ));
    }

    #[test]
    fn validates_checked_in_ue5_parity_baseline() {
        let fixture = include_str!("../../../fixtures/ue5-parity-baseline.json");
        let parsed = parse_ue5_parity_baseline(fixture).expect("fixture must be valid");
        assert_eq!(parsed.level, "random_dungeonmagic_level5");
        assert_eq!(parsed.player.hero_name, "Warrior");
        assert_eq!(parsed.start_section.num_rooms, 49);
        assert_eq!(parsed.start_section.portals.len(), 12);
    }
}
