use serde::{Deserialize, Serialize};
use tauri::{command, AppHandle, Emitter, EventTarget, Runtime, State};
use ts_rs::TS;

use crate::{
  helpers::{fs::save_settings, shortcuts::update_toggle_shortcut},
  state::Settings,
  PomodoroState, SettingsState, TimerState, TimerStatePayload, MAIN_WINDOW_LABEL,
};

#[derive(Serialize, Deserialize, TS, Debug)]
#[ts(export)]
pub struct SettingsPayload {
  pub work_duration_secs: u32,
  pub relax_duration_secs: u32,
  pub long_relax_duration_secs: u32,
  pub toggle_timer_shortcut: Option<String>,
  pub should_play_sound: Option<bool>,
}

impl From<Settings> for SettingsPayload {
  fn from(settings: Settings) -> Self {
    Self {
      long_relax_duration_secs: settings.long_relax_duration.as_secs() as u32,
      relax_duration_secs: settings.relax_duration.as_secs() as u32,
      work_duration_secs: settings.work_duration.as_secs() as u32,
      toggle_timer_shortcut: settings.toggle_timer_shortcut,
      should_play_sound: settings.should_play_sound,
    }
  }
}

/// Matches the limit of inputs in the settings window.
const MAX_DURATION_SECS: u32 = 9999 * 60;

impl SettingsPayload {
  fn validate(&self) -> Result<(), String> {
    let durations = [
      self.work_duration_secs,
      self.relax_duration_secs,
      self.long_relax_duration_secs,
    ];

    if durations
      .iter()
      .all(|duration| (1..=MAX_DURATION_SECS).contains(duration))
    {
      Ok(())
    } else {
      Err("Durations should be between 1 and 9999 minutes".to_string())
    }
  }
}

#[command]
pub fn get_settings(settings: State<'_, SettingsState>) -> Result<SettingsPayload, String> {
  let settings = settings
    .read()
    .map_err(|e| format!("Failed to read settings, {}", e))?;

  Ok(settings.to_owned().into())
}

#[command]
pub fn set_settings<R: Runtime>(
  new_settings: SettingsPayload,
  settings: State<'_, SettingsState>,
  timer: State<'_, TimerState>,
  pomodoro_state: State<'_, PomodoroState>,
  app_handle: AppHandle<R>,
) -> Result<(), String> {
  new_settings.validate()?;

  let old_settings = settings.read().unwrap().clone();
  let new_settings: Settings = new_settings.into();
  let old_shortcut = old_settings.toggle_timer_shortcut.as_deref();
  let new_shortcut = new_settings.toggle_timer_shortcut.as_deref();

  // Goes first to avoid saving a shortcut that can't be used
  update_toggle_shortcut(&app_handle, old_shortcut, new_shortcut)
    .map_err(|e| format!("Failed to update shortcut with error: {}", e))?;

  if let Err(error) = save_settings(&app_handle, &new_settings) {
    if let Err(error) = update_toggle_shortcut(&app_handle, new_shortcut, old_shortcut) {
      eprintln!("Failed to restore shortcut with error {}", error);
    }

    return Err(format!("Failed to write settings with error: {}", error));
  }

  *settings.write().unwrap() = new_settings.clone();

  let pomodoro = pomodoro_state.lock().unwrap();
  let duration = pomodoro.duration(&new_settings);

  // Other settings should not affect the session in progress
  if duration != pomodoro.duration(&old_settings) {
    timer.reset(duration);

    let main_window = EventTarget::webview_window(MAIN_WINDOW_LABEL);
    app_handle
      .emit_to(
        main_window.clone(),
        "timer-state",
        TimerStatePayload {
          cycle: pomodoro.cycles,
          duration_secs: duration.as_secs() as u32,
          is_ended: false,
          mode: pomodoro.mode,
        },
      )
      .and_then(|_| app_handle.emit_to(main_window, "timer-running-change", false))
      .map_err(|e| format!("Failed to communicate new state, {}", e))?;
  }

  Ok(())
}

#[cfg(test)]
mod tests {
  use std::{
    sync::{Arc, Mutex, RwLock},
    time::Duration,
  };

  use serial_test::serial;
  use tauri::{test, App, Manager};

  use super::*;
  use crate::{
    state::{Pomodoro, TimerMode},
    timer::Timer,
  };

  fn app_with_running_timer(mode: TimerMode) -> App<test::MockRuntime> {
    let app = test::mock_app();
    let settings = Settings::default();
    let pomodoro = Pomodoro { cycles: 0, mode };
    let timer = Timer::new(Duration::from_secs(1), |_| {});
    timer.reset(pomodoro.duration(&settings));
    timer.resume();

    app.manage::<SettingsState>(RwLock::new(settings));
    app.manage::<PomodoroState>(Mutex::new(pomodoro));
    app.manage::<TimerState>(Arc::new(timer));
    app
  }

  fn save(app: &App<test::MockRuntime>, settings: Settings) -> Result<(), String> {
    set_settings(
      settings.into(),
      app.state(),
      app.state(),
      app.state(),
      app.handle().clone(),
    )
  }

  #[serial(fs)]
  #[test]
  fn it_keeps_session_when_its_duration_is_unchanged() -> Result<(), String> {
    let app = app_with_running_timer(TimerMode::Relax);

    save(
      &app,
      Settings {
        work_duration: Duration::from_secs(60),
        should_play_sound: Some(true),
        ..Default::default()
      },
    )?;

    assert!(app.state::<TimerState>().is_running());

    Ok(())
  }

  #[serial(fs)]
  #[test]
  fn it_rejects_durations_out_of_range() {
    let app = app_with_running_timer(TimerMode::Work);

    for work_duration in [0, u64::from(MAX_DURATION_SECS) + 1].map(Duration::from_secs) {
      let result = save(
        &app,
        Settings {
          work_duration,
          ..Default::default()
        },
      );

      assert!(result.is_err());
      assert!(app.state::<TimerState>().is_running());
    }
  }

  #[serial(fs)]
  #[test]
  fn it_does_not_apply_settings_with_invalid_shortcut() {
    let app = app_with_running_timer(TimerMode::Work);

    let result = save(
      &app,
      Settings {
        toggle_timer_shortcut: Some("Control + Arrow".to_string()),
        ..Default::default()
      },
    );

    assert!(result.is_err());
    assert_eq!(
      *app.state::<SettingsState>().read().unwrap(),
      Settings::default()
    );
  }

  #[serial(fs)]
  #[test]
  fn it_resets_to_new_duration_of_current_mode() -> Result<(), String> {
    let app = app_with_running_timer(TimerMode::Relax);
    let relax_duration = Duration::from_secs(120);

    save(
      &app,
      Settings {
        relax_duration,
        ..Default::default()
      },
    )?;

    let timer = app.state::<TimerState>();
    assert!(!timer.is_running());
    assert_eq!(timer.remaining(), relax_duration);

    Ok(())
  }
}
