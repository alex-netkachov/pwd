// The local pwd server's API. Everything it sends and receives is
// encrypted: names are Base64Url ciphertext and contents are ciphertext.

export interface Listed {
  /** Encrypted path segments. */
  path: string[];
  folder: boolean;
}

export class ConflictError extends Error {
  constructor() {
    super('The entry changed since it was opened.');
  }
}

export class Api {
  readonly #token: string;

  constructor(token: string) {
    this.#token = token;
  }

  async #fetch(path: string, init: RequestInit = {}): Promise<Response> {
    const headers = new Headers(init.headers);
    headers.set('Authorization', `Bearer ${this.#token}`);
    const response = await fetch(`/api/${path}`, { ...init, headers, cache: 'no-store' });
    if (response.status === 409) {
      throw new ConflictError();
    }
    if (!response.ok) {
      throw new Error(`${response.status} ${await response.text()}`);
    }
    return response;
  }

  /** The contents of `pwd.json`, or null when the folder has no vault. */
  async config(): Promise<Uint8Array | null> {
    try {
      const response = await this.#fetch('config');
      return new Uint8Array(await response.arrayBuffer());
    } catch (e) {
      if (e instanceof Error && e.message.startsWith('404')) {
        return null;
      }
      throw e;
    }
  }

  async list(): Promise<Listed[]> {
    return (await this.#fetch('list')).json();
  }

  /** The file's bytes and its version, for writing it back. */
  async read(path: string[]): Promise<{ bytes: Uint8Array; version: string }> {
    const response = await this.#fetch(`file/${path.join('/')}`);
    return {
      bytes: new Uint8Array(await response.arrayBuffer()),
      version: response.headers.get('ETag') ?? '',
    };
  }

  /**
   * Writes a file: over `version` when given (a conflict when the file has
   * changed since), or only when it does not exist yet when `version` is
   * null. Returns the new version.
   */
  async write(path: string[], bytes: Uint8Array, version: string | null): Promise<string> {
    const headers: Record<string, string> =
      version === null ? { 'If-None-Match': '*' } : { 'If-Match': version };
    const response = await this.#fetch(`file/${path.join('/')}`, {
      method: 'PUT',
      headers,
      body: new Uint8Array(bytes),
    });
    return response.headers.get('ETag') ?? '';
  }

  async delete(path: string[]): Promise<void> {
    await this.#fetch(`file/${path.join('/')}`, { method: 'DELETE' });
  }

  async move(from: string[], to: string[]): Promise<void> {
    await this.#fetch('move', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ from, to }),
    });
  }

  /**
   * Calls `changed` whenever the vault changes, until the page closes.
   * EventSource cannot send the token, so the event stream is read with
   * fetch.
   */
  async watch(changed: () => void): Promise<void> {
    for (;;) {
      try {
        const response = await this.#fetch('events');
        const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
        let first = true;
        for (;;) {
          const { value, done } = await reader.read();
          if (done) {
            break;
          }
          if (value.includes('data:')) {
            // the first event is the current state, not a change
            if (!first) {
              changed();
            }
            first = false;
          }
        }
      } catch {
        // the server stopped or restarted; try again shortly
      }
      await new Promise(resolve => setTimeout(resolve, 2000));
    }
  }
}
