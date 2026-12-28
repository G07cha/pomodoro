use tauri::{command, Emitter, Runtime, State, Window};

use crate::{PomodoroState, SettingsState, TimerState, TimerStatePayload};

#[command]
pub fn toggle_timer<R: Runtime>(
  window: Window<R>,
  timer: State<'_, TimerState>,
) -> Result<(), String> {
  timer.toggle();

  window
    .emit("timer-running-change", timer.is_running())
    .map_err(|_| "Failed to communicate running state".to_string())
}

#[command]
pub fn reset_timer<R: Runtime>(
  window: Window<R>,
  timer: State<'_, TimerState>,
  pomodoro_state: State<'_, PomodoroState>,
  settings: State<'_, SettingsState>,
) -> Result<(), String> {
  let pomodoro_state = pomodoro_state.lock().unwrap();

  let new_duration = pomodoro_state.duration(&settings.read().unwrap());
  timer.reset(new_duration);
  timer.resume();

  window
    .emit::<TimerStatePayload>(
      "timer-state",
      TimerStatePayload {
        mode: pomodoro_state.mode,
        cycle: pomodoro_state.cycles,
        is_ended: false,
        duration_secs: new_duration.as_secs() as u32,
      },
    )
    .map_err(|_| "Failed to communicate new state".to_string())?;

  window
    .emit("timer-running-change", true)
    .map_err(|_| "Failed to communicate running state".to_string())?;

  Ok(())
}

#[command]
pub fn next_timer_cycle<R: Runtime>(
  window: Window<R>,
  timer: State<'_, TimerState>,
  pomodoro_state: State<'_, PomodoroState>,
  settings: State<'_, SettingsState>,
) -> Result<(), String> {
  let mut pomodoro_state = pomodoro_state.lock().unwrap();

  pomodoro_state.advance();
  let new_duration = pomodoro_state.duration(&settings.read().unwrap());
  timer.reset(new_duration);
  timer.resume();

  window
    .emit::<TimerStatePayload>(
      "timer-state",
      TimerStatePayload {
        mode: pomodoro_state.mode,
        cycle: pomodoro_state.cycles,
        is_ended: false,
        duration_secs: new_duration.as_secs() as u32,
      },
    )
    .map_err(|_| "Failed to communicate new state".to_string())?;

  window
    .emit("timer-running-change", timer.is_running())
    .map_err(|_| "Failed to communicate running state".to_string())
}

#[command]
pub fn get_timer_state(
  settings: State<'_, SettingsState>,
  pomodoro_state: State<'_, PomodoroState>,
) -> TimerStatePayload {
  let settings = settings.read().unwrap();
  let pomodoro_state = pomodoro_state.lock().unwrap();

  TimerStatePayload {
    mode: pomodoro_state.mode,
    cycle: pomodoro_state.cycles,
    is_ended: false,
    duration_secs: pomodoro_state.duration(&settings).as_secs() as u32,
  }
}
