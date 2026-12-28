use anyhow::Result;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::{SettingsState, TimerState, MAIN_WINDOW_LABEL};

pub fn setup_shortcuts<R: Runtime>(app_handle: &AppHandle<R>) {
  let settings_state = app_handle.state::<SettingsState>();
  let settings_state = settings_state.read().unwrap();

  if let Err(error) = update_toggle_shortcut(
    app_handle,
    None,
    settings_state.toggle_timer_shortcut.as_deref(),
  ) {
    eprintln!(
      "Failed to register shortcut {:?} with error {}",
      settings_state.toggle_timer_shortcut, error
    );
  }
}

/// Replaces the `old` toggle shortcut with the `new` one. The old shortcut stays registered if
/// the new one can't be used.
pub fn update_toggle_shortcut<R: Runtime>(
  app_handle: &AppHandle<R>,
  old: Option<&str>,
  new: Option<&str>,
) -> Result<()> {
  let change = ShortcutChange::between(old, new)?;

  if let Some(shortcut) = change.register {
    register_toggle_shortcut(app_handle, shortcut)?;
  }
  if let Some(shortcut) = change.unregister {
    unregister_toggle_shortcut(app_handle, shortcut)?;
  }

  Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct ShortcutChange {
  register: Option<Shortcut>,
  unregister: Option<Shortcut>,
}

impl ShortcutChange {
  fn between(old: Option<&str>, new: Option<&str>) -> Result<Self> {
    if old == new {
      return Ok(Self::default());
    }

    // An old shortcut that can't be parsed was never registered
    let old = old.and_then(|shortcut| shortcut.parse::<Shortcut>().ok());
    let new = new.map(str::parse::<Shortcut>).transpose()?;

    // The same shortcut can be spelled differently, e.g. "Ctrl + A" and "Control + A"
    if old == new {
      return Ok(Self::default());
    }

    Ok(Self {
      register: new,
      unregister: old,
    })
  }
}

fn register_toggle_shortcut<R: Runtime>(
  app_handle: &AppHandle<R>,
  shortcut: Shortcut,
) -> Result<()> {
  if app_handle.global_shortcut().is_registered(shortcut) {
    return Ok(());
  }

  app_handle
    .global_shortcut()
    .on_shortcut(shortcut, |app_handle, _, event| {
      if event.state == ShortcutState::Pressed {
        let timer = app_handle.state::<TimerState>();
        timer.toggle();
        app_handle
          .get_webview_window(MAIN_WINDOW_LABEL)
          .expect("Failed to find main window")
          .emit("timer-running-change", timer.is_running())
          .unwrap();
      }
    })?;

  Ok(())
}

fn unregister_toggle_shortcut<R: Runtime>(
  app_handle: &AppHandle<R>,
  shortcut: Shortcut,
) -> Result<()> {
  if app_handle.global_shortcut().is_registered(shortcut) {
    app_handle.global_shortcut().unregister(shortcut)?
  }

  Ok(())
}

#[cfg(test)]
mod change_tests {
  use super::*;

  fn shortcut(value: &str) -> Option<Shortcut> {
    Some(value.parse().unwrap())
  }

  #[test]
  fn it_keeps_unchanged_shortcut() -> Result<()> {
    for (old, new) in [
      (None, None),
      (Some("Control + A"), Some("Control + A")),
      (Some("Ctrl + A"), Some("Control + A")),
      // Saved by an older version, should not prevent saving other settings
      (Some("Control + Arrow"), Some("Control + Arrow")),
    ] {
      assert_eq!(ShortcutChange::between(old, new)?, Default::default());
    }

    Ok(())
  }

  #[test]
  fn it_replaces_changed_shortcut() -> Result<()> {
    assert_eq!(
      ShortcutChange::between(Some("Control + A"), Some("Control + B"))?,
      ShortcutChange {
        register: shortcut("Control + B"),
        unregister: shortcut("Control + A"),
      }
    );

    Ok(())
  }

  #[test]
  fn it_adds_and_removes_shortcut() -> Result<()> {
    assert_eq!(
      ShortcutChange::between(None, Some("Control + A"))?,
      ShortcutChange {
        register: shortcut("Control + A"),
        unregister: None,
      }
    );
    assert_eq!(
      ShortcutChange::between(Some("Control + A"), None)?,
      ShortcutChange {
        register: None,
        unregister: shortcut("Control + A"),
      }
    );

    Ok(())
  }

  #[test]
  fn it_rejects_invalid_new_shortcut() {
    assert!(ShortcutChange::between(Some("Control + A"), Some("Control")).is_err());
  }
}

// Currently broken after upgrading to Tauri 2.0
//
// #[cfg(test)]
// mod tests {
//   use std::sync::RwLock;

//   use crate::state::Settings;

//   use super::*;
//   use tauri::Manager;

//   const ACCELERATOR: &str = "Ctrl + C";

//   fn test_app() -> tauri::Result<tauri::App<impl tauri::Runtime>> {
//     tauri::test::mock_builder()
//       .plugin(tauri_plugin_global_shortcut::Builder::default().build())
//       .build(tauri::generate_context!())
//   }

//   #[test]
//   fn sets_up_shortcuts_from_state() -> Result<()> {
//     let app = test_app()?;
//     let app_handle = app.app_handle();

//     app_handle.manage::<SettingsState>(RwLock::new(Settings {
//       toggle_timer_shortcut: Some(ACCELERATOR.to_owned()),
//       ..Default::default()
//     }));

//     setup_shortcuts(app_handle);

//     assert!(app_handle.global_shortcut().is_registered(ACCELERATOR));

//     Ok(())
//   }

//   #[test]
//   fn sets_up_without_shortcuts() -> Result<()> {
//     let app = test_app()?;
//     let app_handle = app.app_handle();

//     app_handle.manage::<SettingsState>(RwLock::new(Settings::default()));

//     setup_shortcuts(app_handle);

//     Ok(())
//   }

//   #[test]
//   fn registers_toggle_shortcut() -> Result<()> {
//     let app = test_app()?;
//     let app_handle = app.app_handle();

//     register_toggle_shortcut(app_handle, ACCELERATOR)?;

//     assert!(app_handle.global_shortcut().is_registered(ACCELERATOR));

//     Ok(())
//   }

//   #[test]
//   fn noop_if_shortcut_registered() -> Result<()> {
//     let app = test_app()?;
//     let app_handle = app.app_handle();

//     register_toggle_shortcut(app_handle, ACCELERATOR)?;
//     register_toggle_shortcut(app_handle, ACCELERATOR)?;

//     assert!(app_handle.global_shortcut().is_registered(ACCELERATOR));

//     Ok(())
//   }

//   #[test]
//   fn unregisters_shortcut() -> Result<()> {
//     let app = test_app()?;
//     let app_handle = app.app_handle();

//     app_handle.global_shortcut().register(ACCELERATOR)?;

//     unregister_toggle_shortcut(app_handle, ACCELERATOR)?;

//     assert!(!app_handle.global_shortcut().is_registered(ACCELERATOR));

//     Ok(())
//   }

//   #[test]
//   fn noop_if_shortcut_unregistered() -> Result<()> {
//     let app = test_app()?;
//     let app_handle = app.app_handle();

//     app_handle.global_shortcut().register(ACCELERATOR)?;

//     unregister_toggle_shortcut(app_handle, ACCELERATOR)?;
//     unregister_toggle_shortcut(app_handle, ACCELERATOR)?;

//     assert!(!app_handle.global_shortcut().is_registered(ACCELERATOR));

//     Ok(())
//   }
// }
