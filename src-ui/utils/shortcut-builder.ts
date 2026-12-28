export class ShortcutBuilder {
  private shortcut = new Set<string>();

  addKey = (key: string) => this.shortcut.add(key);

  clear = () => this.shortcut.clear();

  toString = () =>
    Array.from(this.shortcut.values())
      .map((value) =>
        value
          .replace(/^(Key|Digit)/, '')
          // Only modifiers can be used from either side, "ArrowLeft" is a separate key
          .replace(/^(Control|Shift|Alt|Meta)(Left|Right)$/, '$1')
          .replace(/^Meta$/, 'Super'),
      )
      .join(' + ');
}
