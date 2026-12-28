use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::commands::settings::SettingsPayload;

#[derive(Clone, Copy, Serialize, Deserialize, Debug, TS)]
#[ts(export)]
pub enum TimerMode {
  Work,
  Relax,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Settings {
  pub work_duration: Duration,
  pub relax_duration: Duration,
  pub long_relax_duration: Duration,
  pub toggle_timer_shortcut: Option<String>,
  pub should_play_sound: Option<bool>,
}

impl From<SettingsPayload> for Settings {
  fn from(payload: SettingsPayload) -> Self {
    Self {
      long_relax_duration: Duration::from_secs(payload.long_relax_duration_secs.into()),
      relax_duration: Duration::from_secs(payload.relax_duration_secs.into()),
      work_duration: Duration::from_secs(payload.work_duration_secs.into()),
      toggle_timer_shortcut: payload.toggle_timer_shortcut,
      should_play_sound: payload.should_play_sound,
    }
  }
}

impl Default for Settings {
  fn default() -> Self {
    Self {
      work_duration: Duration::from_secs(60 * 25),
      relax_duration: Duration::from_secs(60 * 5),
      long_relax_duration: Duration::from_secs(60 * 15),
      toggle_timer_shortcut: None,
      should_play_sound: Some(false),
    }
  }
}

/// Number of work sessions after which the break is long.
const SESSIONS_BEFORE_LONG_RELAX: u32 = 4;

pub struct Pomodoro {
  /// Number of completed work sessions.
  pub cycles: u32,
  pub mode: TimerMode,
}

impl Pomodoro {
  pub fn duration(&self, settings: &Settings) -> Duration {
    match self.mode {
      TimerMode::Work => settings.work_duration,
      TimerMode::Relax => {
        if self.cycles.is_multiple_of(SESSIONS_BEFORE_LONG_RELAX) && self.cycles > 0 {
          settings.long_relax_duration
        } else {
          settings.relax_duration
        }
      }
    }
  }

  /// Switches between work and break.
  pub fn advance(&mut self) {
    match self.mode {
      TimerMode::Work => {
        self.cycles += 1;
        self.mode = TimerMode::Relax;
      }
      TimerMode::Relax => self.mode = TimerMode::Work,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_fourth_relax_is_long() {
    let settings = Settings::default();
    let mut pomodoro = Pomodoro {
      cycles: 0,
      mode: TimerMode::Work,
    };

    for session in 1..=12 {
      assert_eq!(pomodoro.duration(&settings), settings.work_duration);

      pomodoro.advance();
      let expected = if session % 4 == 0 {
        settings.long_relax_duration
      } else {
        settings.relax_duration
      };
      assert_eq!(pomodoro.duration(&settings), expected, "session {session}");

      pomodoro.advance();
    }
  }
}
