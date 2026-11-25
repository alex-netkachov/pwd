// The unlocked vault in the page: plain names over the server's encrypted
// files. Decryption happens here, in WebAssembly.

import { Api, type Listed } from './api.ts';
import * as pwd from './wasm/pwd_wasm.js';

export interface Item {
  /** Plain path segments. */
  path: string[];
  /** Encrypted path segments, as on disk. */
  encrypted: string[];
  folder: boolean;
}

export interface Entry {
  text: string;
  version: string;
}

export class WrongPassword extends Error {
  constructor() {
    super('Wrong password.');
  }
}

/** The entry is text, but not YAML: it can be viewed and downloaded. */
export class TextEntry extends Error {
  constructor(
    readonly text: string,
    /** Why it is not YAML. */
    readonly reason: string,
    readonly version: string,
  ) {
    super(`Not a YAML entry: ${reason}.`);
  }
}

/** The entry decrypts, but is not text: it can only be downloaded. */
export class BinaryEntry extends Error {
  constructor(
    readonly size: number,
    readonly version: string,
  ) {
    super(`Binary file, ${size} bytes.`);
  }
}

export class NoVault extends Error {
  constructor() {
    super('This folder has no vault yet. Create it with the pwd terminal app.');
  }
}

/** Derives the v1 key with the browser's PBKDF2, much faster than WebAssembly. */
async function deriveKey(password: string, salt: Uint8Array): Promise<Uint8Array> {
  const material = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(password),
    'PBKDF2',
    false,
    ['deriveBits'],
  );
  const bits = await crypto.subtle.deriveBits(
    { name: 'PBKDF2', salt: new Uint8Array(salt), iterations: pwd.pbkdf2Rounds(), hash: 'SHA-256' },
    material,
    256,
  );
  return new Uint8Array(bits);
}

export function display(path: readonly string[]): string {
  return `/${path.join('/')}`;
}

export function isHidden(name: string): boolean {
  return name.startsWith('.') || name.startsWith('_');
}

export class Vault {
  readonly api: Api;
  readonly #session: pwd.Session;
  items: Item[] = [];
  /** Names that did not decrypt with this password. */
  undecryptable = 0;
  /** What search looks at, per entry (see `searchable` in pwd-entry). */
  readonly #index = new Map<string, string>();

  private constructor(api: Api, session: pwd.Session) {
    this.api = api;
    this.#session = session;
  }

  static async unlock(api: Api, password: string): Promise<Vault> {
    await pwd.default();
    const config = await api.config();
    if (config === null) {
      throw new NoVault();
    }
    const key = await deriveKey(password, pwd.configSalt(config));
    const session = pwd.Session.fromKey(config, key);
    key.fill(0);

    const listed = await api.list();
    const roots = listed.filter(l => l.path.length === 1).map(l => l.path[0]);
    if (session.check(roots) === 'wrong') {
      session.free();
      throw new WrongPassword();
    }
    const vault = new Vault(api, session);
    await vault.reload(listed);
    return vault;
  }

  /** Lists the vault again and rebuilds the search index. */
  async reload(listed?: Listed[]): Promise<void> {
    listed ??= await this.api.list();
    const items: Item[] = [];
    let undecryptable = 0;
    for (const entry of listed) {
      const path = entry.path.map(name => this.#session.decryptName(name));
      if (path.some(name => name === undefined)) {
        undecryptable += 1;
        continue;
      }
      items.push({ path: path as string[], encrypted: entry.path, folder: entry.folder });
    }
    items.sort((a, b) => display(a.path).localeCompare(display(b.path)));
    this.items = items;
    this.undecryptable = undecryptable;

    this.#index.clear();
    await Promise.all(
      items
        .filter(item => !item.folder)
        .map(async item => {
          try {
            const { text } = await this.read(item.path);
            this.#index.set(display(item.path), pwd.searchable(text));
          } catch {
            // an entry that cannot be read is not searchable
          }
        }),
    );
  }

  encrypt(path: readonly string[]): string[] {
    return path.map(name => this.#session.encryptName(name));
  }

  find(path: readonly string[]): Item | undefined {
    const key = display(path);
    return this.items.find(item => display(item.path) === key);
  }

  /** A YAML entry; throws `TextEntry` for other text and `BinaryEntry` for anything else. */
  async read(path: readonly string[]): Promise<Entry> {
    const { bytes, version } = await this.api.read(this.encrypt(path));
    const plain = this.#session.decryptBytes(bytes);
    try {
      if (!pwd.isYaml(plain)) {
        const reason = pwd.notYaml(plain);
        const text = pwd.textOf(plain);
        if (reason !== undefined && text !== undefined) throw new TextEntry(text, reason, version);
        throw new BinaryEntry(plain.length, version);
      }
      return { text: new TextDecoder('utf-8', { fatal: true }).decode(plain), version };
    } finally {
      plain.fill(0);
    }
  }

  /** An entry's decrypted bytes, whatever they hold; for downloading. */
  async readBytes(path: readonly string[]): Promise<Uint8Array> {
    const { bytes } = await this.api.read(this.encrypt(path));
    return this.#session.decryptBytes(bytes);
  }

  /** Writes an entry; `version` null creates it. Returns the new version. */
  async write(path: readonly string[], text: string, version: string | null): Promise<string> {
    const updated = await this.api.write(this.encrypt(path), this.#session.encrypt(text), version);
    this.#index.set(display(path), pwd.searchable(text));
    if (this.find(path) === undefined) {
      await this.reload();
    }
    return updated;
  }

  async delete(path: readonly string[]): Promise<void> {
    await this.api.delete(this.encrypt(path));
    await this.reload();
  }

  async move(from: readonly string[], to: readonly string[]): Promise<void> {
    await this.api.move(this.encrypt(from), this.encrypt(to));
    await this.reload();
  }

  /**
   * Entries whose path or searchable text matches, with the first
   * matching line as a hint. Secret values are never searched.
   */
  search(matches: (text: string) => boolean): { path: string[]; detail?: string }[] {
    const found: { path: string[]; detail?: string }[] = [];
    for (const item of this.items) {
      if (item.folder || item.path.some(isHidden)) {
        continue;
      }
      const text = this.#index.get(display(item.path)) ?? '';
      const line = text.split('\n').find(matches);
      if (matches(item.path.join('/')) || line !== undefined) {
        found.push({ path: item.path, detail: line });
      }
    }
    return found;
  }
}
