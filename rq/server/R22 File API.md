# R22 File API

The server lists, reads, writes, deletes and moves encrypted files by their
opaque names, rejects a write against an old version, and never reaches outside
the vault folder: every path segment must be an encrypted name (padded
Base64Url of a multiple of 16 bytes), so `pwd.json`, `.git`, Windows drive
prefixes, alternate data streams and device names are out of reach, and only
encrypted names are listed.

## Implementation

- [T17 File API][T17]

[T17]: <tests/T17 File API.md>

## Status

- Result: PASS
- Updated: 2026-12-13T02:41:26.565Z
