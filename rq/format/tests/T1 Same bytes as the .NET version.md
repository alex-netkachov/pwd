# T1 Same bytes as the .NET version

Rust produces the same bytes as the C# version for every test vector, and opens
a vault the C# version wrote.

## Steps

### pwd-core v1_compat tests

```sh
cargo test -p pwd-core --test v1_compat
```

### Opens vault written by csharp

```sh
cargo test -p pwd-vault opens_vault_written_by_csharp
```

## Status

- Result: PASS - 2 steps
- Updated: 2026-12-13T02:36:23.536Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
