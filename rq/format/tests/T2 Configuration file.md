# T2 Configuration file

pwd.json is read and written as the C# version does, each problem is reported,
and the store never replaces it.

## Steps

### pwd-core v1::config tests

```sh
cargo test -p pwd-core v1::config::
```

### Never replaces config

```sh
cargo test -p pwd-store never_replaces_config
```

## Status

- Result: PASS - 2 steps
- Updated: 2026-12-13T02:41:30.254Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
