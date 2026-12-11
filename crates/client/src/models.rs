use std::path::PathBuf;

use bevy::animation::graph::{AnimationGraph, AnimationNodeIndex};
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::scene::{SceneInstance, SceneSpawner};

/// Resolve the local `assets` directory as an absolute path so Bevy does not
/// anchor relative paths under `CARGO_MANIFEST_DIR` (`crates/client`).
pub fn resolve_assets_dir() -> PathBuf {
    let absolutize = |p: PathBuf| -> PathBuf {
        if p.is_absolute() {
            p
        } else {
            std::env::current_dir().map(|cwd| cwd.join(&p)).unwrap_or(p)
        }
    };
    if let Ok(root) = std::env::var("BEVY_ASSET_ROOT") {
        let candidate = absolutize(PathBuf::from(root).join("assets"));
        if candidate.is_dir() {
            return candidate;
        }
    }
    let cwd_assets = absolutize(PathBuf::from("assets"));
    if cwd_assets.is_dir() {
        return cwd_assets;
    }
    let workspace_assets = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets");
    if workspace_assets.is_dir() {
        return workspace_assets;
    }
    cwd_assets
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimState {
    Idle,
    Move,
    Attack,
    Hit,
}

#[derive(Component)]
pub struct AnimatedModel {
    pub gltf: Handle<Gltf>,
    pub graph: Option<Handle<AnimationGraph>>,
    pub idle: Option<AnimationNodeIndex>,
    pub move_clip: Option<AnimationNodeIndex>,
    pub attack: Option<AnimationNodeIndex>,
    pub hit: Option<AnimationNodeIndex>,
    pub attack_handle: Option<Handle<AnimationClip>>,
    pub attack_window: Option<(f32, f32, f32)>, // (start_s, end_s, speed)
    pub current: Option<AnimState>,
    pub desired: AnimState,
    pub bound: bool,
}

impl AnimatedModel {
    pub fn new(gltf: Handle<Gltf>) -> Self {
        Self {
            gltf,
            graph: None,
            idle: None,
            move_clip: None,
            attack: None,
            hit: None,
            attack_handle: None,
            attack_window: None,
            current: None,
            desired: AnimState::Idle,
            bound: false,
        }
    }
}

fn find_clip(gltf: &Gltf, needles: &[&str]) -> Option<Handle<AnimationClip>> {
    for needle in needles {
        for (name, handle) in &gltf.named_animations {
            if name.to_ascii_lowercase().contains(needle) {
                return Some(handle.clone());
            }
        }
    }
    gltf.animations.first().cloned()
}

/// Bind `AnimationGraph`s to loaded glTF `SceneInstance`s and switch clips based on `desired`.
#[allow(clippy::too_many_arguments)]
pub fn drive_model_animations(
    mut commands: Commands,
    gltfs: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    spawner: Res<SceneSpawner>,
    mut models: Query<(&mut AnimatedModel, &SceneInstance)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    for (mut model, instance) in &mut models {
        if !spawner.instance_is_ready(**instance) {
            continue;
        }
        if model.graph.is_none() {
            let Some(gltf) = gltfs.get(&model.gltf) else {
                continue;
            };
            if gltf.animations.is_empty() {
                model.bound = true;
                continue;
            }
            let mut graph = AnimationGraph::new();
            let idle_clip = find_clip(gltf, &["idle"]);
            let move_clip = find_clip(gltf, &["run", "walk"]);
            let attack_clip = find_clip(gltf, &["slash", "attack", "bite", "box_01", "shot"]);
            let hit_clip = find_clip(gltf, &["hit_to_body", "hit", "flinch"]);

            model.idle = idle_clip.map(|c| graph.add_clip(c, 1.0, graph.root));
            model.move_clip = move_clip.map(|c| graph.add_clip(c, 1.0, graph.root));
            model.attack_handle = attack_clip.clone();
            model.attack = attack_clip.map(|c| graph.add_clip(c, 1.0, graph.root));
            model.hit = hit_clip.map(|c| graph.add_clip(c, 1.0, graph.root));
            model.graph = Some(graphs.add(graph));
        }

        // Compute attack clip window once the AnimationClip asset is loaded.
        if model.attack_window.is_none() {
            if let Some(handle) = &model.attack_handle {
                if let Some(clip) = clips.get(handle) {
                    let dur = clip.duration();
                    // Warrior3's Tripo slash.001 is 6.625s with its active swing in [0.792, 3.792]
                    // (from claude-ue5 SourceArt/jrpg_warrior3/slash.json).
                    if dur > 4.5 {
                        model.attack_window = Some((0.792, 3.792, 4.2));
                    } else {
                        model.attack_window = Some((0.0, dur, 1.0));
                    }
                }
            }
        }

        let Some(graph_handle) = model.graph.clone() else {
            continue;
        };

        let mut anim_entity = None;
        for entity in spawner.iter_instance_entities(**instance) {
            if players.get(entity).is_ok() {
                anim_entity = Some(entity);
                break;
            }
        }
        let Some(entity) = anim_entity else {
            continue;
        };

        if !model.bound {
            commands.entity(entity).insert(graph_handle);
            model.bound = true;
        }

        let Ok(mut player) = players.get_mut(entity) else {
            continue;
        };

        // Let an in-progress attack swing finish its full animation window unless interrupted by a hit!
        if model.current == Some(AnimState::Attack) && model.desired != AnimState::Hit {
            if let Some(attack_node) = model.attack {
                let end_time = model.attack_window.map_or(f32::MAX, |(_, end, _)| end);
                if let Some(active) = player.animation(attack_node) {
                    if !active.is_finished() && active.seek_time() < end_time {
                        continue;
                    }
                }
            }
            // Attack swing completed: if still holding attack, replay cleanly; else return to desired.
            if model.desired == AnimState::Attack {
                model.current = None;
            }
        }

        if model.current != Some(model.desired) {
            let target_node = match model.desired {
                AnimState::Idle => model.idle,
                AnimState::Move => model.move_clip.or(model.idle),
                AnimState::Attack => model.attack.or(model.idle),
                AnimState::Hit => model.hit.or(model.idle),
            };
            if let Some(node) = target_node {
                player.stop_all();
                let active = player.play(node);
                if model.desired == AnimState::Attack {
                    if let Some((start, _, speed)) = model.attack_window {
                        active.seek_to(start);
                        active.set_speed(speed);
                    }
                } else if model.desired == AnimState::Hit {
                    active.set_speed(2.2);
                } else {
                    active.repeat();
                }
                model.current = Some(model.desired);
            }
        }
    }
}

#[derive(Component)]
pub struct AttachWeapon {
    pub bone_name: &'static str,
    pub scene: Handle<Scene>,
    pub transform: Transform,
    pub attached: bool,
}

/// Attach a 3D weapon scene directly to the hero's hand bone once the glTF scene spawns.
pub fn attach_hero_weapon(
    mut commands: Commands,
    spawner: Res<SceneSpawner>,
    mut heroes: Query<(&mut AttachWeapon, &SceneInstance)>,
    names: Query<&Name>,
) {
    for (mut attach, instance) in &mut heroes {
        if attach.attached || !spawner.instance_is_ready(**instance) {
            continue;
        }
        for entity in spawner.iter_instance_entities(**instance) {
            if let Ok(name) = names.get(entity) {
                if name.as_str() == attach.bone_name {
                    let weapon_scene = attach.scene.clone();
                    let weapon_tf = attach.transform;
                    commands.entity(entity).with_children(|parent| {
                        parent.spawn(SceneBundle {
                            scene: weapon_scene,
                            transform: weapon_tf,
                            ..default()
                        });
                    });
                    attach.attached = true;
                    break;
                }
            }
        }
    }
}
