# T17 File API

Files round-trip with versions, and paths cannot leave the vault.

## Steps

### Files round trip with versions

```sh
cargo test -p pwd-server files_round_trip_with_versions
```

### Paths cannot leave the vault

```sh
cargo test -p pwd-server paths_cannot_leave_the_vault
```

### The store accepts and lists only vault names

```sh
cargo test -p pwd-store
```

### Names that could drive the terminal are not listed

```sh
cargo test -p pwd-vault names_that_could_drive_the_terminal_are_not_listed
```

## Status

- Result: PASS - 4 steps
- Updated: 2026-12-13T02:41:26.565Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
