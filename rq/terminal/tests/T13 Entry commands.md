# T13 Entry commands

Entries are added, cancelled, edited, renamed, deleted and exported with the
commands.

## Steps

### Add creates the entry and goes into it

```sh
cargo test -p pwd-cli add_creates_the_entry_and_goes_into_it
```

### Escape drops a new entry left empty

```sh
cargo test -p pwd-cli escape_drops_a_new_entry_left_empty
```

### Renames and deletes the selected entry

```sh
cargo test -p pwd-cli renames_and_deletes_the_selected_entry
```

### Edit saves after confirmation

```sh
cargo test -p pwd-cli edit_saves_after_confirmation
```

### Binary entries can only be exported

```sh
cargo test -p pwd-cli binary_entries_can_only_be_exported
```

### Text entries that are not yaml are shown with the reason

```sh
cargo test -p pwd-cli text_entries_that_are_not_yaml_are_shown_with_the_reason
```

### Help is a table that esc closes

```sh
cargo test -p pwd-cli help_is_a_table_that_esc_closes
```

## Status

- Result: PASS - 7 steps
- Updated: 2026-12-13T02:39:46.243Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
