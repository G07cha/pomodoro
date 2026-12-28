use tauri::{command, AppHandle, Runtime, State};

use crate::{
  helpers::timer::{self, emit_timer_state},
  PomodoroState, SettingsState, TimerState, TimerStatePayload,
};

#[command]
pub fn toggle_timer<R: Runtime>(
  app_handle: AppHandle<R>,
  timer: State<'_, TimerState>,
) -> Result<(), String> {
  timer.toggle();

  emit_timer_state(&app_handle).map_err(|_| "Failed to communicate new state".to_string())
}

#[command]
pub fn reset_timer<R: Runtime>(
  app_handle: AppHandle<R>,
  timer: State<'_, TimerState>,
  pomodoro_state: State<'_, PomodoroState>,
  settings: State<'_, SettingsState>,
) -> Result<(), String> {
  {
    let settings = settings.read().unwrap();
    timer.reset(pomodoro_state.lock().unwrap().duration(&settings));
    timer.resume();
  }

  emit_timer_state(&app_handle).map_err(|_| "Failed to communicate new state".to_string())
}

#[command]
pub fn get_timer_state<R: Runtime>(app_handle: AppHandle<R>) -> TimerStatePayload {
  timer::get_timer_state(&app_handle)
}
