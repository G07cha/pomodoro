import { getCurrentWebview } from '@tauri-apps/api/webview';
import { message } from '@tauri-apps/plugin-dialog';

import { disableContextMenu } from '../../utils/dom';
import { Duration } from '../../utils/duration';
import * as theme from '../../utils/theme';

import { type Settings, SettingsService } from './settings.service';
import { SettingsUIController } from './settings.view';

const webview = getCurrentWebview();

theme.followSystemTheme();
disableContextMenu();

const settingsService = new SettingsService();
const settings = await settingsService.getSettings();
const settingsUI = new SettingsUIController();

settingsUI.setFormValues({
  ...settings,
  workDuration: settings.workDuration.mins,
  relaxDuration: settings.relaxDuration.mins,
  longRelaxDuration: settings.longRelaxDuration.mins,
});

webview.window.onCloseRequested(async (event) => {
  if (!settingsUI.reportValidity()) {
    event.preventDefault();
    return;
  }

  const formValues = settingsUI.getFormValues();
  const newSettings: Settings = {
    ...settings,
    autostart: formValues.autostart,
    workDuration: Duration.fromMins(formValues.workDuration),
    relaxDuration: Duration.fromMins(formValues.relaxDuration),
    longRelaxDuration: Duration.fromMins(formValues.longRelaxDuration),
    toggleTimerShortcut: formValues.toggleTimerShortcut,
    shouldPlaySound: formValues.shouldPlaySound,
  };

  if (JSON.stringify(newSettings) !== JSON.stringify(settings)) {
    try {
      await settingsService.setSettings(newSettings);
    } catch (error) {
      // Keep the window open to let the user correct the settings
      event.preventDefault();
      await message(`${error}`, {
        kind: 'error',
        title: 'Unable to save settings',
      });
    }
  }
});
