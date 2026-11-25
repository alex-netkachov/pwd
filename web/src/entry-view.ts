// An entry in a tab: its properties as rows of a name and a value.
//
// Keys, as in the terminal app:
// - ↑↓ choose a property; ←→ choose its name or value.
// - Enter on the name copies the value for 10 seconds; Enter on the value
//   opens the value editor (Ctrl+Enter or Ctrl+S saves, Esc cancels).
// - F2 renames the property; Shift+arrows move and nest it.
// - The last row adds a property: type its name.
// - Alt+R shows or hides passwords; Del deletes the entry.
// Double-clicking a name copies, double-clicking a value edits.

import { ConflictError } from './api.ts';
import { copySecret } from './clipboard.ts';
import { BinaryEntry, display, TextEntry, type Vault } from './vault.ts';
import * as pwd from './wasm/pwd_wasm.js';

export interface EntryViewOptions {
  vault: Vault;
  path: string[];
  /** The entry was renamed or moved to `to`. */
  renamed: (to: string[]) => void;
  deleted: () => void;
}

export interface EntryView {
  element: HTMLElement;
  /** Re-reads the entry after a change elsewhere, unless it is being edited. */
  refresh: () => Promise<void>;
}

type Column = 'name' | 'value';

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className?: string, text?: string) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

/** Resolves a name typed for renaming against the entry's folder. */
export function resolve(folder: readonly string[], input: string): string[] {
  const path = input.startsWith('/') ? [] : [...folder];
  for (const segment of input.split('/')) {
    if (segment === '' || segment === '.') continue;
    if (segment === '..') path.pop();
    else path.push(segment);
  }
  return path;
}

export function entryView(options: EntryViewOptions): EntryView {
  const { vault } = options;
  let path = options.path;
  let text = '';
  let version = '';
  /** The selected property's line; ignored while `adding`. */
  let line = 0;
  /** The last row, which adds a property, is selected. */
  let adding = false;
  let column: Column = 'name';
  let revealed = false;
  /** The size of a binary entry, which can only be downloaded. */
  let binary: number | null = null;
  /** Text that is not YAML, and why: it can be viewed and downloaded. */
  let plain: { text: string; reason: string } | null = null;
  const readOnly = () => binary !== null || plain !== null;
  /** A name being typed in a row: renaming a property or adding one. */
  let naming: { line: number | null; input: HTMLInputElement } | null = null;
  let dialog: HTMLDialogElement | null = null;

  const root = el('div', 'pwd-entry');
  root.tabIndex = 0;
  const header = el('div', 'pwd-entry-header');
  const title = el('h2', 'pwd-entry-title');
  const reveal = el('button', 'pwd-button', 'Show passwords');
  reveal.title = 'Alt+R';
  const rename = el('button', 'pwd-button', 'Rename…');
  const remove = el('button', 'pwd-button pwd-danger', 'Delete…');
  header.append(title, reveal, rename, remove);
  const rows = el('div', 'pwd-rows');
  rows.setAttribute('role', 'grid');
  const status = el('p', 'pwd-status');
  status.setAttribute('role', 'status');
  root.append(header, rows, status);

  const say = (message: string) => {
    status.textContent = message;
  };

  /** Lines that are properties (not lines of a multi-line value). */
  const properties = (): number[] => {
    const owners = pwd.blockOwners(text);
    return [...owners.keys()].filter(i => owners[i] === -1);
  };
  const lineCount = () => pwd.blockOwners(text).length;

  /**
   * Keeps the selection on a property after the text changed, for example
   * when a save finishes after more keys were pressed.
   */
  function normalize(): void {
    const owners = pwd.blockOwners(text);
    const props = properties();
    if (props.length === 0) {
      adding = true;
      return;
    }
    if (line >= owners.length) line = props[props.length - 1];
    if (owners[line] !== -1) line = owners[line];
  }

  async function load(): Promise<void> {
    try {
      ({ text, version } = await vault.read(path));
      binary = null;
      plain = null;
      render();
    } catch (e) {
      if (e instanceof TextEntry) {
        binary = null;
        plain = { text: e.text, reason: e.reason };
        version = e.version;
        render();
      } else if (e instanceof BinaryEntry) {
        binary = e.size;
        plain = null;
        version = e.version;
        render();
      } else {
        say(`Cannot read the entry: ${(e as Error).message}`);
      }
    }
  }

  async function save(updated: string, message: string): Promise<boolean> {
    try {
      version = await vault.write(path, updated, version);
      text = updated;
      say(message);
      render();
      return true;
    } catch (e) {
      if (e instanceof ConflictError) {
        say('The entry changed elsewhere and has been reloaded; make the change again.');
        await load();
      } else {
        say(`Cannot save: ${(e as Error).message}`);
      }
      return false;
    }
  }

  /** Saves an entry that is not YAML, decrypted, to the browser's downloads. */
  async function download(): Promise<void> {
    try {
      const bytes = await vault.readBytes(path);
      const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)]));
      bytes.fill(0);
      const link = el('a');
      link.href = url;
      link.download = path[path.length - 1];
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 10_000);
      say('Downloaded, not encrypted.');
    } catch (e) {
      say(`Cannot download: ${(e as Error).message}`);
    }
  }

  function renderBinary(size: number): void {
    title.textContent = display(path);
    reveal.hidden = true;
    const info = el(
      'p',
      'pwd-binary',
      `Binary file, ${size} bytes. It is not text, so it can only be downloaded.`,
    );
    const button = el('button', 'pwd-button', 'Download');
    button.addEventListener('click', () => void download());
    rows.replaceChildren(info, button);
  }

  function renderPlain(shown: { text: string; reason: string }): void {
    title.textContent = display(path);
    reveal.hidden = true;
    const info = el(
      'p',
      'pwd-binary',
      `Not a YAML entry: ${shown.reason}. It is shown as it is and can be downloaded.`,
    );
    const body = el('pre', 'pwd-plain', shown.text);
    const button = el('button', 'pwd-button', 'Download');
    button.addEventListener('click', () => void download());
    rows.replaceChildren(info, body, button);
  }

  function render(): void {
    if (binary !== null) {
      renderBinary(binary);
      return;
    }
    if (plain !== null) {
      renderPlain(plain);
      return;
    }
    reveal.hidden = false;
    normalize();
    title.textContent = display(path);
    reveal.textContent = revealed ? 'Hide passwords' : 'Show passwords';
    rows.replaceChildren();
    const lines = text.split('\n');
    for (const i of properties()) {
      const raw = lines[i];
      const split = pwd.splitLine(raw);
      const row = el('div', 'pwd-row');
      row.dataset.line = String(i);
      const indent = raw.length - raw.trimStart().length;
      row.style.paddingLeft = `${indent * 0.6}em`;

      const value = pwd.propertyValue(text, i);
      const secret = split !== undefined && pwd.isSecret(split[0]);
      const shown = secret && !revealed && value !== '' ? pwd.mask() : value;

      if (naming?.line === i) {
        row.append(naming.input);
      } else if (split !== undefined) {
        const name = el('span', 'pwd-name', split[0].trim());
        name.dataset.column = 'name';
        row.append(name, el('span', 'pwd-colon', ':'));
      }
      const valueCell = el('span', 'pwd-value', shown);
      valueCell.dataset.column = 'value';
      row.append(valueCell);

      if (i === line && !adding) {
        const selected =
          column === 'name' && split !== undefined
            ? row.querySelector('.pwd-name')
            : valueCell;
        selected?.classList.add('pwd-selected');
      }
      rows.append(row);
    }

    // the last row adds a property
    const add = el('div', 'pwd-row pwd-new');
    add.dataset.line = String(lineCount());
    if (naming?.line === null) {
      add.append(naming.input, el('span', 'pwd-colon', ':'));
    } else {
      const label = el('span', 'pwd-add', '+ new property');
      if (adding) label.classList.add('pwd-selected');
      add.append(label);
    }
    rows.append(add);
    naming?.input.focus();
  }

  function move(down: boolean): void {
    const props = properties();
    if (down) {
      const next = props.find(i => i > line);
      if (next === undefined) adding = true;
      else line = next;
    } else if (adding) {
      if (props.length > 0) {
        adding = false;
        line = props[props.length - 1];
      }
    } else {
      const previous = props.filter(i => i < line).pop();
      if (previous !== undefined) line = previous;
    }
    render();
  }

  function startNaming(target: number | null, initial: string): void {
    const input = el('input', 'pwd-name-input');
    input.value = initial;
    input.addEventListener('keydown', event => {
      event.stopPropagation();
      if (event.key === 'Enter') {
        event.preventDefault();
        void finishNaming(input.value);
      } else if (event.key === 'Escape') {
        event.preventDefault();
        naming = null;
        render();
        root.focus();
      }
    });
    input.addEventListener('blur', () => {
      if (naming?.input === input) {
        naming = null;
        render();
      }
    });
    naming = { line: target, input };
    render();
  }

  async function finishNaming(value: string): Promise<void> {
    const target = naming?.line ?? null;
    naming = null;
    const name = value.trim();
    if (name === '' || name.includes(':')) {
      if (name.includes(':')) say("A property name cannot contain ':'.");
      render();
      root.focus();
      return;
    }
    if (target === null) {
      const updated = pwd.addProperty(text, name);
      // select the new value before saving, so keys pressed meanwhile
      // act on it
      line = pwd.blockOwners(updated).length - 1;
      adding = false;
      column = 'value';
      await save(updated, `Added ${name}.`);
    } else {
      const updated = pwd.renameProperty(text, target, name);
      if (updated !== undefined) await save(updated, `Renamed to ${name}.`);
    }
    root.focus();
  }

  function editValue(): void {
    const split = pwd.splitLine(text.split('\n')[line] ?? '');
    dialog = el('dialog', 'pwd-dialog');
    const heading = el('h3', undefined, split?.[0].trim() ?? 'value');
    const area = el('textarea', 'pwd-textarea');
    area.value = pwd.propertyValue(text, line);
    area.spellcheck = false;
    area.rows = Math.min(16, Math.max(4, area.value.split('\n').length + 1));
    const footer = el('div', 'pwd-dialog-footer');
    const hint = el('span', 'pwd-hint', 'Ctrl+Enter saves · Esc cancels · *** generates a password');
    const ok = el('button', 'pwd-button', 'Save');
    const cancel = el('button', 'pwd-button', 'Cancel');
    footer.append(hint, ok, cancel);
    dialog.append(heading, area, footer);
    document.body.append(dialog);

    const close = () => {
      area.value = '';
      dialog?.remove();
      dialog = null;
      root.focus();
    };
    const target = line;
    const commit = async () => {
      const updated = pwd.setValue(text, target, area.value);
      close();
      if (updated !== undefined && updated !== text) await save(updated, 'Saved.');
      else say('Not changed.');
    };
    area.addEventListener('keydown', event => {
      if ((event.ctrlKey || event.metaKey) && (event.key === 'Enter' || event.key === 's')) {
        event.preventDefault();
        void commit();
      }
    });
    ok.addEventListener('click', () => void commit());
    cancel.addEventListener('click', close);
    dialog.addEventListener('cancel', event => {
      event.preventDefault();
      close();
    });
    dialog.showModal();
    area.focus();
  }

  async function rearrange(key: string): Promise<void> {
    if (key === 'ArrowUp' || key === 'ArrowDown') {
      const moved = pwd.moveProperty(text, line, key === 'ArrowUp');
      if (moved !== undefined) {
        const { text: updated, line: to } = moved;
        moved.free();
        const from = line;
        line = to;
        if (!(await save(updated, 'Moved.'))) line = from;
      }
    } else {
      const updated = pwd.nestProperty(text, line, key === 'ArrowRight');
      if (updated !== undefined) await save(updated, 'Moved.');
    }
  }

  async function renameEntry(): Promise<void> {
    const input = prompt(`Rename ${display(path)} to:`, path[path.length - 1]);
    if (input === null || input.trim() === '') return;
    let target = resolve(path.slice(0, -1), input.trim());
    if (vault.find(target)?.folder) target = [...target, path[path.length - 1]];
    if (target.length === 0 || display(target) === display(path)) return;
    if (vault.find(target) !== undefined) {
      say(`${display(target)} already exists.`);
      return;
    }
    try {
      await vault.move(path, target);
      path = target;
      options.renamed(target);
    } catch (e) {
      say(`Cannot rename: ${(e as Error).message}`);
    }
  }

  async function deleteEntry(): Promise<void> {
    if (!confirm(`Delete ${display(path)}?`)) return;
    try {
      await vault.delete(path);
      options.deleted();
    } catch (e) {
      say(`Cannot delete: ${(e as Error).message}`);
    }
  }

  async function copy(): Promise<void> {
    const value = pwd.propertyValue(text, line);
    if (value === '') return;
    const split = pwd.splitLine(text.split('\n')[line] ?? '');
    say(await copySecret(value, split?.[0].trim() ?? 'the line'));
  }

  root.addEventListener('keydown', event => {
    if (dialog !== null || naming !== null) return;
    if (readOnly()) {
      if (event.key === 'Delete') void deleteEntry();
      return;
    }
    const onNew = adding;
    const key = event.key;
    let handled = true;

    // Alt+R: Ctrl+R reloads the page in browsers (which locks the vault)
    if (event.altKey && key.toLowerCase() === 'r') {
      revealed = !revealed;
      render();
    } else if (event.shiftKey && column === 'name' && !onNew && key.startsWith('Arrow')) {
      void rearrange(key);
    } else if (key === 'ArrowDown') {
      move(true);
    } else if (key === 'ArrowUp') {
      move(false);
    } else if (key === 'ArrowRight' && !onNew) {
      column = 'value';
      render();
    } else if (key === 'ArrowLeft' && !onNew) {
      column = 'name';
      render();
    } else if (key === 'Enter' && onNew) {
      startNaming(null, '');
    } else if (key === 'Enter' && column === 'name') {
      void copy();
    } else if (key === 'Enter') {
      editValue();
    } else if (key === 'F2' && !onNew) {
      const split = pwd.splitLine(text.split('\n')[line] ?? '');
      if (split === undefined) say('This line has no name to rename.');
      else startNaming(line, split[0].trim());
    } else if (key === 'Delete') {
      void deleteEntry();
    } else if (onNew && key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      startNaming(null, key);
    } else {
      handled = false;
    }
    if (handled) event.preventDefault();
  });

  const cellOf = (target: EventTarget | null) => {
    const cell = (target as HTMLElement | null)?.closest<HTMLElement>('[data-line]');
    if (!cell) return null;
    adding = cell.classList.contains('pwd-new');
    if (!adding) line = Number(cell.dataset.line);
    const part = (target as HTMLElement).closest<HTMLElement>('[data-column]');
    column = part?.dataset.column === 'value' ? 'value' : 'name';
    return part;
  };
  rows.addEventListener('click', event => {
    if (naming !== null || readOnly()) return;
    cellOf(event.target);
    render();
    root.focus();
  });
  rows.addEventListener('dblclick', event => {
    if (naming !== null || readOnly()) return;
    const part = cellOf(event.target);
    if (adding) startNaming(null, '');
    else if (part?.dataset.column === 'value') editValue();
    else void copy();
  });

  reveal.addEventListener('click', () => {
    revealed = !revealed;
    render();
  });
  rename.addEventListener('click', () => void renameEntry());
  remove.addEventListener('click', () => void deleteEntry());

  void load().then(() => root.focus());

  return {
    element: root,
    refresh: async () => {
      if (dialog === null && naming === null && vault.find(path) !== undefined) await load();
    },
  };
}
