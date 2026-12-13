# T22 Tree and text panels

YAML entries open and close as a tree, and text that is not YAML is read-only
until Ctrl+E.

## Steps

### pwd-cli outline tests

```sh
cargo test -p pwd-cli outline::
```

### Nested properties open and close like a tree

```sh
cargo test -p pwd-cli nested_properties_open_and_close_like_a_tree
```

### pwd-cli text_panel tests

```sh
cargo test -p pwd-cli text_panel::
```

### Text entries that are not yaml are shown with the reason

```sh
cargo test -p pwd-cli text_entries_that_are_not_yaml_are_shown_with_the_reason
```

### The selected row has a name a value and actions

```sh
cargo test -p pwd-cli the_selected_row_has_a_name_a_value_and_actions
```

### pwd-core insert and delete tests

```sh
cargo test -p pwd-core inserts_after_and_deletes_whole_nodes
```

## Status

- Result: PASS - 6 steps
- Updated: 2026-12-13T02:42:41.735Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
