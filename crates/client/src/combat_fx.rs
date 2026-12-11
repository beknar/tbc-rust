use bevy::prelude::*;
use tbc_simulation::movement::Vec2 as SimVec2;

use crate::dungeon_3d::world_position;
use crate::{ActorVisual, Session};

const MAX_BLOOD_DECALS: usize = 160;
const GRAVITY: f32 = 9.8;

#[derive(Resource)]
pub struct CombatFxState {
    pub last_coord: (i32, i32),
    pub last_tick: u64,
    pub last_player_hp: f64,
    pub last_enemy_hp: f64,
    pub enemy_max_hp: f64,
    pub last_enemy_pos: Option<SimVec2>,
    pub player_hit_timer: f32,
    pub enemy_hit_timer: f32,
    pub enemy_drip_timer: f32,
    pub flash_alpha: f32,
    pub rng: u64,
    pub drop_mesh: Handle<Mesh>,
    pub decal_mesh: Handle<Mesh>,
    pub wound_mesh: Handle<Mesh>,
    pub blood_material: Handle<StandardMaterial>,
    pub pool_material: Handle<StandardMaterial>,
    pub wound_material: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct BloodDrop {
    pub velocity: Vec3,
    pub age: f32,
    pub max_age: f32,
}

#[derive(Component)]
pub struct BloodDecal {
    pub age: f32,
}

#[derive(Component)]
pub struct MonsterWound;

#[derive(Component)]
pub struct DamageFlashOverlay;

impl CombatFxState {
    fn next_unit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u32 << 24) as f32)
    }
}

pub fn setup_combat_fx(
    mut commands: Commands,
    session: Res<Session>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let drop_mesh = meshes.add(Sphere::new(0.011));
    let decal_mesh = meshes.add(Cylinder::new(0.065, 0.005));
    let wound_mesh = meshes.add(Sphere::new(0.032));
    let blood_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.58, 0.015, 0.015),
        emissive: LinearRgba::new(0.24, 0.008, 0.008, 1.0),
        perceptual_roughness: 0.22,
        metallic: 0.05,
        ..default()
    });
    let pool_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.34, 0.01, 0.01, 0.90),
        perceptual_roughness: 0.18,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let wound_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.52, 0.01, 0.01),
        emissive: LinearRgba::new(0.35, 0.01, 0.01, 1.0),
        perceptual_roughness: 0.16,
        ..default()
    });

    // Subtle full-screen crimson hit flash when the player takes damage.
    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(0.75, 0.02, 0.02, 0.0)),
            z_index: ZIndex::Global(10),
            ..default()
        },
        DamageFlashOverlay,
    ));

    let game = session.current();
    commands.insert_resource(CombatFxState {
        last_coord: session.coord(),
        last_tick: game.tick(),
        last_player_hp: game.health(),
        last_enemy_hp: game.enemy_health(),
        enemy_max_hp: game.enemy_health().max(1.0),
        last_enemy_pos: game.enemy(),
        player_hit_timer: 0.0,
        enemy_hit_timer: 0.0,
        enemy_drip_timer: 0.0,
        flash_alpha: 0.0,
        rng: 0x517cc1b727220a95,
        drop_mesh,
        decal_mesh,
        wound_mesh,
        blood_material,
        pool_material,
        wound_material,
    });
}

fn spawn_monster_wounds(
    commands: &mut Commands,
    fx: &mut CombatFxState,
    monster_entity: Entity,
    is_glb_model: bool,
    count: usize,
) {
    // MonsterModel is scaled by 0.34 (local height ~1.95 m), placeholder Monster is ~0.55 units.
    let (y_min, y_span, radius, wound_scale) = if is_glb_model {
        (0.75, 0.85, 0.24, 2.2)
    } else {
        (-0.15, 0.32, 0.16, 0.85)
    };
    commands.entity(monster_entity).with_children(|parent| {
        for _ in 0..count {
            let angle = fx.next_unit() * std::f32::consts::TAU;
            let y = y_min + fx.next_unit() * y_span;
            let r = radius * (0.85 + fx.next_unit() * 0.25);
            let sx = wound_scale * (0.65 + fx.next_unit() * 0.9);
            let sy = wound_scale * (0.55 + fx.next_unit() * 0.9);
            let sz = wound_scale * 0.45;
            parent.spawn((
                PbrBundle {
                    mesh: fx.wound_mesh.clone(),
                    material: fx.wound_material.clone(),
                    transform: Transform::from_xyz(angle.cos() * r, y, angle.sin() * r)
                        .with_rotation(Quat::from_rotation_y(-angle))
                        .with_scale(Vec3::new(sx, sy, sz)),
                    ..default()
                },
                MonsterWound,
            ));
        }
    });
}

fn spawn_blood_burst(
    commands: &mut Commands,
    fx: &mut CombatFxState,
    origin: Vec3,
    count: usize,
    speed_scale: f32,
) {
    for _ in 0..count {
        let angle = fx.next_unit() * std::f32::consts::TAU;
        let horiz = (0.45 + fx.next_unit() * 1.45) * speed_scale;
        let up = (1.1 + fx.next_unit() * 1.8) * speed_scale;
        let size = 0.65 + fx.next_unit() * 0.9;
        commands.spawn((
            PbrBundle {
                mesh: fx.drop_mesh.clone(),
                material: fx.blood_material.clone(),
                transform: Transform::from_translation(origin).with_scale(Vec3::splat(size)),
                ..default()
            },
            BloodDrop {
                velocity: Vec3::new(angle.cos() * horiz, up, angle.sin() * horiz),
                age: 0.0,
                max_age: 1.2,
            },
        ));
    }
}

fn spawn_blood_pool(commands: &mut Commands, fx: &CombatFxState, pos: Vec3, radius_scale: f32) {
    commands.spawn((
        PbrBundle {
            mesh: fx.decal_mesh.clone(),
            material: fx.pool_material.clone(),
            transform: Transform::from_translation(Vec3::new(pos.x, 0.056, pos.z))
                .with_scale(Vec3::new(radius_scale, 1.0, radius_scale)),
            ..default()
        },
        BloodDecal { age: 0.0 },
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn update_combat_fx(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    fx: Option<ResMut<CombatFxState>>,
    mut drops: Query<(Entity, &mut Transform, &mut BloodDrop)>,
    mut decals: Query<(Entity, &mut BloodDecal)>,
    wounds: Query<Entity, With<MonsterWound>>,
    monsters: Query<(Entity, &ActorVisual)>,
    mut flash: Query<&mut BackgroundColor, With<DamageFlashOverlay>>,
) {
    let Some(mut fx) = fx else {
        return;
    };
    let dt = time.delta_seconds().min(0.1);
    let game = session.current();
    let coord = session.coord();

    // Clear blood particles, decals, and monster wounds when changing sections or restarting.
    if coord != fx.last_coord || game.tick() < fx.last_tick {
        for (e, _, _) in &drops {
            commands.entity(e).despawn();
        }
        for (e, _) in &decals {
            commands.entity(e).despawn();
        }
        for e in &wounds {
            commands.entity(e).despawn();
        }
        fx.last_coord = coord;
        fx.last_tick = game.tick();
        fx.last_player_hp = game.health();
        fx.last_enemy_hp = game.enemy_health();
        fx.enemy_max_hp = game.enemy_health().max(1.0);
        fx.last_enemy_pos = game.enemy();
        fx.player_hit_timer = 0.0;
        fx.enemy_hit_timer = 0.0;
        fx.enemy_drip_timer = 0.0;
        fx.flash_alpha = 0.0;
    }

    // Detect player taking damage.
    let player_hp = game.health();
    if player_hp < fx.last_player_hp - 1e-4 {
        fx.player_hit_timer = 0.42;
        fx.flash_alpha = 0.34;
        let origin = world_position(game.player(), 0.36);
        spawn_blood_burst(&mut commands, &mut fx, origin, 22, 0.95);
        spawn_blood_pool(&mut commands, &fx, origin, 1.0);
    }

    // Detect monster taking damage or dying.
    let enemy_hp = game.enemy_health();
    if enemy_hp < fx.last_enemy_hp - 1e-4 {
        fx.enemy_hit_timer = 0.45;
        let enemy_pos = game.enemy().or(fx.last_enemy_pos).unwrap_or(game.player());
        let origin = world_position(enemy_pos, 0.38);
        let killed = enemy_hp <= 1e-4;
        let burst_count = if killed { 44 } else { 28 };
        let speed_scale = if killed { 1.15 } else { 0.95 };
        spawn_blood_burst(&mut commands, &mut fx, origin, burst_count, speed_scale);
        spawn_blood_pool(&mut commands, &fx, origin, if killed { 2.6 } else { 1.2 });

        if killed {
            for e in &wounds {
                commands.entity(e).despawn();
            }
        } else {
            for (entity, visual) in &monsters {
                match visual {
                    ActorVisual::MonsterModel => {
                        spawn_monster_wounds(&mut commands, &mut fx, entity, true, 5);
                    }
                    ActorVisual::Monster => {
                        spawn_monster_wounds(&mut commands, &mut fx, entity, false, 4);
                    }
                    _ => {}
                }
            }
        }
    }

    // Wounded monsters periodically drip small blood droplets as they move/fight.
    if enemy_hp > 0.0 && enemy_hp < fx.enemy_max_hp - 1e-4 {
        fx.enemy_drip_timer += dt;
        let drip_interval = if enemy_hp < fx.enemy_max_hp * 0.5 {
            0.22
        } else {
            0.42
        };
        if fx.enemy_drip_timer >= drip_interval {
            fx.enemy_drip_timer = 0.0;
            if let Some(pos) = game.enemy() {
                let origin = world_position(pos, 0.30);
                spawn_blood_burst(&mut commands, &mut fx, origin, 2, 0.35);
            }
        }
    }

    fx.last_tick = game.tick();
    fx.last_player_hp = player_hp;
    fx.last_enemy_hp = enemy_hp;
    if let Some(pos) = game.enemy() {
        fx.last_enemy_pos = Some(pos);
    }

    fx.player_hit_timer = (fx.player_hit_timer - dt).max(0.0);
    fx.enemy_hit_timer = (fx.enemy_hit_timer - dt).max(0.0);
    fx.flash_alpha = (fx.flash_alpha - dt * 1.25).max(0.0);

    if let Ok(mut bg) = flash.get_single_mut() {
        bg.0 = Color::srgba(0.75, 0.02, 0.02, fx.flash_alpha);
    }

    // Step ballistic blood droplets and turn floor impacts into blood splatter decals.
    let mut new_splatters = Vec::new();
    for (entity, mut transform, mut drop) in &mut drops {
        drop.age += dt;
        drop.velocity.y -= GRAVITY * dt;
        transform.translation += drop.velocity * dt;
        if transform.translation.y <= 0.06 {
            new_splatters.push(transform.translation);
            commands.entity(entity).despawn();
        } else if drop.age >= drop.max_age {
            commands.entity(entity).despawn();
        }
    }
    for pos in new_splatters {
        let radius = 0.55 + fx.next_unit() * 0.7;
        spawn_blood_pool(&mut commands, &fx, pos, radius);
    }

    // Age decals and cap total count so long fights stay fast.
    let mut all_decals: Vec<(Entity, f32)> = Vec::new();
    for (entity, mut decal) in &mut decals {
        decal.age += dt;
        all_decals.push((entity, decal.age));
    }
    if all_decals.len() > MAX_BLOOD_DECALS {
        all_decals.sort_by(|a, b| b.1.total_cmp(&a.1));
        for &(entity, _) in all_decals.iter().take(all_decals.len() - MAX_BLOOD_DECALS) {
            commands.entity(entity).despawn();
        }
    }
}
