# R24 Web app

The web app opens the vault in the browser: the page derives the key and
decrypts with `pwd-core` compiled to WebAssembly, and the password and the key
never leave the page.

## Implementation

- [R25 Entries in the browser][R25]
- [T19 Web app compiles][T19]

[R25]: <R25 Entries in the browser.md>
[T19]: <tests/T19 Web app compiles.md>

## Status

- Result: PASS
- Updated: 2026-12-13T02:41:35.141Z
