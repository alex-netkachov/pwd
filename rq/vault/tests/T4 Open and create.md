# T4 Open and create

A wrong password is refused, a new vault is created and reopened, and a folder
without pwd.json is reported as no vault.

## Steps

### pwd-core check tests

```sh
cargo test -p pwd-core check::
```

### Creates writes and reopens

```sh
cargo test -p pwd-vault creates_writes_and_reopens
```

### Missing config is not found

```sh
cargo test -p pwd-vault missing_config_is_not_found
```

## Status

- Result: PASS - 3 steps
- Updated: 2026-12-13T02:42:56.163Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
