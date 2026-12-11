use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::texture::ImageSampler;
use tbc_generation::{Point, Section, BLOCK_TILES, SECTION_TILES};
use tbc_simulation::movement::Vec2 as SimVec2;
use tbc_simulation::realtime::TILE_SIZE_CM;

use crate::Session;

/// Local minimap span: 2x2 room blocks (4 rooms maximum = 24x24 tiles) centered on the player.
pub const LOCAL_WINDOW_TILES: usize = BLOCK_TILES * 2;
const HALF_WINDOW: isize = (LOCAL_WINDOW_TILES / 2) as isize;

/// Distance in centimetres within which a live monster is revealed on the minimap
/// (2 room blocks = 24 tiles = 7200 cm).
pub const MONSTER_REVEAL_DISTANCE_CM: f64 = 7200.0;

const COMPACT_SIZE_PX: f32 = 196.0;
const EXPANDED_SIZE_PX: f32 = 360.0;

const COLOR_VOID: [u8; 4] = [14, 16, 22, 225];
const COLOR_FLOOR: [u8; 4] = [74, 78, 90, 245];
const COLOR_PORTAL: [u8; 4] = [60, 200, 255, 255];
const COLOR_LOOT: [u8; 4] = [255, 215, 40, 255];
const COLOR_MONSTER: [u8; 4] = [255, 55, 55, 255];
const COLOR_PLAYER: [u8; 4] = [255, 255, 255, 255];
const COLOR_FACING: [u8; 4] = [90, 245, 255, 255];

#[derive(Resource)]
pub struct MinimapState {
    pub image: Handle<Image>,
    pub expanded: bool,
}

#[derive(Component)]
pub struct MinimapFrame;

fn tile_of(pos: SimVec2) -> Point {
    Point {
        x: ((pos.x / TILE_SIZE_CM).floor() as isize).clamp(0, (SECTION_TILES - 1) as isize)
            as usize,
        y: ((pos.y / TILE_SIZE_CM).floor() as isize).clamp(0, (SECTION_TILES - 1) as isize)
            as usize,
    }
}

fn set_local_pixel(buf: &mut [u8], lx: usize, ly: usize, rgba: [u8; 4]) {
    if lx >= LOCAL_WINDOW_TILES || ly >= LOCAL_WINDOW_TILES {
        return;
    }
    // North (higher ly) is at the top of the image (row 0).
    let row = LOCAL_WINDOW_TILES - 1 - ly;
    let idx = (row * LOCAL_WINDOW_TILES + lx) * 4;
    buf[idx..idx + 4].copy_from_slice(&rgba);
}

fn world_tile_to_local(tile: Point, min_x: isize, min_y: isize) -> Option<(usize, usize)> {
    let lx = tile.x as isize - min_x;
    let ly = tile.y as isize - min_y;
    if lx >= 0
        && ly >= 0
        && (lx as usize) < LOCAL_WINDOW_TILES
        && (ly as usize) < LOCAL_WINDOW_TILES
    {
        Some((lx as usize, ly as usize))
    } else {
        None
    }
}

/// Render a player-centered 24x24 tile (max 2x2 = 4 rooms) RGBA8 minimap buffer.
/// Monsters are shown only when within `MONSTER_REVEAL_DISTANCE_CM` and inside the local window.
pub fn render_minimap_pixels(
    buf: &mut [u8],
    section: &Section,
    player: SimVec2,
    facing: SimVec2,
    enemy: Option<SimVec2>,
    loot: Option<SimVec2>,
) {
    debug_assert_eq!(buf.len(), LOCAL_WINDOW_TILES * LOCAL_WINDOW_TILES * 4);
    let player_tile = tile_of(player);
    let min_x = player_tile.x as isize - HALF_WINDOW;
    let min_y = player_tile.y as isize - HALF_WINDOW;

    for ly in 0..LOCAL_WINDOW_TILES {
        let wy = min_y + ly as isize;
        for lx in 0..LOCAL_WINDOW_TILES {
            let wx = min_x + lx as isize;
            let walkable = wx >= 0
                && wy >= 0
                && (wx as usize) < SECTION_TILES
                && (wy as usize) < SECTION_TILES
                && section.is_walkable(Point {
                    x: wx as usize,
                    y: wy as usize,
                });
            let color = if walkable { COLOR_FLOOR } else { COLOR_VOID };
            set_local_pixel(buf, lx, ly, color);
        }
    }

    for &portal in &section.portals {
        if let Some((lx, ly)) = world_tile_to_local(portal, min_x, min_y) {
            set_local_pixel(buf, lx, ly, COLOR_PORTAL);
        }
    }

    if let Some(loot_pos) = loot {
        if let Some((lx, ly)) = world_tile_to_local(tile_of(loot_pos), min_x, min_y) {
            set_local_pixel(buf, lx, ly, COLOR_LOOT);
        }
    }

    if let Some(enemy_pos) = enemy {
        let dist = (enemy_pos.x - player.x).hypot(enemy_pos.y - player.y);
        if dist <= MONSTER_REVEAL_DISTANCE_CM {
            if let Some((lx, ly)) = world_tile_to_local(tile_of(enemy_pos), min_x, min_y) {
                set_local_pixel(buf, lx, ly, COLOR_MONSTER);
            }
        }
    }

    // Player sits at the center of the local minimap window.
    let cx = HALF_WINDOW as usize;
    let cy = HALF_WINDOW as usize;
    set_local_pixel(buf, cx, cy, COLOR_PLAYER);

    let len = facing.x.hypot(facing.y);
    if len > 1e-4 {
        let fx = (cx as f64 + (facing.x / len)).round() as isize;
        let fy = (cy as f64 + (facing.y / len)).round() as isize;
        if fx >= 0
            && fy >= 0
            && (fx as usize) < LOCAL_WINDOW_TILES
            && (fy as usize) < LOCAL_WINDOW_TILES
        {
            set_local_pixel(buf, fx as usize, fy as usize, COLOR_FACING);
        }
    }
}

pub fn setup_minimap(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut image = Image::new_fill(
        Extent3d {
            width: LOCAL_WINDOW_TILES as u32,
            height: LOCAL_WINDOW_TILES as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &COLOR_VOID,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    let handle = images.add(image);

    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    right: Val::Px(12.0),
                    top: Val::Px(12.0),
                    width: Val::Px(COMPACT_SIZE_PX + 8.0),
                    height: Val::Px(COMPACT_SIZE_PX + 8.0),
                    padding: UiRect::all(Val::Px(4.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: BackgroundColor(Color::srgba(0.04, 0.05, 0.08, 0.85)),
                border_color: BorderColor(Color::srgba(0.45, 0.52, 0.65, 0.9)),
                ..default()
            },
            MinimapFrame,
        ))
        .with_children(|parent| {
            parent.spawn(ImageBundle {
                style: Style {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                image: UiImage::new(handle.clone()),
                ..default()
            });
        });

    commands.insert_resource(MinimapState {
        image: handle,
        expanded: false,
    });
}

pub fn update_minimap(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Option<Res<Gamepads>>,
    gamepad_buttons: Option<Res<ButtonInput<GamepadButton>>>,
    session: Res<Session>,
    state: Option<ResMut<MinimapState>>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut frames: Query<&mut Style, With<MinimapFrame>>,
) {
    let (Some(mut state), Some(images)) = (state, images.as_deref_mut()) else {
        return;
    };
    let pad_toggle = gamepads
        .as_deref()
        .zip(gamepad_buttons.as_deref())
        .is_some_and(|(pads, buttons)| {
            pads.iter().any(|pad| {
                buttons.just_pressed(GamepadButton::new(pad, GamepadButtonType::North))
                    || buttons.just_pressed(GamepadButton::new(pad, GamepadButtonType::Select))
            })
        });
    if keys.just_pressed(KeyCode::KeyM) || pad_toggle {
        state.expanded = !state.expanded;
        let size = if state.expanded {
            EXPANDED_SIZE_PX + 8.0
        } else {
            COMPACT_SIZE_PX + 8.0
        };
        if let Ok(mut style) = frames.get_single_mut() {
            style.width = Val::Px(size);
            style.height = Val::Px(size);
        }
    }
    let Some(image) = images.get_mut(&state.image) else {
        return;
    };
    let game = session.current();
    render_minimap_pixels(
        &mut image.data,
        game.section(),
        game.player(),
        game.facing(),
        game.enemy(),
        game.loot(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbc_generation::{generate, Seeds};

    fn local_pixel(buf: &[u8], lx: usize, ly: usize) -> [u8; 4] {
        let row = LOCAL_WINDOW_TILES - 1 - ly;
        let idx = (row * LOCAL_WINDOW_TILES + lx) * 4;
        [buf[idx], buf[idx + 1], buf[idx + 2], buf[idx + 3]]
    }

    #[test]
    fn reveals_monster_only_when_inside_local_four_room_window() {
        let section = generate(
            Seeds {
                start: 20261011,
                session: 13422,
            },
            (0, 0),
        );
        let player = SimVec2::new(42.5 * TILE_SIZE_CM, 42.5 * TILE_SIZE_CM);
        let facing = SimVec2::new(0.0, 1.0);
        let far_enemy = SimVec2::new(5.5 * TILE_SIZE_CM, 5.5 * TILE_SIZE_CM);
        let near_enemy = SimVec2::new(50.5 * TILE_SIZE_CM, 42.5 * TILE_SIZE_CM);

        let mut buf = vec![0u8; LOCAL_WINDOW_TILES * LOCAL_WINDOW_TILES * 4];
        render_minimap_pixels(&mut buf, &section, player, facing, Some(far_enemy), None);
        assert_eq!(
            local_pixel(&buf, HALF_WINDOW as usize, HALF_WINDOW as usize),
            COLOR_PLAYER
        );
        assert!(
            !buf.chunks_exact(4).any(|px| px == COLOR_MONSTER),
            "far monster outside the 4-room local window must not appear"
        );

        render_minimap_pixels(&mut buf, &section, player, facing, Some(near_enemy), None);
        assert_eq!(
            local_pixel(&buf, (HALF_WINDOW + 8) as usize, HALF_WINDOW as usize),
            COLOR_MONSTER,
            "nearby monster inside the local 4-room window must appear"
        );
    }
}
