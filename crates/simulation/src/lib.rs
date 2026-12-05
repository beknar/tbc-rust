//! Engine-independent prototype gameplay and standalone movement and combat rules.

pub mod combat;
pub mod enemy;
mod fixed_step;
pub mod inventory;
pub mod loot;
pub mod melee;
pub mod movement;
pub mod realtime;
pub mod section_movement;

pub use fixed_step::{
    AdvanceReport, FixedStepClock, FixedStepError, Replay, ReplayAction, ReplayError, ReplayRunner,
};

use std::error::Error;
use std::fmt;
use tbc_generation::{generate, PathError, Point, Section, Seeds, SECTION_TILES};

const PLAYER_HEALTH: u32 = 100;
const ENEMY_HEALTH: u32 = 30;
const PLAYER_DAMAGE: u32 = 10;
const ENEMY_DAMAGE: u32 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    North,
    South,
    East,
    West,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Move(Direction),
    Attack,
    Wait,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Playing,
    Dead,
    Won,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Enemy {
    pub position: Point,
    pub health: u32,
}

/// Read-only game state; positions are section-local tile coordinates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Game {
    section: Section,
    player: Point,
    health: u32,
    enemy: Option<Enemy>,
    loot: Option<Point>,
    status: Status,
    turns: u32,
}

#[derive(Debug)]
pub enum GameError {
    Finished,
    Navigation(PathError),
    EnemyUnreachable,
    LootUnavailable,
    LootUnreachable,
    DemoLimit,
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Finished => write!(f, "game is finished; restart to play again"),
            Self::Navigation(error) => write!(f, "navigation error: {error}"),
            Self::EnemyUnreachable => write!(f, "enemy cannot reach the player"),
            Self::LootUnavailable => write!(f, "defeated enemy has no loot"),
            Self::LootUnreachable => write!(f, "loot cannot be reached"),
            Self::DemoLimit => write!(f, "scripted encounter exceeded its turn limit"),
        }
    }
}

impl Error for GameError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Navigation(error) => Some(error),
            _ => None,
        }
    }
}

impl From<PathError> for GameError {
    fn from(error: PathError) -> Self {
        Self::Navigation(error)
    }
}

fn adjacent(a: Point, b: Point) -> bool {
    a.x.abs_diff(b.x) + a.y.abs_diff(b.y) == 1
}

fn next_tile(point: Point, direction: Direction) -> Option<Point> {
    match direction {
        Direction::North => point.y.checked_add(1).map(|y| Point { y, ..point }),
        Direction::South => point.y.checked_sub(1).map(|y| Point { y, ..point }),
        Direction::East => point.x.checked_add(1).map(|x| Point { x, ..point }),
        Direction::West => point.x.checked_sub(1).map(|x| Point { x, ..point }),
    }
}

impl Game {
    /// Create a reproducible encounter. Numbers and placement are placeholders.
    pub fn new(seeds: Seeds) -> Self {
        let section = generate(seeds, (0, 0));
        let player = section.rooms[24].lane;
        let enemy = Enemy {
            position: section.rooms[25].lane,
            health: ENEMY_HEALTH,
        };
        Self {
            section,
            player,
            health: PLAYER_HEALTH,
            enemy: Some(enemy),
            loot: None,
            status: Status::Playing,
            turns: 0,
        }
    }

    pub fn section(&self) -> &Section {
        &self.section
    }
    pub fn player(&self) -> Point {
        self.player
    }
    pub fn health(&self) -> u32 {
        self.health
    }
    pub fn enemy(&self) -> Option<Enemy> {
        self.enemy
    }
    pub fn loot(&self) -> Option<Point> {
        self.loot
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn turns(&self) -> u32 {
        self.turns
    }

    /// Advance exactly one turn. Blocked movement and missed attacks consume a turn.
    ///
    /// A living adjacent enemy attacks after the player's action; otherwise it
    /// moves one tile toward the player. Collecting its loot wins the encounter.
    pub fn step(&mut self, action: Action) -> Result<(), GameError> {
        if self.status != Status::Playing {
            return Err(GameError::Finished);
        }
        match action {
            Action::Move(direction) => {
                if let Some(next) = next_tile(self.player, direction) {
                    if self.section.is_walkable(next)
                        && self.enemy.map(|enemy| enemy.position) != Some(next)
                    {
                        self.player = next;
                    }
                }
                if self.loot == Some(self.player) {
                    self.loot = None;
                    self.status = Status::Won;
                }
            }
            Action::Attack => {
                if let Some(enemy) = &mut self.enemy {
                    if adjacent(self.player, enemy.position) {
                        enemy.health = enemy.health.saturating_sub(PLAYER_DAMAGE);
                        if enemy.health == 0 {
                            self.loot = Some(enemy.position);
                            self.enemy = None;
                        }
                    }
                }
            }
            Action::Wait => {}
        }
        self.turns += 1;
        if let Some(enemy) = &mut self.enemy {
            if adjacent(self.player, enemy.position) {
                self.health = self.health.saturating_sub(ENEMY_DAMAGE);
                if self.health == 0 {
                    self.status = Status::Dead;
                }
            } else {
                let path = self
                    .section
                    .shortest_path(enemy.position, self.player)?
                    .ok_or(GameError::EnemyUnreachable)?;
                enemy.position = path[1];
            }
        }
        Ok(())
    }
}

/// Run a deterministic encounter without a renderer or input device.
pub fn scripted_encounter(seeds: Seeds) -> Result<Game, GameError> {
    let mut game = Game::new(seeds);
    for _ in 0..SECTION_TILES * SECTION_TILES {
        if game.status() != Status::Playing {
            return Ok(game);
        }
        let action = if let Some(enemy) = game.enemy() {
            if adjacent(game.player(), enemy.position) {
                Action::Attack
            } else {
                Action::Wait
            }
        } else {
            let loot = game.loot().ok_or(GameError::LootUnavailable)?;
            let route = game
                .section()
                .shortest_path(game.player(), loot)?
                .ok_or(GameError::LootUnreachable)?;
            let next = route[1];
            let player = game.player();
            Action::Move(if next.x > player.x {
                Direction::East
            } else if next.x < player.x {
                Direction::West
            } else if next.y > player.y {
                Direction::North
            } else {
                Direction::South
            })
        };
        game.step(action)?;
        if game.status() != Status::Playing {
            return Ok(game);
        }
    }
    Err(GameError::DemoLimit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeds() -> Seeds {
        Seeds {
            start: 20261011,
            session: 13422,
        }
    }

    #[test]
    fn scripted_fight_and_loot_are_repeatable() {
        let game = scripted_encounter(seeds()).unwrap();
        assert_eq!(game, scripted_encounter(seeds()).unwrap());
        assert_eq!(game.status(), Status::Won);
        assert!(game.health() > 0);
        assert_eq!(game.enemy(), None);
        assert_eq!(game.loot(), None);
    }

    #[test]
    fn enemy_kills_player_and_finished_game_rejects_input() {
        let mut game = Game::new(seeds());
        for _ in 0..SECTION_TILES * SECTION_TILES {
            if game.status() != Status::Playing {
                break;
            }
            game.step(Action::Wait).unwrap();
        }
        assert_eq!(game.status(), Status::Dead);
        assert_eq!(game.health(), 0);
        assert!(matches!(
            game.step(Action::Attack),
            Err(GameError::Finished)
        ));
    }

    #[test]
    fn solid_tiles_and_enemy_block_player() {
        let mut game = Game::new(seeds());
        let room = &game.section.rooms[24];
        game.player = room.min;
        let before = game.player;
        let direction = Direction::West;
        assert!(!game
            .section
            .is_walkable(next_tile(before, direction).unwrap()));
        game.step(Action::Move(direction)).unwrap();
        assert_eq!(game.player, before);

        let mut game = Game::new(seeds());
        game.enemy.as_mut().unwrap().position = next_tile(game.player, Direction::East).unwrap();
        let before = game.player;
        game.step(Action::Move(Direction::East)).unwrap();
        assert_eq!(game.player, before);
        assert_eq!(game.health(), PLAYER_HEALTH - ENEMY_DAMAGE);
    }

    #[test]
    fn melee_consumes_health_before_loot_is_collected() {
        let mut game = Game::new(seeds());
        let target = next_tile(game.player, Direction::East).unwrap();
        game.enemy.as_mut().unwrap().position = target;
        game.step(Action::Attack).unwrap();
        assert_eq!(game.enemy().unwrap().health, 20);
        assert_eq!(game.health(), 92);
        game.step(Action::Attack).unwrap();
        game.step(Action::Attack).unwrap();
        assert_eq!(game.enemy(), None);
        assert_eq!(game.loot(), Some(target));
        assert_eq!(game.health(), 84);
        game.step(Action::Move(Direction::East)).unwrap();
        assert_eq!(game.status(), Status::Won);
        assert!(matches!(game.step(Action::Wait), Err(GameError::Finished)));
    }
}
