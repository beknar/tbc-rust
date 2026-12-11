use bevy::app::AppExit;
use bevy::asset::{LoadState, RecursiveDependencyLoadState};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::Gltf;
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::scene::{SceneInstance, SceneSpawner};
use bevy::window::{WindowPlugin, WindowResolution};
use std::time::Duration;
use tbc_data::{parse_consumable_tiers, parse_consumables};
use tbc_generation::{Point, Seeds, SECTION_TILES};
use tbc_simulation::movement::Vec2 as SimVec2;
use tbc_simulation::realtime::{
    prototype_enemy_config, Input, RealtimeGame, RealtimeWorld, STEP, TILE_SIZE_CM,
};
use tbc_simulation::{FixedStepClock, Status};

mod combat_fx;
mod dungeon_3d;
mod minimap;
mod models;
mod route_smoke;

use dungeon_3d::{
    camera_relative_movement, camera_transform, facing_yaw, spawn_section_geometry, world_position,
    CameraMode, CameraRig, DungeonAssets, DungeonKitScenes, PlayerTorch, SectionCeiling,
    SectionFloor, SectionProp, SectionWall, MAX_CAMERA_DISTANCE, MAX_CAMERA_PITCH,
    MIN_CAMERA_DISTANCE, MIN_CAMERA_PITCH, PLAYER_EYE_HEIGHT,
};
use models::{
    attach_hero_weapon, drive_model_animations, resolve_assets_dir, AnimState, AnimatedModel,
    AttachWeapon,
};
use tbc_simulation::enemy::EnemyAction;

type SectionGeometryFilter = Or<(
    With<SectionFloor>,
    With<SectionWall>,
    With<SectionCeiling>,
    With<SectionProp>,
)>;

const SEEDS: Seeds = Seeds {
    start: 20261011,
    session: 13422,
};

#[derive(Resource)]
struct Session {
    game: RealtimeGame,
    world: Option<RealtimeWorld>,
    initial_world: Option<RealtimeWorld>,
    clock: FixedStepClock,
    attack_pending: bool,
    last_player_pos: SimVec2,
    player_moving: bool,
    error: Option<String>,
}

impl Session {
    fn new() -> Self {
        let game = RealtimeGame::new(SEEDS).expect("prototype encounter configuration is valid");
        let last_player_pos = game.player();
        Self {
            game,
            world: None,
            initial_world: None,
            clock: FixedStepClock::new(STEP).expect("prototype step is nonzero"),
            attack_pending: false,
            last_player_pos,
            player_moving: false,
            error: None,
        }
    }

    fn new_world() -> Self {
        Self::from_world(RealtimeWorld::new(SEEDS).expect("prototype world configuration is valid"))
    }

    fn from_world(world: RealtimeWorld) -> Self {
        let last_player_pos = world.current().player();
        Self {
            initial_world: Some(world.clone()),
            world: Some(world),
            last_player_pos,
            ..Self::new()
        }
    }

    fn consumable_paths(args: &[String]) -> Result<Option<(&str, &str)>, String> {
        let positions: Vec<_> = args
            .iter()
            .enumerate()
            .filter(|(_, arg)| *arg == "--consumables")
            .collect();
        if positions.is_empty() {
            return Ok(None);
        }
        if positions.len() != 1 || !args.iter().any(|arg| arg == "--world") {
            return Err("--consumables requires --world and may be specified once".into());
        }
        let index = positions[0].0;
        let paths = args
            .get(index + 1..index + 3)
            .ok_or("--consumables requires item and tier JSON paths")?;
        if paths.iter().any(|path| path.starts_with("--")) {
            return Err("--consumables requires item and tier JSON paths".into());
        }
        Ok(Some((&paths[0], &paths[1])))
    }

    fn consumable_session(items_path: &str, tiers_path: &str) -> Result<Session, String> {
        let items = std::fs::read_to_string(items_path)
            .map_err(|error| format!("{items_path}: {error}"))?;
        let tiers = std::fs::read_to_string(tiers_path)
            .map_err(|error| format!("{tiers_path}: {error}"))?;
        let items = parse_consumables(&items).map_err(|error| format!("{items_path}: {error}"))?;
        let tiers =
            parse_consumable_tiers(&tiers).map_err(|error| format!("{tiers_path}: {error}"))?;
        let world = RealtimeWorld::with_consumable_drops(
            SEEDS,
            prototype_enemy_config(),
            items,
            tiers,
            1,
            SEEDS.session,
        )
        .map_err(|error| error.to_string())?;
        Ok(Session::from_world(world))
    }

    fn current(&self) -> &RealtimeGame {
        self.world
            .as_ref()
            .map_or(&self.game, RealtimeWorld::current)
    }

    fn coord(&self) -> (i32, i32) {
        self.world.as_ref().map_or((0, 0), RealtimeWorld::coord)
    }
}

#[derive(Resource)]
struct ClientOptions {
    warrior: bool,
    auto_models: bool,
    assets_dir: std::path::PathBuf,
}

#[derive(Resource)]
struct WarriorLoad {
    root: Handle<Gltf>,
    scene: Handle<Scene>,
    ready: bool,
    failed: bool,
}

#[derive(Component)]
enum ActorVisual {
    Player,
    PlayerModel,
    Monster,
    MonsterModel,
    Loot,
}
#[derive(Component)]
struct PlayerWeapon;
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct FollowCamera;

fn main() -> AppExit {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let smoke = args.iter().any(|arg| arg == "--smoke");
    let route_smoke = args.iter().any(|arg| arg == "--route-smoke");
    if route_smoke
        && (!args.iter().any(|arg| arg == "--world")
            || smoke
            || args
                .iter()
                .any(|arg| arg == "--consumables" || arg == "--warrior"))
    {
        eprintln!("--route-smoke requires --world and cannot be combined with --smoke, --warrior or --consumables");
        return AppExit::error();
    }
    let session = match Session::consumable_paths(&args).and_then(|paths| match paths {
        Some((items, tiers)) => Session::consumable_session(items, tiers),
        None if route_smoke => {
            let mut enemy = prototype_enemy_config();
            enemy.aggro_distance = 0.0;
            enemy.max_health = 10.0;
            RealtimeWorld::with_enemy_config(SEEDS, enemy)
                .map(Session::from_world)
                .map_err(|error| error.to_string())
        }
        None if args.iter().any(|arg| arg == "--world") => Ok(Session::new_world()),
        None => Ok(Session::new()),
    }) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("client configuration: {error}");
            return AppExit::error();
        }
    };
    let assets_dir = resolve_assets_dir();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: assets_dir.to_string_lossy().into_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "TBC Rust - 3D Dungeon".into(),
                    resolution: if route_smoke {
                        WindowResolution::new(480.0, 360.0)
                    } else {
                        WindowResolution::new(1000.0, 900.0)
                    },
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(ClearColor(Color::srgb(0.03, 0.03, 0.05)))
    .insert_resource(session)
    .insert_resource(CameraRig::default())
    .insert_resource(ClientOptions {
        warrior: args.iter().any(|arg| arg == "--warrior"),
        auto_models: !smoke && !route_smoke,
        assets_dir,
    })
    .add_systems(
        Startup,
        (setup, minimap::setup_minimap, combat_fx::setup_combat_fx),
    )
    .add_systems(
        Update,
        (
            check_warrior,
            update_camera_rig,
            handle_input,
            render_floor,
            combat_fx::update_combat_fx,
            render_state,
            minimap::update_minimap,
            drive_model_animations,
            attach_hero_weapon,
        )
            .chain(),
    );
    if route_smoke {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(60),
        ))
        .insert_resource(route_smoke::RouteSmoke::default())
        .add_systems(Update, route_smoke::drive_route.before(handle_input));
    }
    if smoke {
        let seconds = if args.iter().any(|arg| arg == "--warrior") {
            180.0
        } else {
            8.0
        };
        app.insert_resource(SmokeTimer {
            timeout: Timer::from_seconds(seconds, TimerMode::Once),
            ready: Timer::from_seconds(10.0, TimerMode::Once),
        })
        .add_systems(Update, smoke_exit);
    }
    app.run()
}

fn setup(
    mut commands: Commands,
    session: Res<Session>,
    options: Res<ClientOptions>,
    rig: Res<CameraRig>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3dBundle {
            tonemapping: Tonemapping::Reinhard,
            projection: Projection::Perspective(PerspectiveProjection {
                fov: 60_f32.to_radians(),
                near: 0.08,
                far: 80.0,
                ..default()
            }),
            transform: camera_transform(
                session.current().player(),
                *rig,
                Some(session.current().section()),
            ),
            ..default()
        },
        FogSettings {
            color: Color::srgb(0.03, 0.03, 0.05),
            falloff: FogFalloff::Linear {
                start: 6.0,
                end: 22.0,
            },
            ..default()
        },
        FollowCamera,
    ));
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.55, 0.62, 0.78),
        brightness: 260.0,
    });
    commands.spawn(DirectionalLightBundle {
        directional_light: DirectionalLight {
            color: Color::srgb(0.75, 0.80, 0.95),
            illuminance: 650.0,
            shadows_enabled: false,
            ..default()
        },
        transform: Transform::from_xyz(6.0, 12.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    });
    // Warm torchlight carried by the hero so nearby 3D walls, floors and enemies are well lit.
    commands.spawn((
        PointLightBundle {
            point_light: PointLight {
                color: Color::srgb(1.0, 0.78, 0.48),
                intensity: 85_000.0,
                range: 12.0,
                shadows_enabled: false,
                ..default()
            },
            transform: Transform::from_translation(world_position(
                session.current().player(),
                PLAYER_EYE_HEIGHT + 0.5,
            )),
            ..default()
        },
        PlayerTorch,
    ));

    let kit_dir = options.assets_dir.join("tbc/dungeon");
    let kit = if options.auto_models
        && kit_dir.join("floor.glb").is_file()
        && kit_dir.join("wall.glb").is_file()
    {
        Some(DungeonKitScenes {
            floor: asset_server.load("tbc/dungeon/floor.glb#Scene0"),
            floor_detail: asset_server.load("tbc/dungeon/floor-detail.glb#Scene0"),
            wall: asset_server.load("tbc/dungeon/wall.glb#Scene0"),
            column: asset_server.load("tbc/dungeon/column.glb#Scene0"),
            gate: asset_server.load("tbc/dungeon/gate.glb#Scene0"),
            barrel: asset_server.load("tbc/dungeon/barrel.glb#Scene0"),
        })
    } else {
        None
    };
    let dungeon_assets = DungeonAssets::new(session.coord(), &mut meshes, &mut materials, kit);
    spawn_section_geometry(
        &mut commands,
        session.current().section(),
        &dungeon_assets,
        rig.mode == CameraMode::ThirdPerson,
    );
    commands.insert_resource(dungeon_assets);

    let player_body_mesh = meshes.add(Cuboid::new(0.28, 0.44, 0.18));
    let player_head_mesh = meshes.add(Sphere::new(0.12));
    let sword_mesh = meshes.add(Cuboid::new(0.05, 0.05, 0.46));
    let enemy_body_mesh = meshes.add(Cuboid::new(0.32, 0.46, 0.24));
    let enemy_head_mesh = meshes.add(Sphere::new(0.13));
    let loot_mesh = meshes.add(Cuboid::new(0.28, 0.20, 0.22));
    let player_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.56, 0.82),
        perceptual_roughness: 0.45,
        metallic: 0.35,
        ..default()
    });
    let skin_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.74, 0.64),
        perceptual_roughness: 0.75,
        ..default()
    });
    let blade_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.88, 0.94),
        metallic: 0.85,
        perceptual_roughness: 0.2,
        ..default()
    });
    let enemy_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.18, 0.16),
        perceptual_roughness: 0.6,
        ..default()
    });
    let enemy_eye_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.35, 0.1),
        emissive: LinearRgba::new(3.0, 0.8, 0.1, 1.0),
        unlit: true,
        ..default()
    });
    let loot_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.82, 0.12),
        emissive: LinearRgba::new(1.2, 0.9, 0.1, 1.0),
        metallic: 0.6,
        perceptual_roughness: 0.25,
        ..default()
    });

    let use_warrior_model = options.warrior
        || (options.auto_models && options.assets_dir.join("tbc/warrior3.glb").is_file());
    if use_warrior_model {
        let root: Handle<Gltf> = asset_server.load("tbc/warrior3.glb");
        let scene: Handle<Scene> = asset_server.load("tbc/warrior3.glb#Scene0");
        let mut entity_cmds = commands.spawn((
            SceneBundle {
                scene: scene.clone(),
                transform: Transform::from_translation(world_position(
                    session.current().player(),
                    0.05,
                ))
                .with_scale(Vec3::splat(0.62)),
                ..default()
            },
            ActorVisual::PlayerModel,
            AnimatedModel::new(root.clone()),
        ));
        if options.assets_dir.join("tbc/warrior-sword.glb").is_file() {
            // SM_Sword_1 from claude-ue5: origin is the blade tip, hilt is at y = 0.69 m
            // (so hilt->tip is -Y). In Warrior3's hand_r frame, -X points forward (+Z in model
            // space). Rotating -90 deg around Z maps -Y -> -X (blade forward) and places the
            // hilt at (+0.69 * scale, 0, 0), so translating by (-0.69 * scale, 0.04, 0) seats
            // the hilt right in her palm with the blade pointing forward.
            let scale = 0.606;
            entity_cmds.insert(AttachWeapon {
                bone_name: "hand_r",
                scene: asset_server.load("tbc/warrior-sword.glb#Scene0"),
                transform: Transform::from_xyz(-0.69 * scale, 0.04, 0.0)
                    .with_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::splat(scale)),
                attached: false,
            });
        } else if kit_dir.join("weapon-sword.glb").is_file() {
            entity_cmds.insert(AttachWeapon {
                bone_name: "hand_r",
                scene: asset_server.load("tbc/dungeon/weapon-sword.glb#Scene0"),
                transform: Transform::from_xyz(0.0, 0.04, 0.02)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::splat(1.25)),
                attached: false,
            });
        }
        if options.warrior {
            commands.insert_resource(WarriorLoad {
                root,
                scene,
                ready: false,
                failed: false,
            });
        }
    } else {
        commands
            .spawn((
                PbrBundle {
                    mesh: player_body_mesh,
                    material: player_material,
                    transform: Transform::from_translation(world_position(
                        session.current().player(),
                        0.28,
                    )),
                    ..default()
                },
                ActorVisual::Player,
            ))
            .with_children(|parent| {
                parent.spawn(PbrBundle {
                    mesh: player_head_mesh,
                    material: skin_material,
                    transform: Transform::from_xyz(0.0, 0.32, 0.0),
                    ..default()
                });
                parent.spawn((
                    PbrBundle {
                        mesh: sword_mesh,
                        material: blade_material,
                        transform: Transform::from_xyz(0.18, 0.04, -0.22),
                        ..default()
                    },
                    PlayerWeapon,
                ));
            });
    }
    let enemy_pos = session
        .current()
        .enemy()
        .expect("new encounter has an enemy");
    let enemy_glb = if options.auto_models {
        if options.assets_dir.join("tbc/dungeon-monster.glb").is_file() {
            // Bipedal humanoid Monster_01 is ~1.95 m tall upright (y=0..1.95);
            // 0.34 maps it to ~0.66 world units alongside Warrior3 (0.62).
            Some(("tbc/dungeon-monster.glb", 0.34))
        } else if options.assets_dir.join("tbc/aurorim low.glb").is_file() {
            Some(("tbc/aurorim low.glb", 0.72))
        } else {
            None
        }
    } else {
        None
    };
    if let Some((glb_path, scale)) = enemy_glb {
        let root: Handle<Gltf> = asset_server.load(glb_path);
        let scene: Handle<Scene> = asset_server.load(format!("{glb_path}#Scene0"));
        commands.spawn((
            SceneBundle {
                scene,
                transform: Transform::from_translation(world_position(enemy_pos, 0.05))
                    .with_scale(Vec3::splat(scale)),
                ..default()
            },
            ActorVisual::MonsterModel,
            AnimatedModel::new(root),
        ));
    } else {
        commands
            .spawn((
                PbrBundle {
                    mesh: enemy_body_mesh,
                    material: enemy_material,
                    transform: Transform::from_translation(world_position(enemy_pos, 0.28)),
                    ..default()
                },
                ActorVisual::Monster,
            ))
            .with_children(|parent| {
                parent.spawn(PbrBundle {
                    mesh: enemy_head_mesh,
                    material: enemy_eye_material,
                    transform: Transform::from_xyz(0.0, 0.32, 0.0),
                    ..default()
                });
            });
    }
    if options.auto_models && kit_dir.join("chest.glb").is_file() {
        commands.spawn((
            SceneBundle {
                scene: asset_server.load("tbc/dungeon/chest.glb#Scene0"),
                transform: Transform::from_translation(world_position(
                    session.current().player(),
                    0.08,
                ))
                .with_scale(Vec3::splat(0.75)),
                visibility: Visibility::Hidden,
                ..default()
            },
            ActorVisual::Loot,
        ));
    } else {
        commands.spawn((
            PbrBundle {
                mesh: loot_mesh,
                material: loot_material,
                transform: Transform::from_translation(world_position(
                    session.current().player(),
                    0.16,
                )),
                visibility: Visibility::Hidden,
                ..default()
            },
            ActorVisual::Loot,
        ));
    }
    let hud_font = if options.auto_models
        && options
            .assets_dir
            .join("tbc/fonts/cinzel-600.ttf")
            .is_file()
    {
        asset_server.load("tbc/fonts/cinzel-600.ttf")
    } else {
        Handle::default()
    };
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font: hud_font,
                font_size: 16.0,
                color: Color::WHITE,
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(8.0),
            ..default()
        })
        .with_background_color(Color::srgba(0.0, 0.0, 0.0, 0.72)),
        Hud,
    ));
}

fn check_warrior(
    asset_server: Res<AssetServer>,
    mut load: Option<ResMut<WarriorLoad>>,
    mut session: ResMut<Session>,
    spawner: Res<SceneSpawner>,
    instances: Query<&SceneInstance, With<ActorVisual>>,
    meshes: Query<&Handle<Mesh>>,
) {
    let Some(load) = load.as_deref_mut() else {
        return;
    };
    if load.ready || load.failed {
        return;
    }
    let error = match asset_server.load_state(load.root.id()) {
        LoadState::Failed(error) => Some(error.to_string()),
        _ if matches!(
            asset_server.load_state(load.scene.id()),
            LoadState::Failed(_)
        ) =>
        {
            Some("Warrior3 scene failed to load; check the asset logs".into())
        }
        _ if asset_server.recursive_dependency_load_state(load.root.id())
            == RecursiveDependencyLoadState::Failed =>
        {
            Some("a scene dependency failed to load; check the asset logs".into())
        }
        _ => None,
    };
    if let Some(error) = error {
        let message = format!("Warrior3 failed to load: {error}");
        error!("{message}");
        session.error = Some(message);
        load.failed = true;
        return;
    }
    if asset_server.is_loaded_with_dependencies(load.scene.id()) {
        if let Ok(instance) = instances.get_single() {
            if spawner.instance_is_ready(**instance)
                && spawner
                    .iter_instance_entities(**instance)
                    .any(|entity| meshes.get(entity).is_ok())
            {
                info!("Warrior3 scene loaded with a mesh");
                load.ready = true;
            }
        }
    }
}

const STICK_DEADZONE: f32 = 0.18;

fn deadzone(value: f32) -> f32 {
    if value.abs() < STICK_DEADZONE {
        0.0
    } else {
        value
    }
}

fn gamepad_movement(
    pads: impl IntoIterator<Item = Gamepad>,
    axes: Option<&Axis<GamepadAxis>>,
    buttons: Option<&ButtonInput<GamepadButton>>,
) -> SimVec2 {
    let mut x = 0.0_f64;
    let mut y = 0.0_f64;
    for pad in pads {
        if let Some(axes) = axes {
            let sx = deadzone(
                axes.get(GamepadAxis::new(pad, GamepadAxisType::LeftStickX))
                    .unwrap_or(0.0),
            );
            let sy = deadzone(
                axes.get(GamepadAxis::new(pad, GamepadAxisType::LeftStickY))
                    .unwrap_or(0.0),
            );
            if sx != 0.0 || sy != 0.0 {
                x += f64::from(sx);
                y += f64::from(sy);
            }
        }
        if let Some(buttons) = buttons {
            if buttons.pressed(GamepadButton::new(pad, GamepadButtonType::DPadRight)) {
                x += 1.0;
            }
            if buttons.pressed(GamepadButton::new(pad, GamepadButtonType::DPadLeft)) {
                x -= 1.0;
            }
            if buttons.pressed(GamepadButton::new(pad, GamepadButtonType::DPadUp)) {
                y += 1.0;
            }
            if buttons.pressed(GamepadButton::new(pad, GamepadButtonType::DPadDown)) {
                y -= 1.0;
            }
        }
    }
    SimVec2::new(x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))
}

fn gamepad_attack(
    pads: impl IntoIterator<Item = Gamepad>,
    buttons: Option<&ButtonInput<GamepadButton>>,
) -> (bool, bool) {
    let Some(buttons) = buttons else {
        return (false, false);
    };
    let attack_buttons = [
        GamepadButtonType::West,          // Xbox X
        GamepadButtonType::RightTrigger,  // Xbox RB
        GamepadButtonType::RightTrigger2, // Xbox RT
    ];
    let mut pressed = false;
    let mut just_pressed = false;
    for pad in pads {
        for kind in attack_buttons {
            let btn = GamepadButton::new(pad, kind);
            pressed |= buttons.pressed(btn);
            just_pressed |= buttons.just_pressed(btn);
        }
    }
    (pressed, just_pressed)
}

#[allow(clippy::too_many_arguments)]
fn update_camera_rig(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut mouse_wheel: EventReader<MouseWheel>,
    gamepads: Option<Res<Gamepads>>,
    gamepad_axes: Option<Res<Axis<GamepadAxis>>>,
    gamepad_buttons: Option<Res<ButtonInput<GamepadButton>>>,
    time: Res<Time>,
    mut rig: ResMut<CameraRig>,
    mut camera: Query<&mut Projection, With<FollowCamera>>,
    mut ceilings: Query<&mut Visibility, With<SectionCeiling>>,
) {
    let pad_toggle_cam = gamepads
        .as_deref()
        .zip(gamepad_buttons.as_deref())
        .is_some_and(|(pads, buttons)| {
            pads.iter().any(|pad| {
                buttons.just_pressed(GamepadButton::new(pad, GamepadButtonType::RightThumb))
            })
        });
    if keys.just_pressed(KeyCode::KeyC) || pad_toggle_cam {
        rig.mode = match rig.mode {
            CameraMode::ThirdPerson => CameraMode::Overhead,
            CameraMode::Overhead => CameraMode::ThirdPerson,
        };
        if let Ok(mut projection) = camera.get_single_mut() {
            *projection = match rig.mode {
                CameraMode::ThirdPerson => Projection::Perspective(PerspectiveProjection {
                    fov: 60_f32.to_radians(),
                    near: 0.08,
                    far: 80.0,
                    ..default()
                }),
                CameraMode::Overhead => Projection::Orthographic(OrthographicProjection {
                    scaling_mode: bevy::render::camera::ScalingMode::FixedVertical(22.0),
                    ..default()
                }),
            };
        }
        let ceiling_vis = if rig.mode == CameraMode::ThirdPerson {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        for mut vis in &mut ceilings {
            *vis = ceiling_vis;
        }
    }

    if rig.mode == CameraMode::ThirdPerson {
        let dt = time.delta_seconds();
        let orbit_speed = 2.0;
        if keys.pressed(KeyCode::KeyQ) {
            rig.yaw += orbit_speed * dt;
        }
        if keys.pressed(KeyCode::KeyE) {
            rig.yaw -= orbit_speed * dt;
        }
        if let Some(pads) = gamepads.as_deref() {
            for pad in pads.iter() {
                if let Some(axes) = gamepad_axes.as_deref() {
                    let rx = deadzone(
                        axes.get(GamepadAxis::new(pad, GamepadAxisType::RightStickX))
                            .unwrap_or(0.0),
                    );
                    let ry = deadzone(
                        axes.get(GamepadAxis::new(pad, GamepadAxisType::RightStickY))
                            .unwrap_or(0.0),
                    );
                    rig.yaw -= rx * 2.4 * dt;
                    rig.pitch =
                        (rig.pitch - ry * 1.6 * dt).clamp(MIN_CAMERA_PITCH, MAX_CAMERA_PITCH);
                }
                if let Some(buttons) = gamepad_buttons.as_deref() {
                    if buttons.pressed(GamepadButton::new(pad, GamepadButtonType::LeftTrigger)) {
                        rig.distance = (rig.distance + 2.5 * dt)
                            .clamp(MIN_CAMERA_DISTANCE, MAX_CAMERA_DISTANCE);
                    }
                    if buttons.pressed(GamepadButton::new(pad, GamepadButtonType::LeftTrigger2)) {
                        rig.distance = (rig.distance - 2.5 * dt)
                            .clamp(MIN_CAMERA_DISTANCE, MAX_CAMERA_DISTANCE);
                    }
                }
            }
        }
        if mouse_buttons.pressed(MouseButton::Right) {
            for ev in mouse_motion.read() {
                rig.yaw -= ev.delta.x * 0.005;
                rig.pitch =
                    (rig.pitch + ev.delta.y * 0.004).clamp(MIN_CAMERA_PITCH, MAX_CAMERA_PITCH);
            }
        } else {
            mouse_motion.clear();
        }
        for ev in mouse_wheel.read() {
            rig.distance =
                (rig.distance - ev.y * 0.35).clamp(MIN_CAMERA_DISTANCE, MAX_CAMERA_DISTANCE);
        }
    } else {
        mouse_motion.clear();
        mouse_wheel.clear();
    }
}

fn movement_input(keys: &ButtonInput<KeyCode>) -> SimVec2 {
    let axis = |positive: bool, negative: bool| {
        f64::from(u8::from(positive)) - f64::from(u8::from(negative))
    };
    SimVec2::new(
        axis(
            keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight),
            keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft),
        ),
        axis(
            keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp),
            keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown),
        ),
    )
}

#[allow(clippy::too_many_arguments)]
fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Option<Res<Gamepads>>,
    gamepad_axes: Option<Res<Axis<GamepadAxis>>>,
    gamepad_buttons: Option<Res<ButtonInput<GamepadButton>>>,
    time: Res<Time>,
    mut session: ResMut<Session>,
    rig: Option<Res<CameraRig>>,
    warrior: Option<Res<WarriorLoad>>,
) {
    let pad_restart = gamepads
        .as_deref()
        .zip(gamepad_buttons.as_deref())
        .is_some_and(|(pads, buttons)| {
            pads.iter()
                .any(|pad| buttons.just_pressed(GamepadButton::new(pad, GamepadButtonType::Start)))
        });
    if keys.just_pressed(KeyCode::KeyR) || pad_restart {
        let error = if warrior.as_ref().is_some_and(|load| load.failed) {
            session.error.take()
        } else {
            None
        };
        *session = if let Some(world) = session.initial_world.clone() {
            Session::from_world(world)
        } else {
            Session::new()
        };
        session.error = error;
        return;
    }
    if session.current().status() != Status::Playing
        || session.error.is_some()
        || warrior.is_some_and(|load| !load.ready)
    {
        return;
    }
    let (pad_attack_held, pad_attack_just) = gamepad_attack(
        gamepads.as_deref().into_iter().flat_map(Gamepads::iter),
        gamepad_buttons.as_deref(),
    );
    session.attack_pending |= keys.just_pressed(KeyCode::Space) || pad_attack_just;
    // Drop excess elapsed time after a stall rather than executing an unbounded
    // catch-up loop on the rendering thread.
    let elapsed = time.delta().min(Duration::from_millis(200));
    if time.delta() > elapsed {
        warn!("simulation elapsed time capped after a long frame");
    }
    let ticks = match session.clock.advance(elapsed) {
        Ok(ticks) => ticks,
        Err(error) => {
            error!("simulation stopped: {error}");
            session.error = Some(error.to_string());
            return;
        }
    };
    let yaw = rig
        .as_deref()
        .filter(|rig| rig.mode == CameraMode::ThirdPerson)
        .map_or(0.0, |rig| rig.yaw);
    let kb_move = movement_input(&keys);
    let pad_move = gamepad_movement(
        gamepads.as_deref().into_iter().flat_map(Gamepads::iter),
        gamepad_axes.as_deref(),
        gamepad_buttons.as_deref(),
    );
    let combined_move = SimVec2::new(
        (kb_move.x + pad_move.x).clamp(-1.0, 1.0),
        (kb_move.y + pad_move.y).clamp(-1.0, 1.0),
    );
    for _ in 0..ticks {
        let input = Input {
            movement: camera_relative_movement(combined_move, yaw),
            attack: keys.pressed(KeyCode::Space) || pad_attack_held || session.attack_pending,
        };
        session.attack_pending = false;
        let result = if let Some(world) = &mut session.world {
            world.step(input).map_err(|error| error.to_string())
        } else {
            session.game.step(input).map_err(|error| error.to_string())
        };
        if let Err(error) = result {
            error!("simulation stopped: {error}");
            session.error = Some(error);
            break;
        }
        if session.current().status() != Status::Playing {
            break;
        }
    }
    let current_pos = session.current().player();
    let moved_dist = (current_pos.x - session.last_player_pos.x)
        .hypot(current_pos.y - session.last_player_pos.y);
    session.player_moving = moved_dist > 0.5;
    session.last_player_pos = current_pos;
}

fn render_floor(
    mut commands: Commands,
    session: Res<Session>,
    rig: Option<Res<CameraRig>>,
    mut assets: ResMut<DungeonAssets>,
    old: Query<Entity, SectionGeometryFilter>,
) {
    if assets.coord == session.coord() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn_recursive();
    }
    let show_ceiling = rig
        .as_deref()
        .is_none_or(|rig| rig.mode == CameraMode::ThirdPerson);
    spawn_section_geometry(
        &mut commands,
        session.current().section(),
        &assets,
        show_ceiling,
    );
    assets.coord = session.coord();
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn render_state(
    session: Res<Session>,
    rig: Option<Res<CameraRig>>,
    fx: Option<Res<combat_fx::CombatFxState>>,
    warrior: Option<Res<WarriorLoad>>,
    mut actors: Query<
        (
            &ActorVisual,
            &mut Transform,
            &mut Visibility,
            Option<&mut AnimatedModel>,
        ),
        (
            Without<FollowCamera>,
            Without<PlayerTorch>,
            Without<PlayerWeapon>,
            Without<combat_fx::BloodDrop>,
        ),
    >,
    mut weapon: Query<
        &mut Transform,
        (
            With<PlayerWeapon>,
            Without<ActorVisual>,
            Without<FollowCamera>,
            Without<PlayerTorch>,
            Without<combat_fx::BloodDrop>,
        ),
    >,
    mut torch: Query<
        &mut Transform,
        (
            With<PlayerTorch>,
            Without<ActorVisual>,
            Without<FollowCamera>,
            Without<PlayerWeapon>,
            Without<combat_fx::BloodDrop>,
        ),
    >,
    mut camera: Query<
        &mut Transform,
        (
            With<FollowCamera>,
            Without<ActorVisual>,
            Without<PlayerTorch>,
            Without<PlayerWeapon>,
            Without<combat_fx::BloodDrop>,
        ),
    >,
    mut hud: Query<&mut Text, With<Hud>>,
) {
    let game = session.current();
    let active_rig = rig.as_deref().copied().unwrap_or_default();
    *camera.single_mut() = camera_transform(game.player(), active_rig, Some(game.section()));
    if let Ok(mut torch_tf) = torch.get_single_mut() {
        torch_tf.translation = world_position(game.player(), PLAYER_EYE_HEIGHT + 0.5);
    }
    let player_hit_t = fx.as_deref().map_or(0.0, |f| f.player_hit_timer);
    let enemy_hit_t = fx.as_deref().map_or(0.0, |f| f.enemy_hit_timer);
    let player_yaw = facing_yaw(game.facing());
    let player_anim = if player_hit_t > 0.0 {
        AnimState::Hit
    } else if game.is_attacking() {
        AnimState::Attack
    } else if session.player_moving {
        AnimState::Move
    } else {
        AnimState::Idle
    };
    let enemy_anim = if enemy_hit_t > 0.0 || game.enemy_action() == EnemyAction::Stunned {
        AnimState::Hit
    } else {
        match game.enemy_action() {
            EnemyAction::Swing => AnimState::Attack,
            EnemyAction::Chase => AnimState::Move,
            _ => AnimState::Idle,
        }
    };
    let player_recoil = (player_hit_t / 0.42).clamp(0.0, 1.0) * 0.28;
    let enemy_recoil = (enemy_hit_t / 0.45).clamp(0.0, 1.0) * 0.34;
    for (actor, mut transform, mut visibility, anim) in &mut actors {
        let (point, height, yaw, recoil, desired_anim) = match actor {
            ActorVisual::Player => (
                Some(game.player()),
                0.28,
                Some(player_yaw),
                player_recoil,
                None,
            ),
            ActorVisual::PlayerModel => (
                Some(game.player()),
                0.05,
                Some(player_yaw + std::f32::consts::PI),
                player_recoil,
                Some(player_anim),
            ),
            ActorVisual::Monster => {
                let enemy_yaw = game.enemy().map(|enemy| {
                    let player = game.player();
                    facing_yaw(SimVec2::new(player.x - enemy.x, player.y - enemy.y))
                });
                (game.enemy(), 0.28, enemy_yaw, enemy_recoil, None)
            }
            ActorVisual::MonsterModel => {
                let enemy_yaw = game.enemy().map(|enemy| {
                    let player = game.player();
                    facing_yaw(SimVec2::new(player.x - enemy.x, player.y - enemy.y))
                        + std::f32::consts::PI
                });
                (
                    game.enemy(),
                    0.05,
                    enemy_yaw,
                    enemy_recoil,
                    Some(enemy_anim),
                )
            }
            ActorVisual::Loot => (game.loot(), 0.16, None, 0.0, None),
        };
        if let (Some(mut model), Some(state)) = (anim, desired_anim) {
            model.desired = state;
        }
        *visibility = if let Some(point) = point {
            transform.translation = world_position(point, height);
            if let Some(yaw) = yaw {
                transform.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-recoil);
            }
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut weapon_tf) = weapon.get_single_mut() {
        weapon_tf.rotation = if game.is_attacking() {
            Quat::from_rotation_x(-0.85) * Quat::from_rotation_y(0.45)
        } else {
            Quat::IDENTITY
        };
    }
    let outcome = match game.status() {
        Status::Playing if session.world.is_some() => {
            "Defeat enemies, collect loot and explore through portals."
        }
        Status::Playing => "Defeat the red enemy and collect gold loot.",
        Status::Dead => "You died. Press R to restart.",
        Status::Won => "Loot collected! Press R to restart.",
    };
    let enemy_hp = game.enemy_health();
    let loading = if warrior.is_some_and(|load| !load.ready && !load.failed) {
        "\nLoading Warrior3..."
    } else {
        ""
    };
    let inventory = session
        .world
        .as_ref()
        .and_then(RealtimeWorld::inventory)
        .map_or_else(String::new, |inventory| {
            let stacks = inventory
                .stacks()
                .iter()
                .map(|stack| format!("{} x{}", stack.name(), stack.count()))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "\nInventory: {}",
                if stacks.is_empty() { "empty" } else { &stacks }
            )
        });
    let drop = session
        .world
        .as_ref()
        .and_then(RealtimeWorld::loot_item)
        .map_or_else(String::new, |name| format!("\nDrop: {name}"));
    let cam_label = match active_rig.mode {
        CameraMode::ThirdPerson => "3rd-Person",
        CameraMode::Overhead => "Overhead",
    };
    hud.single_mut().sections[0].value = format!(
        "3D DUNGEON | Section: {:?} | Cam: {cam_label} | Health: {} | Enemy: {} ({:?}) | Tick: {}\nKB: WASD move  Q/E/RMB orbit  Wheel zoom  C cam  M map  Space attack  R restart\nXbox: LS move  RS orbit  LT/LB zoom  R3 cam  Y map  X/RT/RB attack  Start restart\n{}{}{}{}{}{}",
        session.coord(), game.health(), enemy_hp, game.enemy_action(), game.tick(), outcome,
        if game.is_attacking() { "\nAttacking" } else { "" },
        loading,
        inventory,
        drop,
        session.error.as_ref().map_or(String::new(), |error| format!("\nERROR: {error}"))
    );
}

#[derive(Resource)]
struct SmokeTimer {
    timeout: Timer,
    ready: Timer,
}

fn smoke_exit(
    time: Res<Time>,
    mut timer: ResMut<SmokeTimer>,
    session: Res<Session>,
    warrior: Option<Res<WarriorLoad>>,
    (asset_server, instances, spawner): (
        Res<AssetServer>,
        Query<&SceneInstance, With<ActorVisual>>,
        Res<SceneSpawner>,
    ),
    mut exit: EventWriter<AppExit>,
) {
    timer.timeout.tick(time.delta());
    if let Some(error) = &session.error {
        error!("prototype smoke failed: {error}");
        exit.send(AppExit::error());
        return;
    }
    if warrior.as_ref().is_some_and(|load| load.failed) {
        error!("prototype smoke failed: Warrior3 could not be loaded");
        exit.send(AppExit::error());
        return;
    }
    if warrior.as_ref().is_some_and(|load| load.ready)
        && timer.ready.tick(time.delta()).just_finished()
    {
        finish_smoke(&session, &mut exit);
        return;
    }
    if timer.timeout.finished() {
        if let Some(load) = warrior {
            if !load.ready {
                let instance = instances.get_single().ok();
                error!(
                    "prototype smoke failed: Warrior3 scene not ready: root={:?}, scene={:?}, dependencies={:?}, instance_ready={:?}",
                    asset_server.get_load_state(load.root.id()),
                    asset_server.get_load_state(load.scene.id()),
                    asset_server.get_recursive_dependency_load_state(load.scene.id()),
                    instance.map(|instance| spawner.instance_is_ready(**instance)),
                );
                exit.send(AppExit::error());
                return;
            }
        }
        finish_smoke(&session, &mut exit);
    }
}

fn finish_smoke(session: &Session, exit: &mut EventWriter<AppExit>) {
    if session.current().tick() == 0 {
        error!("prototype smoke failed: real-time encounter did not advance");
        exit.send(AppExit::error());
    } else {
        info!("prototype client smoke completed");
        exit.send(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon_3d::tile_position;

    #[test]
    fn tile_coordinates_map_north_to_negative_z() {
        let origin = tile_position(Point { x: 40, y: 40 }, 0.55);
        assert_eq!(
            tile_position(Point { x: 41, y: 40 }, 0.55) - origin,
            Vec3::X
        );
        assert_eq!(
            tile_position(Point { x: 40, y: 41 }, 0.55) - origin,
            Vec3::NEG_Z
        );
        assert_eq!(origin.y, 0.55);
        let rig = CameraRig::default();
        assert_eq!(
            camera_transform(
                SimVec2::new(41.5 * TILE_SIZE_CM, 40.5 * TILE_SIZE_CM),
                rig,
                None
            )
            .translation
                - camera_transform(
                    SimVec2::new(40.5 * TILE_SIZE_CM, 40.5 * TILE_SIZE_CM),
                    rig,
                    None
                )
                .translation,
            Vec3::X
        );
        assert_eq!(
            world_position(SimVec2::new(40.5 * TILE_SIZE_CM, 40.5 * TILE_SIZE_CM), 0.55),
            origin
        );
    }

    #[test]
    fn maps_controls_to_continuous_axes() {
        let mut keys = ButtonInput::default();
        assert_eq!(movement_input(&keys), SimVec2::new(0.0, 0.0));
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::KeyD);
        assert_eq!(movement_input(&keys), SimVec2::new(1.0, 1.0));
        keys.press(KeyCode::KeyA);
        assert_eq!(movement_input(&keys), SimVec2::new(0.0, 1.0));
    }

    #[test]
    fn input_advances_simulation_and_restart_resets_it() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Session::new())
            .add_systems(Update, handle_input);
        let initial = app.world().resource::<Session>().game.player();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(120));
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(20));
        app.update();
        let game = &app.world().resource::<Session>().game;
        assert_eq!(game.tick(), 7);
        assert!(game.player().y > initial.y);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::KeyR);
        app.update();
        assert_eq!(app.world().resource::<Session>().game.player(), initial);
        assert_eq!(app.world().resource::<Session>().game.tick(), 0);
    }

    #[test]
    fn attack_press_waits_for_tick_and_catch_up_is_bounded() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Session::new())
            .add_systems(Update, handle_input);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(5));
        app.update();
        assert!(app.world().resource::<Session>().attack_pending);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Space);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(500));
        app.update();
        let session = app.world().resource::<Session>();
        assert!(!session.attack_pending);
        assert_eq!(session.game.tick(), 10);
    }

    #[test]
    fn restart_does_not_hide_asset_failure() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Session {
                error: Some("asset load failed".into()),
                ..Session::new()
            })
            .insert_resource(WarriorLoad {
                root: Handle::default(),
                scene: Handle::default(),
                ready: false,
                failed: true,
            })
            .add_systems(Update, handle_input);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        assert_eq!(
            app.world().resource::<Session>().error.as_deref(),
            Some("asset load failed")
        );
    }

    #[test]
    fn input_waits_for_model_to_load() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Session::new())
            .insert_resource(WarriorLoad {
                root: Handle::default(),
                scene: Handle::default(),
                ready: false,
                failed: false,
            })
            .add_systems(Update, handle_input);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_millis(100));
        app.update();
        assert_eq!(app.world().resource::<Session>().game.tick(), 0);
    }

    fn world_input_tick(app: &mut App, key: Option<KeyCode>) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if let Some(key) = key {
            keys.press(key);
        }
        app.world_mut().resource_mut::<Time>().advance_by(STEP);
        app.update();
        assert!(app.world().resource::<Session>().error.is_none());
    }

    fn walk_to(app: &mut App, destination: Point, stop_near_enemy: bool) {
        let game = app.world().resource::<Session>().current();
        let current = game.player();
        let from = Point {
            x: (current.x / TILE_SIZE_CM) as usize,
            y: (current.y / TILE_SIZE_CM) as usize,
        };
        let path = game
            .section()
            .shortest_path(from, destination)
            .unwrap()
            .unwrap();
        for point in path.iter().skip(1) {
            let target = SimVec2::new(
                (point.x as f64 + 0.5) * TILE_SIZE_CM,
                (point.y as f64 + 0.5) * TILE_SIZE_CM,
            );
            for _ in 0..100 {
                let game = app.world().resource::<Session>().current();
                let player = game.player();
                if stop_near_enemy {
                    if let Some(enemy) = game.enemy() {
                        if (player.x - enemy.x).hypot(player.y - enemy.y) <= 220.0 {
                            return;
                        }
                    }
                }
                let dx = target.x - player.x;
                let dy = target.y - player.y;
                if dx.abs() < 4.0 && dy.abs() < 4.0 {
                    break;
                }
                let key = if dx.abs() >= 4.0 {
                    if dx > 0.0 {
                        KeyCode::KeyD
                    } else {
                        KeyCode::KeyA
                    }
                } else if dy > 0.0 {
                    KeyCode::KeyW
                } else {
                    KeyCode::KeyS
                };
                world_input_tick(app, Some(key));
            }
        }
    }

    #[test]
    fn world_input_changes_floor_camera_and_restart_restores_start() {
        let mut config = tbc_simulation::realtime::prototype_enemy_config();
        config.aggro_distance = 0.0;
        let mut session = Session::new_world();
        session.world = Some(RealtimeWorld::with_enemy_config(SEEDS, config).unwrap());
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(CameraRig::default())
            .insert_resource(session)
            .insert_resource(DungeonAssets {
                coord: (0, 0),
                floor_mesh: Handle::default(),
                floor_material: Handle::default(),
                wall_mesh: Handle::default(),
                wall_material: Handle::default(),
                wall_trim_mesh: Handle::default(),
                wall_trim_material: Handle::default(),
                ceiling_mesh: Handle::default(),
                ceiling_material: Handle::default(),
                portal_pillar_mesh: Handle::default(),
                portal_material: Handle::default(),
                torch_mesh: Handle::default(),
                torch_material: Handle::default(),
                kit: None,
            })
            .add_systems(Update, (handle_input, render_floor, render_state).chain());
        app.world_mut().spawn((Transform::default(), FollowCamera));
        app.world_mut()
            .spawn((Text::from_section("", TextStyle::default()), Hud));
        app.world_mut().spawn((
            Transform::default(),
            Visibility::default(),
            ActorVisual::Player,
        ));
        app.world_mut().spawn(SectionFloor);

        let game = app.world().resource::<Session>().current();
        let portal = game.section().portals[0];
        let destination = game.section().portal_destination((0, 0), portal).unwrap();
        walk_to(&mut app, portal, false);
        let last = SECTION_TILES - 1;
        let (outward, back) = if portal.x == 0 {
            (KeyCode::KeyA, KeyCode::KeyD)
        } else if portal.x == last {
            (KeyCode::KeyD, KeyCode::KeyA)
        } else if portal.y == 0 {
            (KeyCode::KeyS, KeyCode::KeyW)
        } else {
            (KeyCode::KeyW, KeyCode::KeyS)
        };
        for _ in 0..100 {
            if app.world().resource::<Session>().coord() != (0, 0) {
                break;
            }
            world_input_tick(&mut app, Some(outward));
        }
        assert_eq!(
            app.world().resource::<Session>().coord(),
            destination.section
        );
        assert_eq!(
            app.world().resource::<DungeonAssets>().coord,
            destination.section
        );
        let mut expected = {
            let section = app.world().resource::<Session>().current().section();
            (0..SECTION_TILES)
                .flat_map(|y| (0..SECTION_TILES).map(move |x| Point { x, y }))
                .filter(|point| section.is_walkable(*point))
                .map(|point| {
                    let position = tile_position(point, 0.0);
                    (position.x.to_bits(), position.z.to_bits())
                })
                .collect::<Vec<_>>()
        };
        let mut actual = app
            .world_mut()
            .query_filtered::<&Transform, With<SectionFloor>>()
            .iter(app.world())
            .map(|transform| {
                (
                    transform.translation.x.to_bits(),
                    transform.translation.z.to_bits(),
                )
            })
            .collect::<Vec<_>>();
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual, expected);
        let rig = *app.world().resource::<CameraRig>();
        let player = app.world().resource::<Session>().current().player();
        let expected_camera = camera_transform(
            player,
            rig,
            Some(app.world().resource::<Session>().current().section()),
        );
        let camera = app
            .world_mut()
            .query_filtered::<&Transform, With<FollowCamera>>()
            .single(app.world());
        assert_eq!(*camera, expected_camera);
        let wall_count = app
            .world_mut()
            .query_filtered::<Entity, With<SectionWall>>()
            .iter(app.world())
            .count();
        assert!(
            wall_count > 0,
            "3D walls must be spawned for the new section"
        );
        for _ in 0..100 {
            if app.world().resource::<Session>().coord() == (0, 0) {
                break;
            }
            world_input_tick(&mut app, Some(back));
        }
        assert_eq!(app.world().resource::<Session>().coord(), (0, 0));
        assert_eq!(app.world().resource::<DungeonAssets>().coord, (0, 0));
        for _ in 0..100 {
            if app.world().resource::<Session>().coord() == destination.section {
                break;
            }
            world_input_tick(&mut app, Some(outward));
        }
        assert_eq!(
            app.world().resource::<Session>().coord(),
            destination.section
        );
        world_input_tick(&mut app, Some(KeyCode::KeyR));
        let session = app.world().resource::<Session>();
        assert!(session.world.is_some());
        assert_eq!(session.coord(), (0, 0));
        assert_eq!(session.current().tick(), 0);
        assert_eq!(app.world().resource::<DungeonAssets>().coord, (0, 0));
    }

    #[test]
    fn consumable_arguments_and_file_failures_are_explicit() {
        let strings = |args: &[&str]| args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        assert_eq!(Session::consumable_paths(&strings(&[])).unwrap(), None);
        assert!(Session::consumable_paths(&strings(&["--consumables", "items", "tiers"])).is_err());
        assert!(
            Session::consumable_paths(&strings(&["--world", "--consumables", "items"])).is_err()
        );
        assert!(Session::consumable_paths(&strings(&[
            "--world",
            "--consumables",
            "items",
            "--warrior"
        ]))
        .is_err());
        assert!(Session::consumable_paths(&strings(&[
            "--world",
            "--consumables",
            "a",
            "b",
            "--consumables",
            "c",
            "d"
        ]))
        .is_err());
        assert!(
            Session::consumable_session("nonexistent-item-file", "nonexistent-tier-file").is_err()
        );
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures");
        let items = root.join("consumables.json");
        let tiers = root.join("consumable-tiers.json");
        let session =
            Session::consumable_session(items.to_str().unwrap(), tiers.to_str().unwrap()).unwrap();
        assert!(session.world.unwrap().inventory().is_some());
    }

    #[test]
    fn client_combat_shows_consumable_pickup_and_restart_preserves_mode() {
        let items = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let tiers = parse_consumable_tiers(include_str!("../../../fixtures/consumable-tiers.json"))
            .unwrap();
        let mut config = prototype_enemy_config();
        config.aggro_distance = 0.0;
        config.max_health = 10.0;
        let world =
            RealtimeWorld::with_consumable_drops(SEEDS, config, items, tiers, 1, 0).unwrap();
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Session::from_world(world))
            .add_systems(Update, (handle_input, render_state).chain());
        app.world_mut().spawn((Transform::default(), FollowCamera));
        app.world_mut()
            .spawn((Text::from_section("", TextStyle::default()), Hud));
        let enemy = app.world().resource::<Session>().current().enemy().unwrap();
        walk_to(
            &mut app,
            Point {
                x: (enemy.x / TILE_SIZE_CM) as usize,
                y: (enemy.y / TILE_SIZE_CM) as usize,
            },
            true,
        );
        for _ in 0..100 {
            if app
                .world()
                .resource::<Session>()
                .current()
                .enemy()
                .is_none()
            {
                break;
            }
            world_input_tick(&mut app, Some(KeyCode::Space));
        }
        let hud = app
            .world_mut()
            .query_filtered::<&Text, With<Hud>>()
            .single(app.world());
        assert!(hud.sections[0].value.contains("Drop: Example red"));
        let loot = app.world().resource::<Session>().current().loot().unwrap();
        walk_to(
            &mut app,
            Point {
                x: (loot.x / TILE_SIZE_CM) as usize,
                y: (loot.y / TILE_SIZE_CM) as usize,
            },
            false,
        );
        let hud = app
            .world_mut()
            .query_filtered::<&Text, With<Hud>>()
            .single(app.world());
        assert!(hud.sections[0].value.contains("Inventory: Example red x1"));
        world_input_tick(&mut app, Some(KeyCode::KeyR));
        let session = app.world().resource::<Session>();
        assert_eq!(session.current().tick(), 0);
        assert!(session
            .world
            .as_ref()
            .unwrap()
            .inventory()
            .unwrap()
            .stacks()
            .is_empty());
        let hud = app
            .world_mut()
            .query_filtered::<&Text, With<Hud>>()
            .single(app.world());
        assert!(hud.sections[0].value.contains("Inventory: empty"));
    }

    #[test]
    fn border_walls_only_surround_walkable_tiles() {
        let section = tbc_generation::generate(SEEDS, (0, 0));
        let mut wall_tiles = 0usize;
        for y in 0..SECTION_TILES {
            for x in 0..SECTION_TILES {
                let point = Point { x, y };
                if dungeon_3d::is_border_wall(&section, point) {
                    assert!(!section.is_walkable(point));
                    wall_tiles += 1;
                }
            }
        }
        assert!(wall_tiles > 200);
    }

    #[test]
    fn camera_relative_movement_rotates_with_yaw() {
        let forward = SimVec2::new(0.0, 1.0);
        let at_zero = camera_relative_movement(forward, 0.0);
        assert!((at_zero.x).abs() < 1e-6);
        assert!((at_zero.y - 1.0).abs() < 1e-6);

        let turned_left = camera_relative_movement(forward, std::f32::consts::FRAC_PI_2);
        assert!((turned_left.x + 1.0).abs() < 1e-5);
        assert!((turned_left.y).abs() < 1e-5);
    }

    #[test]
    fn third_person_camera_pulls_in_before_walls() {
        let section = tbc_generation::generate(SEEDS, (0, 0));
        // Find a walkable tile whose immediate south neighbor (y - 1) is solid.
        let mut wall_backed = None;
        for y in 1..SECTION_TILES {
            for x in 0..SECTION_TILES {
                let p = Point { x, y };
                let south = Point { x, y: y - 1 };
                if section.is_walkable(p) && !section.is_walkable(south) {
                    wall_backed = Some(p);
                    break;
                }
            }
            if wall_backed.is_some() {
                break;
            }
        }
        let tile = wall_backed.expect("generated section must have a south-facing wall");
        let player = SimVec2::new(
            (tile.x as f64 + 0.5) * TILE_SIZE_CM,
            (tile.y as f64 + 0.5) * TILE_SIZE_CM,
        );
        let rig = CameraRig::default();
        let free_cam = camera_transform(player, rig, None);
        let clipped_cam = camera_transform(player, rig, Some(&section));
        let pivot = world_position(player, PLAYER_EYE_HEIGHT);
        assert!(
            clipped_cam.translation.distance(pivot) < free_cam.translation.distance(pivot),
            "camera must pull in when a solid wall sits behind the hero"
        );
    }

    #[test]
    fn xbox_stick_deadzone_and_attack_buttons_work() {
        let pad = Gamepad::new(0);
        let mut axes = Axis::<GamepadAxis>::default();
        let mut buttons = ButtonInput::<GamepadButton>::default();

        // Small drift inside deadzone is ignored.
        axes.set(GamepadAxis::new(pad, GamepadAxisType::LeftStickX), 0.1);
        axes.set(GamepadAxis::new(pad, GamepadAxisType::LeftStickY), -0.1);
        assert_eq!(
            gamepad_movement([pad], Some(&axes), Some(&buttons)),
            SimVec2::new(0.0, 0.0)
        );

        // Deflected stick produces analog movement.
        axes.set(GamepadAxis::new(pad, GamepadAxisType::LeftStickX), 0.75);
        axes.set(GamepadAxis::new(pad, GamepadAxisType::LeftStickY), 0.5);
        let mv = gamepad_movement([pad], Some(&axes), Some(&buttons));
        assert!((mv.x - 0.75).abs() < 1e-6);
        assert!((mv.y - 0.5).abs() < 1e-6);

        // Xbox X (West) triggers attack.
        assert_eq!(gamepad_attack([pad], Some(&buttons)), (false, false));
        buttons.press(GamepadButton::new(pad, GamepadButtonType::West));
        assert_eq!(gamepad_attack([pad], Some(&buttons)), (true, true));
    }
}
