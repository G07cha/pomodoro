use anyhow::Result;
use tauri::{
  menu::{MenuBuilder, MenuEvent, MenuItemBuilder},
  tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
  App, AppHandle, Manager, Runtime,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use crate::{helpers::updater::update, MAIN_WINDOW_LABEL};

use super::window::{setup_about_window, setup_settings_window};

pub const TRAY_ID: &str = "main";

const SETTINGS_MENU_ITEM_ID: &str = "settings";
const CHECK_UPDATES_MENU_ITEM_ID: &str = "check_updates";
const ABOUT_MENU_ITEM_ID: &str = "about";

fn handle_menu_event<R: Runtime>(app_handle: &AppHandle<R>, event: MenuEvent) {
  match event.id.as_ref() {
    SETTINGS_MENU_ITEM_ID => {
      if let Some(settings_window) = app_handle.get_webview_window(crate::SETTINGS_WINDOW_LABEL) {
        settings_window.show().unwrap();
      } else {
        setup_settings_window(app_handle).unwrap();
      }
    }
    ABOUT_MENU_ITEM_ID => {
      if let Some(about_window) = app_handle.get_webview_window(crate::ABOUT_WINDOW_LABEL) {
        about_window.show().unwrap();
      } else {
        std::thread::scope(|s| {
          s.spawn(|| {
            setup_about_window(app_handle).unwrap();
          });
        });
      }
    }
    CHECK_UPDATES_MENU_ITEM_ID => {
      let handle = app_handle.clone();
      tauri::async_runtime::spawn(async move {
        match update(&handle).await {
          Ok(updated) => {
            if updated {
              handle.restart()
            } else {
              handle
                .dialog()
                .message("You are already using the latest version of Pomodoro!")
                .kind(MessageDialogKind::Info)
                .title("The app is up-to-date")
                .show(|_| {});
            }
          }
          Err(err) => {
            handle
              .dialog()
              .message(err.to_string())
              .kind(MessageDialogKind::Error)
              .title("Failed to retrieve update")
              .show(|_| {});
          }
        }
      });
    }
    id => eprintln!("Unsupported menu item clicked {:?}", id),
  }
}

#[cfg(target_os = "macos")]
fn position_menubar_panel(panel: &objc2_app_kit::NSPanel, padding_top: f64) {
  use objc2_app_kit::{NSEvent, NSScreen};
  use objc2_foundation::{MainThreadMarker, NSMouseInRect};

  let mtm = MainThreadMarker::new().expect("Panel must be positioned on the main thread");
  let mouse_location = NSEvent::mouseLocation();

  let visible_area = NSScreen::screens(mtm)
    .iter()
    .find(|screen| NSMouseInRect(mouse_location, screen.frame(), false))
    .expect("No screen contains the cursor")
    .visibleFrame();

  let mut win_frame = panel.frame();

  // AppKit's origin is at the bottom left, so the top of the screen is `origin.y + height`
  win_frame.origin.y =
    (visible_area.origin.y + visible_area.size.height) - win_frame.size.height - padding_top;

  win_frame.origin.x = {
    let top_right = mouse_location.x + (win_frame.size.width / 2.0);
    let screen_right = visible_area.origin.x + visible_area.size.width;
    let overflow = (top_right - screen_right).max(0.0);

    mouse_location.x - (win_frame.size.width / 2.0) - overflow
  };

  panel.setFrame_display(win_frame, false);
}

fn handle_tray_icon_event<R: Runtime>(tray: &TrayIcon<R>, event: TrayIconEvent) {
  let app = tray.app_handle();
  tauri_plugin_positioner::on_tray_event(app, &event);

  if let TrayIconEvent::Click {
    button: MouseButton::Left,
    button_state: MouseButtonState::Up,
    ..
  } = event
  {
    #[cfg(target_os = "macos")]
    {
      use tauri_nspanel::ManagerExt;

      let main_panel = app.get_webview_panel(MAIN_WINDOW_LABEL).unwrap();
      if main_panel.is_visible() {
        main_panel.hide();
      } else {
        position_menubar_panel(main_panel.as_panel(), 0.0);
        main_panel.show_and_make_key();
      }
    }

    #[cfg(not(target_os = "macos"))]
    {
      use tauri_plugin_positioner::WindowExt;
      let main_window = app.get_webview_window(MAIN_WINDOW_LABEL).unwrap();
      if main_window.is_visible().unwrap() {
        main_window.hide().unwrap();
      } else {
        main_window
          .as_ref()
          .window()
          .move_window(tauri_plugin_positioner::Position::TrayCenter)
          .unwrap();
        main_window.show().unwrap();
      }
    }
  }
}

pub fn setup_tray<R: Runtime>(app: &mut App<R>) -> Result<()> {
  let menu = MenuBuilder::new(app)
    .items(&[
      &MenuItemBuilder::new("Settings")
        .id(SETTINGS_MENU_ITEM_ID)
        .build(app)?,
      &MenuItemBuilder::new("Check for updates")
        .id(CHECK_UPDATES_MENU_ITEM_ID)
        .build(app)?,
      &MenuItemBuilder::new("About")
        .id(ABOUT_MENU_ITEM_ID)
        .build(app)?,
    ])
    .separator()
    .quit()
    .build()?;

  let tray = TrayIconBuilder::with_id(TRAY_ID)
    .menu(&menu)
    .icon_templated(app.default_window_icon().unwrap().clone())
    .show_menu_on_left_click(false);

  #[cfg(target_os = "windows")]
  let tray = tray.icon(tauri::include_image!(
    "resources/icons/128x128-inverted-outlined.png"
  ));

  tray
    .on_menu_event(handle_menu_event)
    .on_tray_icon_event(handle_tray_icon_event)
    .build(app)?;

  Ok(())
}
