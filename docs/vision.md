# pwd — Vision

2026-11-04 · Alex

Living version: <https://claude.ai/artifact/2QBjzcaBeMsKp5pxpDH3oZ>

## Purpose and principles

pwd becomes a Rust password manager with a zero-knowledge design: passwords are decrypted only in the client you use, never in the server. It keeps today's model of one encrypted file per entry, synced with git, and adds a local web app served on `127.0.0.1` next to the terminal app.

The principles carry over from the original project:

- **Understandably secure.** Well-known algorithms, a small and readable core, and a documented file format.
- **Zero-knowledge server.** The server stores and syncs ciphertext only. It never receives the master password or any key.
- **Portable.** One self-contained binary per platform, nothing to install. The web app and its WebAssembly are embedded in it.
- **Cross-platform.** Windows, macOS, Linux and Raspberry Pi (aarch64), with the same experience everywhere.
- **History and decentralisation.** Every change is a git commit, and several machines can edit and merge.
- **Open, recoverable format.** A specification and test vectors, so the data stays readable without this tool.
- **Programmable.** The core is a library with a clear API that the terminal app, the server and the browser all use.

## Security model

For now the server runs on the same machine and listens only on `127.0.0.1`. The threats are other software on that machine and other websites open in the same browser; the web app still decrypts in the browser, and neither the password nor any key is ever sent to the server, even though it is local.

| Threat | Protected? | How |
| --- | --- | --- |
| Another website in the browser calling the local API | Yes | Random token per start, required on every call; `Host` and `Origin` checks block DNS rebinding; no CORS headers |
| Another device on the network | Yes | The server listens on `127.0.0.1` only |
| Stolen disk, backup or leaked git remote | Yes | Files are encrypted; the key exists only in client memory |
| Offline guessing of the master password | Partly | Slow key derivation; strength depends on the password |
| Modified files in the vault or the git remote | v2 only | v1 has no authentication tag; v2 uses AES-GCM and AES-SIV |
| Malware running as your user | No | It can read the browser's or the terminal's memory; out of scope for any password manager |

### Key handling

- The master password and derived keys never leave the client: the browser tab or the terminal app. They are cleared from memory on lock (`zeroize`), on idle timeout and when the tab or process closes.
- The server hands the browser a random token at start, in the printed URL `http://127.0.0.1:PORT/#token=…`, and rejects any request without it.
- The web code is embedded in the `pwd` binary you run, so it is as trusted as the terminal app.

### Local web hardening

- Strict Content Security Policy, no third-party resources, Subresource Integrity on scripts and the wasm.
- A random port by default; nothing listens while the web UI is not in use, and the server stops with the REPL.

## Architecture

Five Rust crates and one web app make up the system, and the encryption code runs only in the two clients.

```
 Browser                              Terminal app (pwd)
 ┌─────────────────────────────┐      ┌─────────────────────────────┐
 │ Web UI (SPA)                │      │ REPL                        │
 │ core.wasm   ◄── holds key   │      │ core (native) ◄── holds key │
 │ HttpStore                   │      │ FolderStore (vault on disk) │
 └──────▲──────────┬───────────┘      └──────────────┬──────────────┘
        │          │ ciphertext + token               │ /web starts it,
 serves │          │ over 127.0.0.1                   │ same process
 web app│          ▼                                  ▼
 + wasm ┌─────────────────────────────────────────────────────────────┐
        │ pwd serve on 127.0.0.1: no keys, no password                │
        │ Static files · File API · Token check · Git sync            │
        │ Vault folder: pwd.json + encrypted files (ciphertext only)  │
        └──────────────────────────────┬──────────────────────────────┘
                                       │ push / pull
                                       ▼
                                Git remote (ciphertext only)
```

The browser and the terminal app run the same `core` code, one compiled to WebAssembly and one native. The server only moves ciphertext between them, the vault folder and the git remote.

| Crate | Role | Runs in |
| --- | --- | --- |
| `core` | File format (v1, later v2), key derivation, encrypt and decrypt names and content, password check, `zeroize`; and the entry rules (`core::entry`): YAML, other text or binary, sensitive properties, masking, search text, property editing, password generator. No I/O. | Terminal app, browser |
| `store` | `Store` trait over opaque (encrypted) names and bytes: `FolderStore` (local files, atomic writes, never replaces `pwd.json`) and later `HttpStore`. No crypto. | Terminal app, server, browser |
| `vault` | Plain-path API (`list`, `read`, `write`, `rename`, `delete`) combining `core` and a `Store`; opening, creating and password check | Terminal app, browser |
| `core-wasm` | `wasm-bindgen` wrapper exposing `core` and `HttpStore` to the web app | Browser |
| `server` | `axum`: embedded static files, file API, token check, git sync. No dependency on `core`'s crypto. | Same machine, `127.0.0.1` |
| `cli` | The `pwd` binary: REPL, clipboard, editor, and the `serve` and `migrate` subcommands | Any machine |
| `web` (not a crate) | The SPA, built and embedded into the `pwd` binary | Browser |

### Running it

- `pwd` in the vault folder starts the text UI; `/web` starts the server in the same process and opens the browser with the token URL.
- One binary per platform (Windows, macOS, Linux) with the web app embedded.
- Nothing listens while the web UI is not in use.

## Features

The terminal app keeps everything the former C# app did. The web app covers daily use, and the server is storage and sync only.

### Terminal app (`pwd`)

- Full-screen text UI (`ratatui`): a narrow activity bar on the far left (files ≡, search ⌕), the left panel, the selected entry on the right, then a separator, the command prompt, a separator and a status line.
- Files view (Ctrl+E, the default): the folder tree; typing jumps to the item starting with the typed text, with a hint at the bottom of the list.
- Search view (Ctrl+F): a search box over the matches from all folders. It searches entry names, property names and values, but never the values of sensitive properties.
- In an entry, Enter on a property name copies its value (passwords included, masked on screen); → then Enter opens a multi-line value editor over the panels (Ctrl+Enter or Ctrl+S saves, Esc cancels; multi-line values are stored as `|-` blocks). F2 renames a property, Shift+arrows move and nest it, and the last row adds one. `***` generates a password.
- Every input supports cursor movement (←/→, Home/End, Ctrl+←/→, Ctrl+W, Ctrl+U) and measures wide characters correctly.
- A few commands, typed after `/`: `/add`, `/edit` (in `$EDITOR`, through a temporary file with restricted permissions), `/rename`, `/rm`, `/lock`, `/quit`, `/help`.
- Copies to the clipboard and clears it after 10 seconds (`arboard`, works on macOS too).
- Lock after 5 minutes without a key press, unlocked with the password.
- Password check at startup: a wrong password is refused, not shown as an empty vault.
- New vaults: the password is confirmed before `pwd.json` is written.
- `/web`: starts the local server and opens the browser; `pwd serve` runs the server alone.
- `pwd migrate`: converts a v1 vault to v2.

### Web app

- Built on the asljs editor shell (`asljs-ui-editor`): the activity bar with the file tree, the editor's search, entries in tabs. Source in `web/`, bundled with Vite and embedded in the `pwd` binary.
- Unlock with the master password: the page derives the key with the browser's Web Crypto PBKDF2 and decrypts with `pwd-core` compiled to WebAssembly (`crates/wasm`). The password and the key never leave the page.
- Entries work as in the terminal app: Enter on a name copies the value (cleared after 10 seconds), Enter on a value opens a multi-line editor (Ctrl+Enter saves, Esc cancels), F2 renames, Shift+arrows move and nest, the last row adds a property, `***` generates a password, Alt+R shows passwords (Ctrl+R reloads the page in browsers).
- Search covers names, property names and non-secret values.
- Changes made in the terminal app appear in the page, and the other way round.
- Locks after 5 minutes without input, or with the lock icon: the page reloads, so nothing decrypted survives.
- Nothing about the vault is stored in the browser, and entry names never appear in the address.

### Server (`pwd serve`)

- Listens on `127.0.0.1` only, on a random port by default.
- Serves the embedded web app and its WebAssembly.
- Encrypted-file API: list, get, put, delete, move, all on opaque Base64Url names.
- Token check on every request; `Host` and `Origin` checks; no CORS headers.
- Runs in the same process as the REPL and shares its vault; changes are pushed to the browser as events (Server-Sent Events).
- Optimistic concurrency: each file carries a version, and a write against an old version is rejected, so the REPL and the browser cannot silently overwrite each other.
- Git: a commit per change; pull at start, push at exit and on request.

### Shared rules

- Entries are YAML: `key: value` properties, nested properties, and multi-line values as `|-` blocks, read by a small built-in parser.
- A property is sensitive when its name contains `password`, `secret` or `token` (any case): its value is masked on screen (also every line of a multi-line value) and never searched.
- Text that is not a YAML entry (UTF-8 or ANSI without control characters other than tabs and line breaks, but not a mapping of properties) is shown as it is, read-only, with the first wrong line and the reason. Any other content is binary: it is shown as "binary, N bytes". Both can only be exported (`/export path` in the terminal app, Download in the browser). Values the apps write are quoted when YAML would otherwise misread them, so entries stay valid YAML.
- These rules live in `pwd-core` (`core::entry`), so the terminal app and the browser apply exactly the same ones.
- Names and folders starting with `.` or `_` are hidden by default, as today.
- Secrets never appear in logs.

## Data format

The first Rust release reads and writes the existing v1 format byte for byte, so it opens today's vault unchanged. v2 follows, with a one-time `pwd migrate`.

### v1 (current C# format, kept for compatibility)

| Part | v1 |
| --- | --- |
| Vault config | `pwd.json`: `{"Cipher":{"InitialisationData":"<base64 of 24 bytes>"}}` = 8-byte salt + 16-byte IV |
| Key derivation | PBKDF2-HMAC-SHA256, 600,000 iterations, 32-byte key |
| Cipher | AES-256-CBC, PKCS7 padding, the same IV for every file and name |
| File names | Base64Url (`+`→`-`, `/`→`_`, `=` padding kept) of the encrypted name; one per path segment |
| File content | Raw binary ciphertext of the UTF-8 text |
| Folders | Real directories with encrypted names |

Known v1 weaknesses:

- The shared IV reveals when two entries, or two names, start with the same 16 bytes.
- No authentication tag: a modified file is not detected, and a wrong password is noticed only by luck.
- Not compatible with the scripts in `scripts/` or with plain OpenSSL, despite the current README.

### v2 (target)

| Part | v2 |
| --- | --- |
| Vault config | `pwd.json` with `"Version": 2`, the KDF parameters and salts, and a key-check value |
| Key derivation | Argon2id (preferred) or PBKDF2-SHA256; parameters stored, so they can be raised later |
| Keys | HKDF from the master key: content key, name key, auth key |
| Content | AES-256-GCM, random 12-byte nonce per write, stored before the ciphertext |
| Names | AES-SIV: deterministic, so names can be looked up, and authenticated |
| Wrong password | Detected by the key-check value before anything is read |

So that storage never has to be trusted, v2 also binds each file's content to its encrypted name (as associated data), so the server cannot swap two entries. A client-signed vault manifest with a version counter lets clients detect rolled-back or hidden files.

### Migration

1. `pwd migrate` requires a clean git working tree, so the old state is one commit away.
2. It decrypts every v1 file and name, writes the v2 version, and verifies each one decrypts back to the same text.
3. It replaces `pwd.json` last, then commits.
4. The app detects the version from `pwd.json` and handles both, so old clones keep working until they pull.

## Roadmap

The work runs in five phases, each closed by a gate. Phase 1 starts now, and the format changes only in phase 5.

1. **core on the v1 format** — `core` crate reads and writes v1 byte for byte: `pwd.json`, PBKDF2, AES-256-CBC, Base64Url names. Test vectors generated by the C# code; password check without a format change.
   - *Gate:* Rust and C# produce identical bytes for every test vector.
2. **Terminal app** — `store` with `FolderStore`, `cli` REPL with today's commands, clipboard, `$EDITOR`, idle lock. Review fixes: confirm before writing `pwd.json`, never overwrite it, atomic saves, no secrets in logs.
   - *Gate:* daily use on the real vault; the C# app is retired.
3. **Server** — `pwd serve` on `127.0.0.1`: file API, token check, git commit and push, file versions. Started from the terminal app with `/web`, same process and vault; change events to the browser.
   - *Gate:* the REPL and the browser work on the same vault at once.
4. **Web app** — `core-wasm` and the SPA, embedded in the binary: unlock, browse, search, copy, edit, generator. Strict CSP, Subresource Integrity, idle lock.
   - *Gate:* everyday use works in the desktop browser.
5. **Format v2** — AES-256-GCM content, AES-SIV names, HKDF key split, key-check value, versioned `pwd.json`. `pwd migrate` with verification; both versions readable during the switch.
   - *Gate:* the real vault is migrated and verified on every machine.

Each phase ships something usable on its own: after phase 2 the Rust terminal app replaces the C# one, and phases 3 and 4 add the local server and the browser without touching the file format.

## Non-goals and open questions

Non-goals:

- Multi-user sharing or per-entry permissions: one vault, one owner.
- Remote access for now: the server listens on `127.0.0.1` only.
- A hosted cloud service.
- Browser extension autofill.
- Keeping the Avalonia GUI in `pwd/`: the web app replaces it.
- Changing the format before Rust v1 works.

Open questions:

- [ ] Terminal UI style: line-based REPL (`rustyline`, like today) or full-screen (`ratatui`)?
- [ ] Web framework for the SPA: Svelte, Solid, or plain TypeScript?
- [ ] v2 key derivation: Argon2id, or PBKDF2 so the browser's built-in crypto can run it fast?
- [x] Where the code lives: this repository; the C# app was removed (it remains in the git history).
- [ ] Git conflicts between machines: merge automatically when different files changed, and ask otherwise?

Later: an always-on server, for example a Raspberry Pi. Ideas already discussed: Tailscale-only access, a hardened and sandboxed service, signed releases with a `pwd verify-server` check, secure boot with dm-verity, and a signed-loader browser extension that runs only code signed with an offline key. The design keeps this open, because the server never needs keys.
