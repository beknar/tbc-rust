use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Instant;

use bevy::render::view::screenshot::ScreenshotManager;
use bevy::window::PrimaryWindow;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Start,
    ApproachEnemy,
    Fight,
    ApproachLoot,
    ApproachPortal,
    Cross,
    Return,
    Restart,
    CheckRestart,
    Done,
}

#[derive(Resource)]
pub(super) struct RouteSmoke {
    stage: Stage,
    portal: Option<Point>,
    path: Vec<Point>,
    goal: Option<Point>,
    screenshot: Option<Arc<Capture>>,
    captures: Vec<u64>,
    started: Instant,
}

impl Default for RouteSmoke {
    fn default() -> Self {
        Self {
            stage: Stage::Start,
            portal: None,
            path: Vec::new(),
            goal: None,
            screenshot: None,
            captures: Vec::new(),
            started: Instant::now(),
        }
    }
}

#[derive(Default)]
struct Capture {
    status: AtomicU8,
    hash: AtomicU64,
}

fn tile_at(point: SimVec2) -> Point {
    Point {
        x: (point.x / TILE_SIZE_CM) as usize,
        y: (point.y / TILE_SIZE_CM) as usize,
    }
}

fn walk(
    route: &mut RouteSmoke,
    game: &RealtimeGame,
    goal: Point,
) -> Result<Option<KeyCode>, String> {
    if route.goal != Some(goal) {
        route.path = game
            .section()
            .shortest_path(tile_at(game.player()), goal)
            .map_err(|error| error.to_string())?
            .ok_or("route goal unreachable")?
            .into_iter()
            .skip(1)
            .collect();
        route.goal = Some(goal);
    }
    let target_tile = route.path.first().copied().unwrap_or(goal);
    let target = SimVec2::new(
        (target_tile.x as f64 + 0.5) * TILE_SIZE_CM,
        (target_tile.y as f64 + 0.5) * TILE_SIZE_CM,
    );
    let player = game.player();
    let dx = target.x - player.x;
    let dy = target.y - player.y;
    if dx.abs() < 12.0 && dy.abs() < 12.0 {
        if !route.path.is_empty() {
            route.path.remove(0);
            return walk(route, game, goal);
        }
        return Ok(None);
    }
    Ok(Some(if dx.abs() >= 12.0 {
        if dx > 0.0 {
            KeyCode::KeyD
        } else {
            KeyCode::KeyA
        }
    } else if dy > 0.0 {
        KeyCode::KeyW
    } else {
        KeyCode::KeyS
    }))
}

fn outward(portal: Point) -> Result<(KeyCode, KeyCode), String> {
    let last = SECTION_TILES - 1;
    if portal.x == 0 {
        Ok((KeyCode::KeyA, KeyCode::KeyD))
    } else if portal.x == last {
        Ok((KeyCode::KeyD, KeyCode::KeyA))
    } else if portal.y == 0 {
        Ok((KeyCode::KeyS, KeyCode::KeyW))
    } else if portal.y == last {
        Ok((KeyCode::KeyW, KeyCode::KeyS))
    } else {
        Err("route portal is not on an edge".into())
    }
}

fn capture(
    route: &mut RouteSmoke,
    screenshots: &mut ScreenshotManager,
    window: Entity,
) -> Result<(), String> {
    let result = Arc::new(Capture::default());
    let callback = Arc::clone(&result);
    screenshots
        .take_screenshot(window, move |image| {
            let valid = image.texture_descriptor.size.width > 0
                && image.texture_descriptor.size.height > 0
                && image
                    .data
                    .chunks_exact(4)
                    .any(|pixel| pixel[..3] != image.data[..3]);
            if valid {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                image.data.hash(&mut hasher);
                callback.hash.store(hasher.finish(), Ordering::Relaxed);
            }
            callback
                .status
                .store(if valid { 1 } else { 2 }, Ordering::Release);
        })
        .map_err(|error| error.to_string())?;
    route.screenshot = Some(result);
    Ok(())
}

pub(super) fn drive_route(
    mut route: ResMut<RouteSmoke>,
    session: Res<Session>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    (floor, rig, window): (
        Res<DungeonAssets>,
        Res<CameraRig>,
        Query<Entity, With<PrimaryWindow>>,
    ),
    camera: Query<&Transform, With<FollowCamera>>,
    mut screenshots: ResMut<ScreenshotManager>,
    mut exit: EventWriter<AppExit>,
) {
    keys.reset_all();
    let result = (|| -> Result<Option<KeyCode>, String> {
        if route.started.elapsed().as_secs() > 300 {
            return Err("rendered route timed out".into());
        }
        if let Some(error) = &session.error {
            return Err(error.clone());
        }
        if let Some(capture) = &route.screenshot {
            match capture.status.load(Ordering::Acquire) {
                0 => return Ok(None),
                1 => {
                    let hash = capture.hash.load(Ordering::Relaxed);
                    route.captures.push(hash);
                    route.screenshot = None;
                }
                _ => return Err("rendered screenshot is blank or invalid".into()),
            }
        }
        let world = session.world.as_ref().ok_or("world mode not active")?;
        let game = world.current();
        if game.status() != Status::Playing {
            return Err("player did not survive route".into());
        }
        match route.stage {
            Stage::Start => {
                if route.started.elapsed().as_secs() < 5 {
                    return Ok(None);
                }
                let window = window.get_single().map_err(|error| error.to_string())?;
                capture(&mut route, &mut screenshots, window)?;
                info!("rendered route: starting encounter");
                route.stage = Stage::ApproachEnemy;
            }
            Stage::ApproachEnemy => {
                let enemy = game.enemy().ok_or("enemy missing before combat")?;
                let player = game.player();
                if (enemy.x - player.x).hypot(enemy.y - player.y) <= 220.0 {
                    route.stage = Stage::Fight;
                } else {
                    return walk(&mut route, game, tile_at(enemy));
                }
            }
            Stage::Fight => {
                if game.enemy().is_some() {
                    return Ok(Some(KeyCode::Space));
                }
                if game.loot().is_none() {
                    return Err("combat did not leave visible loot".into());
                }
                let window = window.get_single().map_err(|error| error.to_string())?;
                capture(&mut route, &mut screenshots, window)?;
                info!("rendered route: enemy defeated");
                route.stage = Stage::ApproachLoot;
                route.goal = None;
            }
            Stage::ApproachLoot => {
                if game.loot_collected() == 1 {
                    let portal = game.section().portals[0];
                    route.portal = Some(portal);
                    route.goal = None;
                    route.stage = Stage::ApproachPortal;
                } else {
                    return walk(
                        &mut route,
                        game,
                        tile_at(game.loot().ok_or("loot missing")?),
                    );
                }
            }
            Stage::ApproachPortal => {
                let portal = route.portal.ok_or("portal missing")?;
                if let Some(key) = walk(&mut route, game, portal)? {
                    return Ok(Some(key));
                }
                route.stage = Stage::Cross;
            }
            Stage::Cross => {
                if world.coord() == (0, 0) {
                    return Ok(Some(outward(route.portal.ok_or("portal missing")?)?.0));
                }
                if floor.coord != world.coord()
                    || *camera.get_single().map_err(|error| error.to_string())?
                        != camera_transform(game.player(), *rig, Some(game.section()))
                {
                    return Err("rendered floor or camera did not follow transition".into());
                }
                let window = window.get_single().map_err(|error| error.to_string())?;
                capture(&mut route, &mut screenshots, window)?;
                info!("rendered route: crossed portal");
                route.stage = Stage::Return;
            }
            Stage::Return => {
                if world.coord() != (0, 0) {
                    return Ok(Some(outward(route.portal.ok_or("portal missing")?)?.1));
                }
                if game.loot_collected() != 1 || game.enemy().is_some() {
                    return Err("combat state was not preserved on return".into());
                }
                route.stage = Stage::Restart;
                info!("rendered route: returned to starting section");
            }
            Stage::Restart => {
                route.stage = Stage::CheckRestart;
                return Ok(Some(KeyCode::KeyR));
            }
            Stage::CheckRestart => {
                if world.coord() != (0, 0)
                    || game.tick() != 0
                    || game.loot_collected() != 0
                    || game.enemy().is_none()
                {
                    return Err("restart did not restore the world".into());
                }
                let window = window.get_single().map_err(|error| error.to_string())?;
                capture(&mut route, &mut screenshots, window)?;
                info!("rendered route: restarted");
                route.stage = Stage::Done;
            }
            Stage::Done => {
                if route.captures.len() != 4
                    || route.captures[0] == route.captures[1]
                    || route.captures[1] == route.captures[2]
                {
                    return Err("route screenshots are missing or unchanged".into());
                }
                info!(
                    "rendered combat route completed with {} nonblank captures",
                    route.captures.len()
                );
                exit.send(AppExit::Success);
            }
        }
        Ok(None)
    })();
    match result {
        Ok(Some(key)) => keys.press(key),
        Ok(None) => {}
        Err(error) => {
            error!("rendered combat route failed: {error}");
            exit.send(AppExit::error());
        }
    }
}
