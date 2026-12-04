use bevy::app::AppExit;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::window::{WindowPlugin, WindowResolution};
use tbc_generation::{Point, Seeds, SECTION_TILES};
use tbc_simulation::{Action, Direction, Game, Status};

const TILE: f32 = 1.0;
const SEEDS: Seeds = Seeds {
    start: 20261011,
    session: 13422,
};

#[derive(Resource)]
struct Session {
    game: Game,
    error: Option<String>,
}

#[derive(Resource)]
struct Repeat(Timer);

#[derive(Component)]
enum ActorVisual {
    Player,
    Monster,
    Loot,
}
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct FollowCamera;

fn main() {
    let smoke = std::env::args().skip(1).any(|arg| arg == "--smoke");
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "TBC Rust - prototype".into(),
            resolution: WindowResolution::new(1000.0, 900.0),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(Session {
        game: Game::new(SEEDS),
        error: None,
    })
    .insert_resource(Repeat(Timer::from_seconds(0.14, TimerMode::Repeating)))
    .add_systems(Startup, setup)
    .add_systems(Update, (handle_input, render_state).chain());
    if smoke {
        app.insert_resource(SmokeTimer(Timer::from_seconds(8.0, TimerMode::Once)))
            .add_systems(Update, smoke_exit);
    }
    app.run();
}

fn tile_position(point: Point, height: f32) -> Vec3 {
    let half = SECTION_TILES as f32 * TILE / 2.0;
    Vec3::new(
        point.x as f32 * TILE - half + TILE / 2.0,
        height,
        half - point.y as f32 * TILE - TILE / 2.0,
    )
}

fn camera_transform(player: Point) -> Transform {
    let target = tile_position(player, 0.0);
    Transform::from_translation(target + Vec3::new(0.0, 18.0, 14.0)).looking_at(target, Vec3::Y)
}

fn setup(
    mut commands: Commands,
    session: Res<Session>,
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
            transform: camera_transform(session.game.player()),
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
    for y in 0..SECTION_TILES {
        for x in 0..SECTION_TILES {
            let point = Point { x, y };
            if session.game.section().is_walkable(point) {
                commands.spawn(PbrBundle {
                    mesh: floor_mesh.clone(),
                    material: floor_material.clone(),
                    transform: Transform::from_translation(tile_position(point, 0.0)),
                    ..default()
                });
            }
        }
    }
    commands.spawn((
        PbrBundle {
            mesh: actor_mesh.clone(),
            material: player_material,
            transform: Transform::from_translation(tile_position(session.game.player(), 0.55)),
            ..default()
        },
        ActorVisual::Player,
    ));
    commands.spawn((
        PbrBundle {
            mesh: actor_mesh,
            material: enemy_material,
            transform: Transform::from_translation(tile_position(
                session
                    .game
                    .enemy()
                    .expect("new encounter has an enemy")
                    .position,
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
            transform: Transform::from_translation(tile_position(session.game.player(), 0.2)),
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

fn selected_action(keys: &ButtonInput<KeyCode>) -> Option<Action> {
    let active = |key| keys.pressed(key) || keys.just_pressed(key);
    if active(KeyCode::Space) {
        Some(Action::Attack)
    } else if active(KeyCode::KeyW) || active(KeyCode::ArrowUp) {
        Some(Action::Move(Direction::North))
    } else if active(KeyCode::KeyS) || active(KeyCode::ArrowDown) {
        Some(Action::Move(Direction::South))
    } else if active(KeyCode::KeyD) || active(KeyCode::ArrowRight) {
        Some(Action::Move(Direction::East))
    } else if active(KeyCode::KeyA) || active(KeyCode::ArrowLeft) {
        Some(Action::Move(Direction::West))
    } else if active(KeyCode::Period) {
        Some(Action::Wait)
    } else {
        None
    }
}

fn action_just_pressed(keys: &ButtonInput<KeyCode>, action: Action) -> bool {
    let codes: &[KeyCode] = match action {
        Action::Move(Direction::North) => &[KeyCode::KeyW, KeyCode::ArrowUp],
        Action::Move(Direction::South) => &[KeyCode::KeyS, KeyCode::ArrowDown],
        Action::Move(Direction::East) => &[KeyCode::KeyD, KeyCode::ArrowRight],
        Action::Move(Direction::West) => &[KeyCode::KeyA, KeyCode::ArrowLeft],
        Action::Attack => &[KeyCode::Space],
        Action::Wait => &[KeyCode::Period],
    };
    codes.iter().any(|key| keys.just_pressed(*key))
}

fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut repeat: ResMut<Repeat>,
    mut session: ResMut<Session>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        session.game = Game::new(SEEDS);
        session.error = None;
        return;
    }
    repeat.0.tick(time.delta());
    if session.game.status() != Status::Playing || session.error.is_some() {
        return;
    }
    let Some(action) = selected_action(&keys) else {
        return;
    };
    let pressed = action_just_pressed(&keys, action);
    if pressed {
        repeat.0.reset();
    }
    if pressed || repeat.0.just_finished() {
        if let Err(error) = session.game.step(action) {
            error!("simulation stopped: {error}");
            session.error = Some(error.to_string());
        }
    }
}

fn render_state(
    session: Res<Session>,
    mut actors: Query<(&ActorVisual, &mut Transform, &mut Visibility), Without<FollowCamera>>,
    mut camera: Query<&mut Transform, (With<FollowCamera>, Without<ActorVisual>)>,
    mut hud: Query<&mut Text, With<Hud>>,
) {
    let game = &session.game;
    *camera.single_mut() = camera_transform(game.player());
    for (actor, mut transform, mut visibility) in &mut actors {
        let (point, height) = match actor {
            ActorVisual::Player => (Some(game.player()), 0.55),
            ActorVisual::Monster => (game.enemy().map(|enemy| enemy.position), 0.55),
            ActorVisual::Loot => (game.loot(), 0.2),
        };
        *visibility = if let Some(point) = point {
            transform.translation = tile_position(point, height);
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    let outcome = match game.status() {
        Status::Playing => "Defeat the red enemy and collect gold loot.",
        Status::Dead => "You died. Press R to restart.",
        Status::Won => "Loot collected! Press R to restart.",
    };
    let enemy_hp = game.enemy().map_or(0, |enemy| enemy.health);
    hud.single_mut().sections[0].value = format!(
        "PROTOTYPE | Health: {} | Enemy: {} | Turn: {}\nWASD/arrows move  Space attack  . wait  R restart\n{}{}",
        game.health(), enemy_hp, game.turns(), outcome,
        session.error.as_ref().map_or(String::new(), |error| format!("\nERROR: {error}"))
    );
}

#[derive(Resource)]
struct SmokeTimer(Timer);

fn smoke_exit(time: Res<Time>, mut timer: ResMut<SmokeTimer>, mut exit: EventWriter<AppExit>) {
    if timer.0.tick(time.delta()).just_finished() {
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
            camera_transform(Point { x: 41, y: 40 }).translation
                - camera_transform(Point { x: 40, y: 40 }).translation,
            Vec3::X
        );
    }

    #[test]
    fn maps_controls_to_simulation_actions() {
        let mut keys = ButtonInput::default();
        assert_eq!(selected_action(&keys), None);
        keys.press(KeyCode::KeyW);
        assert_eq!(selected_action(&keys), Some(Action::Move(Direction::North)));
        keys.press(KeyCode::Space);
        assert_eq!(selected_action(&keys), Some(Action::Attack));
        keys.release(KeyCode::Space);
        assert_eq!(selected_action(&keys), Some(Action::Attack));
    }

    #[test]
    fn input_advances_simulation_and_restart_resets_it() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .insert_resource(ButtonInput::<KeyCode>::default())
            .insert_resource(Repeat(Timer::from_seconds(0.14, TimerMode::Repeating)))
            .insert_resource(Session {
                game: Game::new(SEEDS),
                error: None,
            })
            .add_systems(Update, handle_input);
        let initial = app.world().resource::<Session>().game.clone();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(120));
        app.update();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::ZERO);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(30));
        app.update();
        let game = &app.world().resource::<Session>().game;
        assert_eq!(game.turns(), 1);
        assert_eq!(game.player().y, initial.player().y + 1);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::KeyR);
        app.update();
        assert_eq!(app.world().resource::<Session>().game, initial);
    }
}
