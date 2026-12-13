# R19 Lock and quit

The app locks after 5 minutes without a key press or on request. Locking drops
the key, every decrypted name and text and the last message, and clears a
copied value still on the clipboard; only a salted hash of the key is kept, so
unlocking derives the key from the password again and checks it, also for an
empty vault. The password itself is never kept.

## Implementation

- [T15 Lock and quit][T15]

[T15]: <tests/T15 Lock and quit.md>

## Status

- Result: PASS
- Updated: 2026-12-13T02:40:28.732Z
