import { el } from './dom.ts';

export interface ValueDialogEvents {
  /** Ctrl+Enter, Ctrl+S or Save: the dialog has closed. */
  save(value: string): Promise<void>;
  /** The dialog has closed, saved or not. */
  closed(): void;
}

/**
 * Edits a property's value over the page, multi-line. The text is cleared
 * from the textarea when it closes.
 */
export function valueDialog(name: string, value: string, events: ValueDialogEvents): HTMLDialogElement {
  const dialog = el('dialog', 'pwd-dialog');
  const heading = el('h3', undefined, name);
  const area = el('textarea', 'pwd-textarea');
  area.value = value;
  area.spellcheck = false;
  area.rows = Math.min(16, Math.max(4, value.split('\n').length + 1));
  const footer = el('div', 'pwd-dialog-footer');
  const hint = el('span', 'pwd-hint', 'Ctrl+Enter saves · Esc cancels · *** generates a password');
  const ok = el('button', 'pwd-button', 'Save');
  const cancel = el('button', 'pwd-button', 'Cancel');
  footer.append(hint, ok, cancel);
  dialog.append(heading, area, footer);
  document.body.append(dialog);

  const close = () => {
    area.value = '';
    dialog.remove();
    events.closed();
  };
  const commit = async () => {
    const edited = area.value;
    close();
    await events.save(edited);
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
  return dialog;
}
