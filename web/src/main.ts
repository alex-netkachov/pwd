// The page: unlock, then the editor with the vault app.
//
// The server's token comes in the address (`#token=…`) and is moved to
// session storage, so locking (which reloads the page) does not lose it.
// The password and the key stay in this page.

import { createEditorHost, type Editor } from 'asljs-ui-editor';

import { Api } from './api.ts';
import { APP_ICON, lock, vaultPlugin } from './plugin.ts';
import './style.css';
import { Vault } from './vault.ts';

const TOKEN_KEY = 'pwd-token';
const LOCK_AFTER_MS = 5 * 60 * 1000;

function token(): string | null {
  const given = new URLSearchParams(location.hash.slice(1)).get('token');
  try {
    if (given !== null) {
      sessionStorage.setItem(TOKEN_KEY, given);
      history.replaceState(null, '', location.pathname);
    }
    return sessionStorage.getItem(TOKEN_KEY) ?? given;
  } catch {
    return given;
  }
}

/** Locks after a while without a key press or a click. */
function lockWhenIdle(): void {
  let last = Date.now();
  for (const name of ['keydown', 'pointerdown', 'wheel']) {
    addEventListener(name, () => (last = Date.now()), { capture: true, passive: true });
  }
  setInterval(() => {
    if (Date.now() - last > LOCK_AFTER_MS) lock();
  }, 5000);
}

async function main(): Promise<void> {
  const form = document.querySelector<HTMLElement>('#unlock')!;
  const button = document.querySelector<HTMLButtonElement>('#unlock-button')!;
  const input = document.querySelector<HTMLInputElement>('#password')!;
  const message = document.querySelector<HTMLElement>('#unlock-message')!;
  const editor = document.querySelector<Editor>('#editor')!;

  const secret = token();
  if (secret === null) {
    message.textContent = 'Open pwd from the terminal app (/web), which gives this page its address.';
    input.disabled = true;
    return;
  }
  const api = new Api(secret);

  const unlock = async (): Promise<void> => {
    if (button.disabled) return;
    button.disabled = true;
    message.textContent = 'Unlocking…';
    try {
      const vault = await Vault.unlock(api, input.value);
      input.value = '';
      form.remove();
      editor.hidden = false;

      const plugin = vaultPlugin(vault);
      // no storageKey: nothing about the vault is kept in the browser;
      // no navigation: entry names never appear in the address
      await createEditorHost(
        editor,
        [
          {
            id: 'pwd',
            title: 'pwd',
            icon: APP_ICON,
            projects: [{ id: 'vault', title: 'Vault', base: '/' }],
            factory: plugin.factory,
          },
        ],
        { navigation: false },
      );
      void api.watch(() => void plugin.changed());
      lockWhenIdle();
    } catch (e) {
      message.textContent = (e as Error).message;
      input.value = '';
      input.focus();
      button.disabled = false;
    }
  };
  button.addEventListener('click', () => void unlock());
  input.addEventListener('keydown', event => {
    if (event.key === 'Enter') void unlock();
  });
}

void main();
