import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { beforeEach, describe, expect, test } from 'vitest';

import { SettingsUIController } from './settings.view';

const html = readFileSync(resolve(__dirname, 'settings.html'), 'utf-8')
  // Styles are not relevant for the tests and can't be loaded there
  .replace(/<link .*>/, '');

describe('Settings view', () => {
  let settingsUI: SettingsUIController;

  beforeEach(() => {
    const page = new DOMParser().parseFromString(html, 'text/html');
    const form = page.getElementById('settings-form');
    document.body.innerHTML = form?.outerHTML ?? '';

    settingsUI = new SettingsUIController();
    settingsUI.setFormValues({
      autostart: false,
      shouldPlaySound: false,
      workDuration: 25,
      relaxDuration: 5,
      longRelaxDuration: 15,
    });
  });

  test('accepts valid durations', () => {
    expect(settingsUI.reportValidity()).toBe(true);
  });

  test.each(['', '0', '-1', '10000'])('rejects duration "%s"', (value) => {
    settingsUI.workDurationInput.value = value;

    expect(settingsUI.reportValidity()).toBe(false);
  });
});
