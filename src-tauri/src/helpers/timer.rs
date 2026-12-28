use std::{sync::mpsc::SyncSender, time::Duration};

use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::{
  ui::tray::TRAY_ID, PomodoroState, SettingsState, TimerState, TimerStatePayload, MAIN_WINDOW_LABEL,
};

pub fn create_timer_listener<R: Runtime>(
  app_handle: &AppHandle<R>,
  timer_end_sender: SyncSender<()>,
) -> impl Fn(Duration) {
  let app_handle = app_handle.clone();

  move |remaining: Duration| {
    let remaining_secs = remaining.as_secs();

    #[cfg(target_os = "macos")]
    app_handle
      .tray_by_id(TRAY_ID)
      .unwrap()
      .set_title(Some(&format!(
        "{minutes:0>2}:{seconds:0>2}",
        minutes = remaining_secs / 60,
        seconds = remaining_secs % 60
      )))
      .expect("Can't update tray title");

    app_handle
      .emit_to(
        EventTarget::webview_window(MAIN_WINDOW_LABEL),
        "timer-tick",
        &remaining_secs,
      )
      .unwrap();

    if remaining.is_zero() {
      emit_timer_state(&app_handle).unwrap();
      // The sound is optional: a receiver that is gone or still busy playing should not
      // affect the timer
      let _ = timer_end_sender.try_send(());
      show_timer_end_dialog(&app_handle);
    }
  }
}

/// Lets the user know that the timer is over and starts the next cycle afterwards.
///
/// It can't rely on the main window because the system may suspend its webview while the window
/// is hidden.
fn show_timer_end_dialog<R: Runtime>(app_handle: &AppHandle<R>) {
  let handle = app_handle.clone();
  let dialog = app_handle
    .dialog()
    .message("Timer is done")
    .title("Pomodoro")
    .kind(MessageDialogKind::Info);

  // Keeps the dialog on top of other apps like the main window. It is not needed on macOS where a
  // dialog with a parent is attached to it as a sheet, but the main window is usually hidden.
  #[cfg(not(target_os = "macos"))]
  let dialog = match app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
    Some(main_window) => dialog.parent(&main_window),
    None => dialog,
  };

  dialog.show(move |_| {
    if let Err(error) = start_next_cycle(&handle) {
      eprintln!("Failed to start next cycle with error {:?}", error);
    }
  });
}

/// Switches to the next cycle and starts its countdown, does nothing unless the current one is
/// over.
fn start_next_cycle<R: Runtime>(app_handle: &AppHandle<R>) -> tauri::Result<()> {
  {
    let timer = app_handle.state::<TimerState>();
    // The user could have restarted the timer before closing the dialog
    if !timer.is_ended() {
      return Ok(());
    }

    let settings = app_handle.state::<SettingsState>();
    let settings = settings.read().unwrap();
    let pomodoro = app_handle.state::<PomodoroState>();
    let mut pomodoro = pomodoro.lock().unwrap();

    pomodoro.advance();
    timer.reset(pomodoro.duration(&settings));
    timer.resume();
  }

  emit_timer_state(app_handle)
}

pub fn get_timer_state<R: Runtime>(app_handle: &AppHandle<R>) -> TimerStatePayload {
  let timer = app_handle.state::<TimerState>();
  let settings = app_handle.state::<SettingsState>();
  let settings = settings.read().unwrap();
  let pomodoro = app_handle.state::<PomodoroState>();
  let pomodoro = pomodoro.lock().unwrap();

  TimerStatePayload {
    mode: pomodoro.mode,
    cycle: pomodoro.cycles,
    is_running: timer.is_running(),
    is_ended: timer.is_ended(),
    duration_secs: pomodoro.duration(&settings).as_secs() as u32,
    remaining_secs: timer.remaining().as_secs() as u32,
  }
}

/// Sends the current state to the main window. Settings and pomodoro states should not be locked
/// by the caller.
pub fn emit_timer_state<R: Runtime>(app_handle: &AppHandle<R>) -> tauri::Result<()> {
  app_handle.emit_to(
    EventTarget::webview_window(MAIN_WINDOW_LABEL),
    "timer-state",
    get_timer_state(app_handle),
  )
}

#[cfg(test)]
mod tests {
  use std::{
    sync::{Arc, Mutex, RwLock},
    thread::sleep,
  };

  use tauri::{test, App};

  use super::*;
  use crate::{
    state::{Pomodoro, Settings, TimerMode},
    timer::Timer,
  };

  fn app_with_timer(remaining: Duration) -> App<test::MockRuntime> {
    let app = test::mock_app();
    let timer = Timer::new(Duration::from_secs(1), |_| {});
    timer.reset(remaining);
    timer.resume();

    app.manage::<SettingsState>(RwLock::new(Settings::default()));
    app.manage::<PomodoroState>(Mutex::new(Pomodoro {
      cycles: 0,
      mode: TimerMode::Work,
    }));
    app.manage::<TimerState>(Arc::new(timer));
    app
  }

  #[test]
  fn it_starts_next_cycle_when_timer_is_over() -> tauri::Result<()> {
    let app = app_with_timer(Duration::from_millis(1));
    sleep(Duration::from_millis(10));

    let state = get_timer_state(app.handle());
    assert!(state.is_ended);
    assert!(!state.is_running);
    assert_eq!(state.remaining_secs, 0);

    start_next_cycle(app.handle())?;

    let state = get_timer_state(app.handle());
    assert!(matches!(state.mode, TimerMode::Relax));
    assert_eq!(state.cycle, 1);
    assert!(state.is_running);
    assert!(!state.is_ended);
    assert_eq!(state.duration_secs, 5 * 60);

    Ok(())
  }

  #[test]
  fn it_does_not_interrupt_running_timer() -> tauri::Result<()> {
    let app = app_with_timer(Duration::from_secs(10));

    start_next_cycle(app.handle())?;

    let state = get_timer_state(app.handle());
    assert!(matches!(state.mode, TimerMode::Work));
    assert_eq!(state.cycle, 0);
    assert!(state.is_running);

    Ok(())
  }
}
