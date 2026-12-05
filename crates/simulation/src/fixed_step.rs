use std::error::Error;
use std::fmt;
use std::time::Duration;

use tbc_generation::Seeds;

use crate::{Action, Game, GameError};

/// An integer-duration scheduler. Elapsed time is accumulated without dropping
/// excess time, and `tick` counts completed fixed-duration intervals.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixedStepClock {
    step: Duration,
    remainder: Duration,
    tick: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixedStepError {
    ZeroStep,
    Overflow,
}

impl fmt::Display for FixedStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroStep => write!(f, "fixed step duration must be greater than zero"),
            Self::Overflow => write!(f, "fixed-step clock overflow"),
        }
    }
}

impl Error for FixedStepError {}

impl FixedStepClock {
    pub fn new(step: Duration) -> Result<Self, FixedStepError> {
        if step.is_zero() {
            return Err(FixedStepError::ZeroStep);
        }
        Ok(Self {
            step,
            remainder: Duration::ZERO,
            tick: 0,
        })
    }

    pub fn step_duration(&self) -> Duration {
        self.step
    }

    pub fn remainder(&self) -> Duration {
        self.remainder
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Add elapsed wall time and return how many fixed intervals completed.
    /// Any sub-step remainder is retained for the next call.
    pub fn advance(&mut self, elapsed: Duration) -> Result<u64, FixedStepError> {
        let total_nanos = self
            .remainder
            .as_nanos()
            .checked_add(elapsed.as_nanos())
            .ok_or(FixedStepError::Overflow)?;
        let step_nanos = self.step.as_nanos();
        let completed = total_nanos / step_nanos;
        let completed = u64::try_from(completed).map_err(|_| FixedStepError::Overflow)?;
        let tick = self
            .tick
            .checked_add(completed)
            .ok_or(FixedStepError::Overflow)?;
        let remainder_nanos = total_nanos % step_nanos;
        let seconds = u64::try_from(remainder_nanos / 1_000_000_000)
            .map_err(|_| FixedStepError::Overflow)?;
        let nanos = (remainder_nanos % 1_000_000_000) as u32;

        self.tick = tick;
        self.remainder = Duration::new(seconds, nanos);
        Ok(completed)
    }
}

/// One input assigned to a one-based fixed tick. A tick may contain at most one
/// action, matching the existing turn-based `Game::step` API.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReplayAction {
    pub tick: u64,
    pub action: Action,
}

/// Ordered player input that can be replayed independently of render-frame
/// timing. Gaps between actions are simulation ticks without a game turn.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Replay {
    actions: Vec<ReplayAction>,
}

impl Replay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record an action at a strictly increasing, one-based tick.
    pub fn record(&mut self, tick: u64, action: Action) -> Result<(), ReplayError> {
        if tick == 0 {
            return Err(ReplayError::TickZero);
        }
        if let Some(previous) = self.actions.last() {
            if tick <= previous.tick {
                return Err(ReplayError::NonIncreasingTick {
                    previous: previous.tick,
                    next: tick,
                });
            }
        }
        self.actions.push(ReplayAction { tick, action });
        Ok(())
    }

    pub fn actions(&self) -> &[ReplayAction] {
        &self.actions
    }

    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdvanceReport {
    pub tick: u64,
    pub ticks_advanced: u64,
    pub actions_applied: u64,
}

#[derive(Debug)]
pub enum ReplayError {
    TickZero,
    NonIncreasingTick { previous: u64, next: u64 },
    Clock(FixedStepError),
    Game(GameError),
    Halted,
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TickZero => write!(f, "replay action ticks start at one"),
            Self::NonIncreasingTick { previous, next } => write!(
                f,
                "replay ticks must increase strictly (previous {previous}, next {next})"
            ),
            Self::Clock(error) => write!(f, "fixed-step clock error: {error}"),
            Self::Game(error) => write!(f, "replay action failed: {error}"),
            Self::Halted => write!(f, "replay runner is halted after a game error"),
        }
    }
}

impl Error for ReplayError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Clock(error) => Some(error),
            Self::Game(error) => Some(error),
            _ => None,
        }
    }
}

impl From<FixedStepError> for ReplayError {
    fn from(error: FixedStepError) -> Self {
        Self::Clock(error)
    }
}

/// Drives the existing turn-based simulation from fixed-tick replay events.
/// Empty ticks only advance the scheduler; they do not invent a game action.
pub struct ReplayRunner {
    clock: FixedStepClock,
    replay: Replay,
    cursor: usize,
    game: Game,
    halted: bool,
}

impl ReplayRunner {
    pub fn new(seeds: Seeds, step: Duration, replay: Replay) -> Result<Self, ReplayError> {
        Ok(Self {
            clock: FixedStepClock::new(step)?,
            replay,
            cursor: 0,
            game: Game::new(seeds),
            halted: false,
        })
    }

    /// Advance the clock and apply recorded actions whose ticks are now due.
    /// A simulation error halts the runner; its clock may already have advanced
    /// through the supplied elapsed duration.
    pub fn advance(&mut self, elapsed: Duration) -> Result<AdvanceReport, ReplayError> {
        if self.halted {
            return Err(ReplayError::Halted);
        }
        let ticks_advanced = self.clock.advance(elapsed)?;
        let mut actions_applied = 0;
        while let Some(recorded) = self.replay.actions.get(self.cursor).copied() {
            if recorded.tick > self.clock.tick() {
                break;
            }
            if let Err(error) = self.game.step(recorded.action) {
                self.halted = true;
                return Err(ReplayError::Game(error));
            }
            self.cursor += 1;
            actions_applied += 1;
        }
        Ok(AdvanceReport {
            tick: self.clock.tick(),
            ticks_advanced,
            actions_applied,
        })
    }

    pub fn tick(&self) -> u64 {
        self.clock.tick()
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn is_complete(&self) -> bool {
        self.cursor == self.replay.actions.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_retains_remainder_and_uses_exact_boundaries() {
        let mut clock = FixedStepClock::new(Duration::from_millis(10)).unwrap();
        assert_eq!(clock.advance(Duration::from_millis(9)).unwrap(), 0);
        assert_eq!(clock.tick(), 0);
        assert_eq!(clock.remainder(), Duration::from_millis(9));
        assert_eq!(clock.advance(Duration::from_millis(1)).unwrap(), 1);
        assert_eq!(clock.tick(), 1);
        assert_eq!(clock.remainder(), Duration::ZERO);
        assert_eq!(clock.advance(Duration::from_millis(25)).unwrap(), 2);
        assert_eq!(clock.tick(), 3);
        assert_eq!(clock.remainder(), Duration::from_millis(5));
    }

    #[test]
    fn clock_rejects_zero_duration_and_tick_overflow() {
        assert_eq!(
            FixedStepClock::new(Duration::ZERO).unwrap_err(),
            FixedStepError::ZeroStep
        );
        let mut clock = FixedStepClock {
            step: Duration::from_nanos(1),
            remainder: Duration::ZERO,
            tick: u64::MAX,
        };
        assert_eq!(
            clock.advance(Duration::from_nanos(1)).unwrap_err(),
            FixedStepError::Overflow
        );
        assert_eq!(clock.tick(), u64::MAX);
    }

    #[test]
    fn replay_rejects_zero_and_non_increasing_ticks() {
        let mut replay = Replay::new();
        assert!(matches!(
            replay.record(0, Action::Wait),
            Err(ReplayError::TickZero)
        ));
        replay.record(2, Action::Wait).unwrap();
        assert!(matches!(
            replay.record(2, Action::Attack),
            Err(ReplayError::NonIncreasingTick { .. })
        ));
        assert!(matches!(
            replay.record(1, Action::Attack),
            Err(ReplayError::NonIncreasingTick { .. })
        ));
        assert_eq!(replay.actions().len(), 1);
    }
}
