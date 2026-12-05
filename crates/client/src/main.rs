use bevy::app::AppExit;
use bevy::asset::{LoadState, RecursiveDependencyLoadState};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::scene::{SceneInstance, SceneSpawner};
use bevy::window::{WindowPlugin, WindowResolution};
use std::time::Duration;
use tbc_data::{parse_consumable_tiers, parse_consumables};
use tbc_generation::{Point, Section, Seeds, SECTION_TILES};
use tbc_simulation::movement::Vec2 as SimVec2;
use tbc_simulation::realtime::{
    prototype_enemy_config, Input, RealtimeGame, RealtimeWorld, STEP, TILE_SIZE_CM,
};
use tbc_simulation::{FixedStepClock, Status};

mod route_smoke;

const TILE: f32 = 1.0;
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
    error: Option<String>,
}

impl Session {
    fn new() -> Self {
        Self {
            game: RealtimeGame::new(SEEDS).expect("prototype encounter configuration is valid"),
            world: None,
            initial_world: None,
            clock: FixedStepClock::new(STEP).expect("prototype step is nonzero"),
            attack_pending: false,
            error: None,
        }
    }

    fn new_world() -> Self {
        Self::from_world(RealtimeWorld::new(SEEDS).expect("prototype world configuration is valid"))
    }

    fn from_world(world: RealtimeWorld) -> Self {
        Self {
            initial_world: Some(world.clone()),
            world: Some(world),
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
    Facing,
    Monster,
    Loot,
}
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct FollowCamera;
#[derive(Component)]
struct SectionFloor;

#[derive(Resource)]
struct FloorVisual {
    coord: (i32, i32),
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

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
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "TBC Rust - prototype".into(),
            resolution: if route_smoke {
                WindowResolution::new(480.0, 360.0)
            } else {
                WindowResolution::new(1000.0, 900.0)
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(session)
    .insert_resource(ClientOptions {
        warrior: args.iter().any(|arg| arg == "--warrior"),
    })
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (check_warrior, handle_input, render_floor, render_state).chain(),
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

fn tile_position(point: Point, height: f32) -> Vec3 {
    let half = SECTION_TILES as f32 * TILE / 2.0;
    Vec3::new(
        point.x as f32 * TILE - half + TILE / 2.0,
        height,
        half - point.y as f32 * TILE - TILE / 2.0,
    )
}

fn world_position(position: SimVec2, height: f32) -> Vec3 {
    let half = SECTION_TILES as f32 * TILE / 2.0;
    Vec3::new(
        position.x as f32 / TILE_SIZE_CM as f32 * TILE - half,
        height,
        half - position.y as f32 / TILE_SIZE_CM as f32 * TILE,
    )
}

fn camera_transform(player: SimVec2) -> Transform {
    let target = world_position(player, 0.0);
    Transform::from_translation(target + Vec3::new(0.0, 18.0, 14.0)).looking_at(target, Vec3::Y)
}

fn spawn_floor(
    commands: &mut Commands,
    section: &Section,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
) {
    for y in 0..SECTION_TILES {
        for x in 0..SECTION_TILES {
            let point = Point { x, y };
            if section.is_walkable(point) {
                commands.spawn((
                    PbrBundle {
                        mesh: mesh.clone(),
                        material: material.clone(),
                        transform: Transform::from_translation(tile_position(point, 0.0)),
                        ..default()
                    },
                    SectionFloor,
                ));
            }
        }
    }
}

fn setup(
    mut commands: Commands,
    session: Res<Session>,
    options: Res<ClientOptions>,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3dBundle {
            tonemapping: Tonemapping::Reinhard,
            projection: OrthographicProjection {
                scaling_mode: bevy::render::camera::ScalingMode::FixedVertical(22.0),
                ..default()
            }
            .into(),
            transform: camera_transform(session.current().player()),
            ..default()
        },
        FollowCamera,
    ));
    commands.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 10000.0,
    });
    let floor_mesh = meshes.add(Cuboid::new(TILE - 0.03, 0.1, TILE - 0.03));
    let actor_mesh = meshes.add(Cuboid::new(0.7, 1.0, 0.7));
    let loot_mesh = meshes.add(Cuboid::new(0.5, 0.3, 0.5));
    let floor_material = materials.add(Color::srgb(0.30, 0.32, 0.36));
    let player_material = materials.add(Color::srgb(0.25, 0.85, 1.0));
    let enemy_material = materials.add(Color::srgb(0.95, 0.25, 0.25));
    let loot_material = materials.add(Color::srgb(1.0, 0.85, 0.1));
    spawn_floor(
        &mut commands,
        session.current().section(),
        &floor_mesh,
        &floor_material,
    );
    commands.insert_resource(FloorVisual {
        coord: session.coord(),
        mesh: floor_mesh,
        material: floor_material,
    });
    if options.warrior {
        let root = asset_server.load("tbc/warrior3.glb");
        let scene = asset_server.load("tbc/warrior3.glb#Scene0");
        commands.spawn((
            SceneBundle {
                scene: scene.clone(),
                transform: Transform::from_translation(world_position(
                    session.current().player(),
                    0.05,
                )),
                ..default()
            },
            ActorVisual::PlayerModel,
        ));
        commands.insert_resource(WarriorLoad {
            root,
            scene,
            ready: false,
            failed: false,
        });
    } else {
        commands.spawn((
            PbrBundle {
                mesh: actor_mesh.clone(),
                material: player_material,
                transform: Transform::from_translation(world_position(
                    session.current().player(),
                    0.55,
                )),
                ..default()
            },
            ActorVisual::Player,
        ));
    }
    commands.spawn((
        PbrBundle {
            mesh: meshes.add(Cuboid::new(0.18, 0.2, 0.18)),
            material: materials.add(Color::srgb(0.25, 0.85, 1.0)),
            transform: Transform::from_translation(world_position(session.current().player(), 0.2)),
            ..default()
        },
        ActorVisual::Facing,
    ));
    commands.spawn((
        PbrBundle {
            mesh: actor_mesh,
            material: enemy_material,
            transform: Transform::from_translation(world_position(
                session
                    .current()
                    .enemy()
                    .expect("new encounter has an enemy"),
                0.55,
            )),
            ..default()
        },
        ActorVisual::Monster,
    ));
    commands.spawn((
        PbrBundle {
            mesh: loot_mesh,
            material: loot_material,
            transform: Transform::from_translation(world_position(session.current().player(), 0.2)),
            visibility: Visibility::Hidden,
            ..default()
        },
        ActorVisual::Loot,
    ));
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: 17.0,
                color: Color::WHITE,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(12.0),
            top: Val::Px(8.0),
            ..default()
        })
        .with_background_color(Color::srgba(0.0, 0.0, 0.0, 0.8)),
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

fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut session: ResMut<Session>,
    warrior: Option<Res<WarriorLoad>>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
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
    session.attack_pending |= keys.just_pressed(KeyCode::Space);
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
    for _ in 0..ticks {
        let input = Input {
            movement: movement_input(&keys),
            attack: keys.pressed(KeyCode::Space) || session.attack_pending,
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
}

fn render_floor(
    mut commands: Commands,
    session: Res<Session>,
    mut floor: ResMut<FloorVisual>,
    old: Query<Entity, With<SectionFloor>>,
) {
    if floor.coord == session.coord() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    spawn_floor(
        &mut commands,
        session.current().section(),
        &floor.mesh,
        &floor.material,
    );
    floor.coord = session.coord();
}

fn render_state(
    session: Res<Session>,
    warrior: Option<Res<WarriorLoad>>,
    mut actors: Query<(&ActorVisual, &mut Transform, &mut Visibility), Without<FollowCamera>>,
    mut camera: Query<&mut Transform, (With<FollowCamera>, Without<ActorVisual>)>,
    mut hud: Query<&mut Text, With<Hud>>,
) {
    let game = session.current();
    *camera.single_mut() = camera_transform(game.player());
    for (actor, mut transform, mut visibility) in &mut actors {
        let (point, height) = match actor {
            ActorVisual::Player => (Some(game.player()), 0.55),
            ActorVisual::PlayerModel => (Some(game.player()), 0.05),
            ActorVisual::Facing => {
                let player = game.player();
                let facing = game.facing();
                (
                    Some(SimVec2::new(
                        player.x + facing.x * 165.0,
                        player.y + facing.y * 165.0,
                    )),
                    0.2,
                )
            }
            ActorVisual::Monster => (game.enemy(), 0.55),
            ActorVisual::Loot => (game.loot(), 0.2),
        };
        *visibility = if let Some(point) = point {
            transform.translation = world_position(point, height);
            Visibility::Visible
        } else {
            Visibility::Hidden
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
    hud.single_mut().sections[0].value = format!(
        "REAL-TIME PROTOTYPE | Section: {:?} | Health: {} | Enemy: {} ({:?}) | Tick: {}\nWASD/arrows move and face  Space attack  R restart\n{}{}{}{}{}{}",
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
        assert_eq!(
            camera_transform(SimVec2::new(41.5 * TILE_SIZE_CM, 40.5 * TILE_SIZE_CM)).translation
                - camera_transform(SimVec2::new(40.5 * TILE_SIZE_CM, 40.5 * TILE_SIZE_CM))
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
            .insert_resource(session)
            .insert_resource(FloorVisual {
                coord: (0, 0),
                mesh: Handle::default(),
                material: Handle::default(),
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
            app.world().resource::<FloorVisual>().coord,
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
        let player = app.world().resource::<Session>().current().player();
        let camera = app
            .world_mut()
            .query_filtered::<&Transform, With<FollowCamera>>()
            .single(app.world());
        assert_eq!(*camera, camera_transform(player));
        for _ in 0..100 {
            if app.world().resource::<Session>().coord() == (0, 0) {
                break;
            }
            world_input_tick(&mut app, Some(back));
        }
        assert_eq!(app.world().resource::<Session>().coord(), (0, 0));
        assert_eq!(app.world().resource::<FloorVisual>().coord, (0, 0));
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
        assert_eq!(app.world().resource::<FloorVisual>().coord, (0, 0));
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
}
