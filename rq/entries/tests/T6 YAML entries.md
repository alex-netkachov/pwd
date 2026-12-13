# T6 YAML entries

YAML entries are recognised, their values read, and single and multi-line values
written with quoting where needed.

## Steps

### Recognises yaml entries

```sh
cargo test -p pwd-core recognises_yaml_entries
```

### Reads values

```sh
cargo test -p pwd-core entry::fields::tests::reads_values
```

### Writes single and multi line values

```sh
cargo test -p pwd-core writes_single_and_multi_line_values
```

### Quotes values yaml would misread

```sh
cargo test -p pwd-core quotes_values_yaml_would_misread
```

## Status

- Result: PASS - 4 steps
- Updated: 2026-12-13T02:42:58.710Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
