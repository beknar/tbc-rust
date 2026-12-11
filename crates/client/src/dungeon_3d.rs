use bevy::prelude::*;
use tbc_generation::{Point, Section, SECTION_TILES};
use tbc_simulation::movement::Vec2 as SimVec2;
use tbc_simulation::realtime::TILE_SIZE_CM;

pub const TILE: f32 = 1.0;
pub const WALL_HEIGHT: f32 = 1.8;
pub const PLAYER_EYE_HEIGHT: f32 = 0.55;
pub const DEFAULT_CAMERA_DISTANCE: f32 = 3.2;
pub const DEFAULT_CAMERA_PITCH: f32 = 0.36;
pub const MIN_CAMERA_DISTANCE: f32 = 1.2;
pub const MAX_CAMERA_DISTANCE: f32 = 6.5;
pub const MIN_CAMERA_PITCH: f32 = 0.12;
pub const MAX_CAMERA_PITCH: f32 = 1.15;

#[derive(Component)]
pub struct SectionFloor;

#[derive(Component)]
pub struct SectionWall;

#[derive(Component)]
pub struct SectionCeiling;

#[derive(Component)]
pub struct SectionProp;

#[derive(Component)]
pub struct PlayerTorch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    ThirdPerson,
    Overhead,
}

#[derive(Resource, Clone, Copy, Debug)]
pub struct CameraRig {
    pub mode: CameraMode,
    /// Radians around +Y; 0 looks North (-Z), positive rotates counter-clockwise (left).
    pub yaw: f32,
    /// Radians above horizontal; positive elevates the camera behind the hero.
    pub pitch: f32,
    /// Desired boom length behind the hero in world units.
    pub distance: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            mode: CameraMode::ThirdPerson,
            yaw: 0.0,
            pitch: DEFAULT_CAMERA_PITCH,
            distance: DEFAULT_CAMERA_DISTANCE,
        }
    }
}

#[derive(Clone)]
pub struct DungeonKitScenes {
    pub floor: Handle<Scene>,
    pub floor_detail: Handle<Scene>,
    pub wall: Handle<Scene>,
    pub column: Handle<Scene>,
    pub gate: Handle<Scene>,
    pub barrel: Handle<Scene>,
}

#[derive(Resource)]
pub struct DungeonAssets {
    pub coord: (i32, i32),
    pub floor_mesh: Handle<Mesh>,
    pub floor_material: Handle<StandardMaterial>,
    pub wall_mesh: Handle<Mesh>,
    pub wall_material: Handle<StandardMaterial>,
    pub wall_trim_mesh: Handle<Mesh>,
    pub wall_trim_material: Handle<StandardMaterial>,
    pub ceiling_mesh: Handle<Mesh>,
    pub ceiling_material: Handle<StandardMaterial>,
    pub portal_pillar_mesh: Handle<Mesh>,
    pub portal_material: Handle<StandardMaterial>,
    pub torch_mesh: Handle<Mesh>,
    pub torch_material: Handle<StandardMaterial>,
    pub kit: Option<DungeonKitScenes>,
}

impl DungeonAssets {
    pub fn new(
        coord: (i32, i32),
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        kit: Option<DungeonKitScenes>,
    ) -> Self {
        Self {
            coord,
            floor_mesh: meshes.add(Cuboid::new(TILE - 0.02, 0.1, TILE - 0.02)),
            floor_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.24, 0.25, 0.28),
                perceptual_roughness: 0.92,
                metallic: 0.05,
                ..default()
            }),
            wall_mesh: meshes.add(Cuboid::new(TILE, WALL_HEIGHT, TILE)),
            wall_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.32, 0.30, 0.28),
                perceptual_roughness: 0.95,
                metallic: 0.02,
                ..default()
            }),
            wall_trim_mesh: meshes.add(Cuboid::new(TILE + 0.04, 0.16, TILE + 0.04)),
            wall_trim_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.20, 0.19, 0.18),
                perceptual_roughness: 0.9,
                ..default()
            }),
            ceiling_mesh: meshes.add(Cuboid::new(TILE, 0.12, TILE)),
            ceiling_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.14, 0.14, 0.16),
                perceptual_roughness: 0.98,
                ..default()
            }),
            portal_pillar_mesh: meshes.add(Cuboid::new(0.22, WALL_HEIGHT * 0.92, 0.22)),
            portal_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.25, 0.72, 1.0),
                emissive: LinearRgba::new(0.4, 1.4, 2.4, 1.0),
                perceptual_roughness: 0.3,
                ..default()
            }),
            torch_mesh: meshes.add(Sphere::new(0.11)),
            torch_material: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.75, 0.25),
                emissive: LinearRgba::new(4.5, 2.2, 0.5, 1.0),
                unlit: true,
                ..default()
            }),
            kit,
        }
    }
}

pub fn tile_position(point: Point, height: f32) -> Vec3 {
    let half = SECTION_TILES as f32 * TILE / 2.0;
    Vec3::new(
        point.x as f32 * TILE - half + TILE / 2.0,
        height,
        half - point.y as f32 * TILE - TILE / 2.0,
    )
}

pub fn world_position(position: SimVec2, height: f32) -> Vec3 {
    let half = SECTION_TILES as f32 * TILE / 2.0;
    Vec3::new(
        position.x as f32 / TILE_SIZE_CM as f32 * TILE - half,
        height,
        half - position.y as f32 / TILE_SIZE_CM as f32 * TILE,
    )
}

/// Returns true for solid tiles that border at least one walkable tile (8-connected).
pub fn is_border_wall(section: &Section, point: Point) -> bool {
    if section.is_walkable(point) {
        return false;
    }
    let min_x = point.x.saturating_sub(1);
    let max_x = (point.x + 1).min(SECTION_TILES - 1);
    let min_y = point.y.saturating_sub(1);
    let max_y = (point.y + 1).min(SECTION_TILES - 1);
    for ny in min_y..=max_y {
        for nx in min_x..=max_x {
            if section.is_walkable(Point { x: nx, y: ny }) {
                return true;
            }
        }
    }
    false
}

/// Check whether a world-space horizontal point lies inside a walkable tile.
fn is_world_walkable(section: &Section, world: Vec3) -> bool {
    let half = SECTION_TILES as f32 * TILE / 2.0;
    let fx = (world.x + half) / TILE;
    let fy = (half - world.z) / TILE;
    if fx < 0.0 || fy < 0.0 {
        return false;
    }
    let x = fx as usize;
    let y = fy as usize;
    if x >= SECTION_TILES || y >= SECTION_TILES {
        return false;
    }
    section.is_walkable(Point { x, y })
}

/// Compute the 3rd-person or overhead camera transform, pulling the 3rd-person boom
/// inward when solid dungeon walls intersect the ray behind the hero.
pub fn camera_transform(player: SimVec2, rig: CameraRig, section: Option<&Section>) -> Transform {
    match rig.mode {
        CameraMode::Overhead => {
            let target = world_position(player, 0.0);
            Transform::from_translation(target + Vec3::new(0.0, 18.0, 14.0))
                .looking_at(target, Vec3::Y)
        }
        CameraMode::ThirdPerson => {
            let pivot = world_position(player, PLAYER_EYE_HEIGHT);
            // Forward direction for yaw=0 is North (-Z); camera sits behind (+Z for yaw=0).
            let cos_p = rig.pitch.cos();
            let sin_p = rig.pitch.sin();
            let offset_dir = Vec3::new(rig.yaw.sin() * cos_p, sin_p, rig.yaw.cos() * cos_p);

            let mut dist = rig.distance;
            if let Some(sec) = section {
                let steps = 20;
                for step in 1..=steps {
                    let frac = step as f32 / steps as f32;
                    let probe = pivot + offset_dir * (rig.distance * frac);
                    if !is_world_walkable(sec, probe) {
                        // Keep a small margin in front of the wall face.
                        dist = (rig.distance * frac - 0.22).max(0.55);
                        break;
                    }
                }
            }

            let mut cam_pos = pivot + offset_dir * dist;
            // Keep the camera safely below the ceiling height.
            cam_pos.y = cam_pos.y.min(WALL_HEIGHT - 0.18);
            let look_target = pivot + Vec3::new(-rig.yaw.sin() * 0.6, 0.05, -rig.yaw.cos() * 0.6);
            Transform::from_translation(cam_pos).looking_at(look_target, Vec3::Y)
        }
    }
}

/// Rotate local WASD input (`x` = right, `y` = forward) into simulation XY space
/// based on the camera yaw. At `yaw == 0`, `(x, y)` is unchanged.
pub fn camera_relative_movement(local: SimVec2, yaw: f32) -> SimVec2 {
    if local.x == 0.0 && local.y == 0.0 {
        return local;
    }
    let cos = f64::from(yaw.cos());
    let sin = f64::from(yaw.sin());
    // Forward at yaw=0 is (0, +1); rotating counter-clockwise by yaw yields (-sin, cos).
    // Right at yaw=0 is (+1, 0); rotating counter-clockwise by yaw yields (cos, sin).
    SimVec2::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos)
}

/// Convert a simulation facing vector (`+x` East, `+y` North) into a Bevy +Y yaw angle
/// where `0` faces `-Z` (North).
pub fn facing_yaw(facing: SimVec2) -> f32 {
    (-facing.x as f32).atan2(facing.y as f32)
}

pub fn spawn_section_geometry(
    commands: &mut Commands,
    section: &Section,
    assets: &DungeonAssets,
    show_ceiling: bool,
) {
    let ceiling_vis = if show_ceiling {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };

    for y in 0..SECTION_TILES {
        for x in 0..SECTION_TILES {
            let point = Point { x, y };
            if section.is_walkable(point) {
                if let Some(kit) = &assets.kit {
                    let floor_scene = if (x.wrapping_mul(31) ^ y.wrapping_mul(17)) % 5 == 0 {
                        kit.floor_detail.clone()
                    } else {
                        kit.floor.clone()
                    };
                    commands.spawn((
                        SceneBundle {
                            scene: floor_scene,
                            transform: Transform::from_translation(tile_position(point, 0.05)),
                            ..default()
                        },
                        SectionFloor,
                    ));
                } else {
                    commands.spawn((
                        PbrBundle {
                            mesh: assets.floor_mesh.clone(),
                            material: assets.floor_material.clone(),
                            transform: Transform::from_translation(tile_position(point, 0.0)),
                            ..default()
                        },
                        SectionFloor,
                    ));
                }
                commands.spawn((
                    PbrBundle {
                        mesh: assets.ceiling_mesh.clone(),
                        material: assets.ceiling_material.clone(),
                        transform: Transform::from_translation(tile_position(
                            point,
                            WALL_HEIGHT + 0.06,
                        )),
                        visibility: ceiling_vis,
                        ..default()
                    },
                    SectionCeiling,
                ));
            } else if is_border_wall(section, point) {
                if let Some(kit) = &assets.kit {
                    commands.spawn((
                        SceneBundle {
                            scene: kit.wall.clone(),
                            transform: Transform::from_translation(tile_position(point, 0.0))
                                .with_scale(Vec3::new(1.0, WALL_HEIGHT / 1.1, 1.0)),
                            ..default()
                        },
                        SectionWall,
                    ));
                } else {
                    commands.spawn((
                        PbrBundle {
                            mesh: assets.wall_mesh.clone(),
                            material: assets.wall_material.clone(),
                            transform: Transform::from_translation(tile_position(
                                point,
                                WALL_HEIGHT / 2.0,
                            )),
                            ..default()
                        },
                        SectionWall,
                    ));
                    commands.spawn((
                        PbrBundle {
                            mesh: assets.wall_trim_mesh.clone(),
                            material: assets.wall_trim_material.clone(),
                            transform: Transform::from_translation(tile_position(point, 0.08)),
                            ..default()
                        },
                        SectionWall,
                    ));
                }
            }
        }
    }

    // Spawn portal archways/gates at each edge portal so exits stand out in 3D.
    for &portal in &section.portals {
        let ew = portal.x == 0 || portal.x == SECTION_TILES - 1;
        if let Some(kit) = &assets.kit {
            let rot = if ew {
                Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
            } else {
                Quat::IDENTITY
            };
            commands.spawn((
                SceneBundle {
                    scene: kit.gate.clone(),
                    transform: Transform::from_translation(tile_position(portal, 0.05))
                        .with_rotation(rot)
                        .with_scale(Vec3::new(1.25, 1.6, 1.25)),
                    ..default()
                },
                SectionProp,
            ));
        } else {
            let center = tile_position(portal, WALL_HEIGHT * 0.46);
            let offsets = if ew {
                [Vec3::new(0.0, 0.0, -0.4), Vec3::new(0.0, 0.0, 0.4)]
            } else {
                [Vec3::new(-0.4, 0.0, 0.0), Vec3::new(0.4, 0.0, 0.0)]
            };
            for offset in offsets {
                commands.spawn((
                    PbrBundle {
                        mesh: assets.portal_pillar_mesh.clone(),
                        material: assets.portal_material.clone(),
                        transform: Transform::from_translation(center + offset),
                        ..default()
                    },
                    SectionProp,
                ));
            }
        }
    }

    // Spawn warm torch/brazier lights and decorative columns/barrels in rooms.
    for (idx, room) in section.rooms.iter().enumerate() {
        if let Some(kit) = &assets.kit {
            // Place a corner column or barrel near room corners when the room is large enough.
            let corner = Point {
                x: room.min.x,
                y: room.min.y,
            };
            if corner != room.lane && section.is_walkable(corner) && idx % 3 == 0 {
                let prop_scene = if idx % 2 == 0 {
                    kit.barrel.clone()
                } else {
                    kit.column.clone()
                };
                let scale = if idx % 2 == 0 {
                    Vec3::splat(0.75)
                } else {
                    Vec3::new(1.0, WALL_HEIGHT / 1.1, 1.0)
                };
                commands.spawn((
                    SceneBundle {
                        scene: prop_scene,
                        transform: Transform::from_translation(tile_position(corner, 0.05))
                            .with_scale(scale),
                        ..default()
                    },
                    SectionProp,
                ));
            }
        }
        if idx != 24 && idx % 5 != 0 {
            continue;
        }
        let pos = tile_position(room.lane, WALL_HEIGHT - 0.45);
        commands.spawn((
            PbrBundle {
                mesh: assets.torch_mesh.clone(),
                material: assets.torch_material.clone(),
                transform: Transform::from_translation(pos),
                ..default()
            },
            SectionProp,
        ));
        commands.spawn((
            PointLightBundle {
                point_light: PointLight {
                    color: Color::srgb(1.0, 0.72, 0.38),
                    intensity: 48_000.0,
                    range: 9.5,
                    shadows_enabled: false,
                    ..default()
                },
                transform: Transform::from_translation(pos - Vec3::Y * 0.1),
                ..default()
            },
            SectionProp,
        ));
    }
}
