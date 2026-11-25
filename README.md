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
  commit and push at exit.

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

| Keys | |
| --- | --- |
| Ctrl+E / Ctrl+F | files / search (names and non-sensitive values) |
| typing in the file tree | jumps to the item starting with the text |
| → ← ↑ ↓ | open folders and entries, go back, move |
| Enter on a property name | copies its value for 10 seconds |
| → then Enter on a value | edits it (Ctrl+Enter or Ctrl+S saves, Esc cancels) |
| F2 | renames the property |
| Shift+arrows | move a property, nest it deeper or shallower |
| the last row | adds a property |
| Ctrl+R | shows or hides sensitive values |
| Del | deletes the entry |
| Ctrl+L / Ctrl+Q | lock / quit |

Commands, typed after `/`: `/add name`, `/edit [editor]`, `/rename name`,
`/rm`, `/export path`, `/web`, `/lock`, `/quit`, `/help`. `***` in a value
becomes a generated password.

## Entries

An entry is YAML: properties, nested properties and multi-line values.

```yaml
user: tom
password: '*Xq4%rT8...'
url: https://example.com
notes: |-
  Recovery codes are in the safe.
```

- A property whose name contains `password`, `secret` or `token` is
  sensitive: its value is masked on screen and never searched.
- Text that is not YAML (UTF-8 or ANSI, no control characters other than tabs
  and line breaks) is shown as it is, read-only, with the line and reason YAML
  parsing fails. Anything else is binary. Both can be exported (`/export` in
  the terminal app, Download in the browser).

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
