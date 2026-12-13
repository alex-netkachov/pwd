# T8 Text and binary entries

Text that is not YAML is explained, control characters make content binary, and
the vault reads such entries as text or bytes.

## Steps

### Explains why text is not yaml

```sh
cargo test -p pwd-core explains_why_text_is_not_yaml
```

### Treats control characters as binary

```sh
cargo test -p pwd-core treats_control_characters_as_binary
```

### Other entries are read as text or bytes

```sh
cargo test -p pwd-vault other_entries_are_read_as_text_or_bytes
```

## Status

- Result: PASS - 3 steps
- Updated: 2026-12-13T02:43:14.959Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
