# R1 pwd password manager

`pwd` is a password manager for the terminal and the browser. It keeps
passwords, keys and notes in encrypted files, one file per entry, in an ordinary
folder that can be synced with git. Passwords are decrypted only in the client
in use, the terminal app or the browser tab, never in the server. The design,
the security model and the roadmap are in [the vision][VIS].

These requirements describe what is built now: the v1 format of the C# version,
the terminal app, the local server and the web app (phases 1 to 4 of the
roadmap). The v2 format and `pwd migrate` (phase 5) are not part of them yet.

[VIS]: ../docs/vision.md

## Implementation

- [R2 Vault format v1][R2]
- [R5 Vault][R5]
- [R8 Entries][R8]
- [R14 Terminal app][R14]
- [R20 Local server][R20]
- [R24 Web app][R24]

[R2]: <format/R2 Vault format v1.md>
[R5]: <vault/R5 Vault.md>
[R8]: <entries/R8 Entries.md>
[R14]: <terminal/R14 Terminal app.md>
[R20]: <server/R20 Local server.md>
[R24]: <web/R24 Web app.md>

## Status

- Result: PASS
- Updated: 2026-12-13T02:43:56.773Z
