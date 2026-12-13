# R10 Sensitive properties

A property is sensitive when its name contains `password`, `passwd`,
`passphrase`, `passcode`, `secret`, `token` or `credential`, or has `pin`,
`pwd`, `cvv`, `cvc`, `key` or `otp` as a word, in any case. Its
value and everything under it (nested properties, list items, continuation
lines, a multi-line value with any header) are masked on screen and never
searched; so is an inline flow value (`{...}`, `[...]`) naming a secret, and a
secret line inside another property's multi-line value. In text that is not a
YAML entry, a line whose part before the first `:` is sensitive is masked after
that `:`, and so are the more indented lines after it. A reveal holds only for
the entry it was made in, while it has the focus; previews are always masked.

## Implementation

- [T7 Sensitive properties][T7]

[T7]: <tests/T7 Sensitive properties.md>

## Status

- Result: PASS
- Updated: 2026-12-13T02:43:09.751Z
