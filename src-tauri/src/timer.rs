//! Countdown timer driven by Tauri's async (tokio) runtime.
//!
//! The timer state lives in a [`watch`] channel and is mutated synchronously by
//! [`Timer`] methods, so `is_running()` is always consistent right after a call and
//! no method ever blocks on the background task.
//!
//! A single async task observes the state and invokes the callback:
//! - while paused it is parked on `changed()` and never wakes up;
//! - while running it sleeps exactly until the next `tick` boundary of the remaining
//!   time (e.g. the moment the displayed second changes), instead of polling.
//!
//! Remaining time is computed from a wall-clock deadline (`SystemTime`), so time spent
//! with the machine asleep is counted, matching the behaviour of the previous
//! `ticking-timer` based implementation.

use std::time::{Duration, SystemTime};

use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
  Paused { remaining: Duration },
  Running { deadline: SystemTime },
}

impl Phase {
  fn remaining(&self) -> Duration {
    match *self {
      Phase::Paused { remaining } => remaining,
      Phase::Running { deadline } => remaining_until(deadline),
    }
  }
}

fn remaining_until(deadline: SystemTime) -> Duration {
  deadline
    .duration_since(SystemTime::now())
    .unwrap_or(Duration::ZERO)
}

pub struct Timer {
  phase: watch::Sender<Phase>,
}

impl Timer {
  /// Creates a paused timer with zero remaining time and spawns its task on
  /// Tauri's async runtime.
  ///
  /// `callback` receives the remaining duration every time it crosses a multiple of
  /// `tick`, once when the timer is resumed, and exactly once with
  /// [`Duration::ZERO`] when the countdown ends.
  pub fn new<F>(tick: Duration, callback: F) -> Self
  where
    F: Fn(Duration) + Send + Sync + 'static,
  {
    assert!(!tick.is_zero(), "tick must be non-zero");

    let (phase, receiver) = watch::channel(Phase::Paused {
      remaining: Duration::ZERO,
    });
    tauri::async_runtime::spawn(run(receiver, tick, callback));

    Timer { phase }
  }

  pub fn is_running(&self) -> bool {
    match *self.phase.borrow() {
      Phase::Running { deadline } => !remaining_until(deadline).is_zero(),
      Phase::Paused { .. } => false,
    }
  }

  /// Whether the countdown has reached zero and the timer was not reset since then.
  pub fn is_ended(&self) -> bool {
    match *self.phase.borrow() {
      Phase::Running { deadline } => remaining_until(deadline).is_zero(),
      Phase::Paused { .. } => false,
    }
  }

  pub fn remaining(&self) -> Duration {
    self.phase.borrow().remaining()
  }

  /// Pauses the timer. Does nothing if it is already paused.
  pub fn pause(&self) {
    self.phase.send_if_modified(|phase| match *phase {
      Phase::Running { deadline } => {
        *phase = Phase::Paused {
          remaining: remaining_until(deadline),
        };
        true
      }
      Phase::Paused { .. } => false,
    });
  }

  /// Resumes the timer. Does nothing if it is already running or has no time left.
  pub fn resume(&self) {
    self.phase.send_if_modified(|phase| match *phase {
      Phase::Paused { remaining } if !remaining.is_zero() => {
        *phase = Phase::Running {
          deadline: SystemTime::now() + remaining,
        };
        true
      }
      _ => false,
    });
  }

  /// Switches between running and paused.
  pub fn toggle(&self) {
    if self.is_running() {
      self.pause();
    } else {
      self.resume();
    }
  }

  /// Pauses the timer and sets the remaining time to `duration`.
  pub fn reset(&self, duration: Duration) {
    self.phase.send_replace(Phase::Paused {
      remaining: duration,
    });
  }
}

async fn run<F>(mut phase: watch::Receiver<Phase>, tick: Duration, callback: F)
where
  F: Fn(Duration),
{
  let tick_nanos = tick.as_nanos();
  // (deadline, tick index, ended) of the last callback, to avoid duplicate
  // emissions when woken by an unrelated change or a slightly early timer.
  let mut last_emitted: Option<(SystemTime, u128, bool)> = None;

  loop {
    let current = *phase.borrow_and_update();

    let sleep_for = match current {
      Phase::Paused { .. } => None,
      Phase::Running { deadline } => {
        let remaining = remaining_until(deadline);
        let key = (
          deadline,
          remaining.as_nanos() / tick_nanos,
          remaining.is_zero(),
        );

        if last_emitted != Some(key) {
          last_emitted = Some(key);
          callback(remaining);
        }

        if remaining.is_zero() {
          None
        } else {
          // Time until the remaining duration drops to the previous tick multiple.
          let until_boundary = (remaining.as_nanos() % tick_nanos) as u64;
          Some(if until_boundary == 0 {
            tick
          } else {
            Duration::from_nanos(until_boundary)
          })
        }
      }
    };

    let changed = match sleep_for {
      None => phase.changed().await,
      Some(duration) => tokio::select! {
        changed = phase.changed() => changed,
        _ = tokio::time::sleep(duration) => Ok(()),
      },
    };

    // Sender dropped: the timer is gone, stop the task.
    if changed.is_err() {
      return;
    }
  }
}

#[cfg(test)]
mod tests {
  use std::{
    sync::{Arc, Mutex},
    thread::sleep,
  };

  use super::*;

  const TICK: Duration = Duration::from_millis(50);

  fn recording_timer() -> (Timer, Arc<Mutex<Vec<Duration>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let timer = Timer::new(TICK, {
      let calls = calls.clone();
      move |remaining| calls.lock().unwrap().push(remaining)
    });
    (timer, calls)
  }

  #[test]
  fn it_initializes_paused_and_silent() {
    let (timer, calls) = recording_timer();

    assert!(!timer.is_running());
    sleep(TICK * 3);
    assert!(calls.lock().unwrap().is_empty());
  }

  #[test]
  fn it_does_not_resume_without_remaining_time() {
    let (timer, _) = recording_timer();

    timer.resume();
    assert!(!timer.is_running());
  }

  #[test]
  fn it_toggles() {
    let (timer, _) = recording_timer();

    timer.reset(Duration::from_secs(10));
    timer.toggle();
    assert!(timer.is_running());
    timer.toggle();
    assert!(!timer.is_running());
  }

  #[test]
  fn it_pauses_on_reset() {
    let (timer, _) = recording_timer();

    timer.reset(Duration::from_secs(10));
    timer.resume();
    timer.reset(Duration::from_secs(5));

    assert!(!timer.is_running());
    assert!(!timer.is_ended());
    assert_eq!(timer.remaining(), Duration::from_secs(5));
  }

  #[test]
  fn it_keeps_remaining_time_while_paused() {
    let (timer, _) = recording_timer();

    timer.reset(Duration::from_secs(10));
    timer.resume();
    sleep(TICK);
    timer.pause();
    let remaining = timer.remaining();
    sleep(TICK * 2);

    assert_eq!(timer.remaining(), remaining);
    assert!(remaining < Duration::from_secs(10));
  }

  #[test]
  fn it_ticks_on_boundaries_and_ends_once() {
    let (timer, calls) = recording_timer();

    timer.reset(TICK * 4);
    timer.resume();
    sleep(TICK * 8);

    assert!(!timer.is_running());
    assert!(timer.is_ended());
    let calls = calls.lock().unwrap();
    // One emission on resume plus one per tick boundary (3, 2, 1, 0 ticks left).
    let tick_indices: Vec<u128> = calls
      .iter()
      .map(|remaining| remaining.as_nanos() / TICK.as_nanos())
      .collect();
    assert_eq!(tick_indices, vec![3, 2, 1, 0, 0]);
    assert_eq!(calls.iter().filter(|r| r.is_zero()).count(), 1);
    assert!(calls.last().unwrap().is_zero());
  }

  #[test]
  fn it_stops_ticking_when_paused() {
    let (timer, calls) = recording_timer();

    timer.reset(Duration::from_secs(10));
    timer.resume();
    sleep(TICK / 2);
    timer.pause();
    let count = calls.lock().unwrap().len();
    sleep(TICK * 3);

    assert_eq!(calls.lock().unwrap().len(), count);
  }
}
