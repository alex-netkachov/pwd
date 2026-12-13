# pwd

`pwd` is a cross-platform password manager for the terminal and the browser.

It keeps passwords, keys and notes in AES-encrypted files, one file per
entry, in an ordinary folder that you can sync with git.

- **Encrypted names and contents**: AES-256 with a key derived from your
  password (PBKDF2-SHA256, 600,000 rounds).
- **Terminal app**: a full-screen text UI with a file tree, search,
  copying to the clipboard and in-place editing.
- **Web app**: the same vault in the browser, served on `127.0.0.1` by the
  same program. The browser decrypts with WebAssembly; the password and the
  key never leave the page.
- **Portable**: one executable for Windows, macOS or Linux, with the web
  app built in.
- **History**: run it in a git clone and it offers to pull at start and to
  commit and push at exit. Only vault files are committed: anything else in
  the folder (an export, notes) is listed and left out.

The design, the security model and the roadmap are in
[docs/vision.md](docs/vision.md).

## Build

You need [Rust](https://rustup.rs/), [Node.js](https://nodejs.org/) and the
WebAssembly tools:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # same as the wasm-bindgen crate
```

Build the web app, then the executable, which embeds it:

```sh
cd web
npm install
npm run build
cd ..
cargo build --release
```

The executable is `target/release/pwd` (`pwd.exe` on Windows). Without the
web app built, `pwd` still works; `/web` then shows a page saying how to
build it.

## Run

In the folder that holds (or will hold) your vault:

```sh
pwd            # the terminal app
pwd serve      # only the web app; prints the address to open
```

A folder without `pwd.json` becomes a new vault after you confirm the
password.

`pwd` is also a shell built-in (and a PowerShell alias of `Get-Location`),
so start the executable by its path, for example `./pwd` or
`C:\Tools\pwd.exe`, or give it another name on your `PATH`.

## Terminal app

The keys depend on what has the focus; the bindings are a table in
`crates/cli/src/keymap.rs`.

| Everywhere | |
| --- | --- |
| Ctrl+F | search (names and non-sensitive values) |
| Tab / Shift+Tab | move between the bar on the left (↑ files, ↓ search), the list and the entry |
| Ctrl+L / Ctrl+Q | lock / quit (Ctrl+C quits too, except in an entry) |
| /help | the keys as a table; Esc closes it |

| File list | |
| --- | --- |
| typing | jumps to the item starting with the text |
| → ← ↑ ↓ | open and close folders, go to the parent, move |
| Enter | opens the entry |
| PgUp / PgDn | move a page |
| Del | deletes the entry |

A YAML entry is a read-only tree:

| YAML entry | |
| --- | --- |
| ↑ ↓ / PgUp / PgDn | move between properties |
| → ← | move along the selected row: its name, its value, then the action icons at its right: `+` add a property after this one, `…` more (move, rename, show, delete) |
| Enter | runs what is selected: renames on the name, edits on the value, opens or closes a property holding others |
| ← on the name | closes it, or goes to the parent |
| Ctrl+C | copies the value for 10 seconds |
| Ctrl+E | edits the value (Ctrl+Enter or Ctrl+S saves, Esc cancels); on the last row, adds a property |
| Ctrl+R | on a secret, or anything under one: shows or hides that secret |
| F2 | renames the property |
| Shift+↑ / Shift+↓ | move the property, with what it holds, past the sibling before or after it |
| Shift+→ / Shift+← | make it the last child of the sibling before it / put it after its parent |
| Esc | back to the list |

Text that is not YAML is read-only too:

| Text | |
| --- | --- |
| arrows / Home / End / PgUp / PgDn | move the cursor |
| Ctrl+E | edits the text; while editing, Ctrl+E goes back to reading and asks to save changes |
| Ctrl+S / Esc | while editing: save / cancel |
| Ctrl+R | shows or hides the masked secrets |

Commands, typed after `/`: `/add name`, `/edit [editor]`, `/rename name`,
`/rm`, `/export path`, `/web`, `/lock`, `/quit`, `/help`. `/add name` creates
the entry and goes into it to type its first property; Esc before that drops
it. A value of just `***` becomes a generated password.

## Entries

An entry is YAML: properties, nested properties and multi-line values.

```yaml
user: tom
password: '*Xq4%rT8...'
url: https://example.com
notes: |-
  Recovery codes are in the safe.
```

- A property is sensitive when its name contains `password`, `passwd`,
  `passphrase`, `passcode`, `secret`, `token` or `credential`, or has `pin`,
  `pwd`, `cvv`, `cvc`, `key` or `otp` as a word, in any case.
  Its value and everything under it (nested properties, list items,
  continuation lines, a multi-line value) are masked on screen and never
  searched; so is an inline `{...}` value that names a secret, and a secret
  line inside a multi-line note. Ctrl+R shows one secret, only while its
  entry is open.
- Text that is not YAML (UTF-8 or ANSI, no control characters other than tabs
  and line breaks) is shown as it is, read-only, with the line and reason YAML
  parsing fails. On a line whose part before the first `:` is sensitive, the
  rest of the line and the more indented lines after it are masked. Anything
  else is binary. Both can be exported (`/export` in the terminal app,
  Download in the browser); `/export` refuses a target inside the vault
  folder, so a decrypted copy is never synced.
- Locking (Ctrl+L, `/lock` or 5 minutes idle) drops the key, the decrypted
  names and texts, and clears a copied value; unlocking derives the key from
  the password again. The password itself is not kept.

## File format

The format is the one of the original C# version of `pwd`, so existing
vaults open unchanged:

- `pwd.json` holds an 8-byte salt and a 16-byte IV.
- The key is PBKDF2-HMAC-SHA256 of the password, 600,000 rounds.
- Names and contents are AES-256-CBC with PKCS7 padding; each path segment
  is the Base64Url of its encrypted name.

A stronger format (authenticated encryption, a fresh nonce per file) is
planned; see [docs/vision.md](docs/vision.md).

## Development

```sh
cargo test          # all crates
cargo clippy --all-targets
cd web && npm run check
```

| Crate | |
| --- | --- |
| `crates/core` | file format, encryption, and the entry rules (no I/O) |
| `crates/store` | encrypted files on disk |
| `crates/vault` | plain names over core and store |
| `crates/server` | the local web server (no keys) |
| `crates/cli` | the `pwd` executable |
| `crates/wasm` | core for the browser |
| `web/` | the web app |

## Motivation

Over the years, I have come up with a list of requirements for password
management software:

- It should be secure, obviously, but not just secure — understandably
  secure. What it does, apart from using time-proven algorithms, should be
  simple enough to understand.
- It should be portable; no installation required. Just copy it around,
  and it should work.
- It should be truly cross-platform: it must run on Windows, Linux, and
  Mac with the same user experience.
- It should maintain a history of changes. This history doesn't need to
  be immediately accessible, but it should be possible to trace things
  backward if something goes wrong.
- It should be decentralized. I use several Windows and Mac machines
  simultaneously and would like to make changes and merge them without
  hassle.
- Its data format should be human-readable and manually manageable if
  necessary.
- It should be open-source, so that I am never compelled to switch because
  someone decided to retire the product.

`pwd` started as a few scripts around git and OpenSSL and grew into this
tool.
