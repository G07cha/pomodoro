import { describe, expect, test } from 'vitest';

import { ShortcutBuilder } from './shortcut-builder';

describe('ShortcutBuilder', () => {
  test('deduplicates added keys', () => {
    const builder = new ShortcutBuilder();

    builder.addKey('A');
    builder.addKey('B');
    builder.addKey('B');

    expect(builder.toString()).toEqual('A + B');
  });

  test('clears recorded keys', () => {
    const builder = new ShortcutBuilder();

    builder.addKey('A');
    builder.addKey('B');
    builder.clear();

    expect(builder.toString()).toEqual('');
  });

  test('converts key codes to shortcut keys', () => {
    const builder = new ShortcutBuilder();

    for (const code of ['MetaRight', 'ControlLeft', 'ShiftLeft', 'KeyA']) {
      builder.addKey(code);
    }

    expect(builder.toString()).toEqual('Super + Control + Shift + A');
  });

  test.each(['ArrowLeft', 'ArrowRight', 'BracketLeft', 'BracketRight'])(
    'keeps the side of %s',
    (code) => {
      const builder = new ShortcutBuilder();

      builder.addKey('AltLeft');
      builder.addKey(code);

      expect(builder.toString()).toEqual(`Alt + ${code}`);
    },
  );
});
