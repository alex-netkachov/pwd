# T12 Editing in the terminal

Copying, the value editor, multi-line values, renaming, moving, nesting and
adding properties work in the text UI.

## Steps

### The entry is read only and ctrl c copies

```sh
cargo test -p pwd-cli the_entry_is_read_only_and_ctrl_c_copies
```

### Ctrl e opens the value editor and ctrl enter saves

```sh
cargo test -p pwd-cli ctrl_e_opens_the_value_editor_and_ctrl_enter_saves
```

### Values can span several lines

```sh
cargo test -p pwd-cli values_can_span_several_lines
```

### F2 renames the property

```sh
cargo test -p pwd-cli f2_renames_the_property
```

### Ctrl e on the last row adds a property and edits its value

```sh
cargo test -p pwd-cli ctrl_e_on_the_last_row_adds_a_property_and_edits_its_value
```

### Shift arrows move and nest the selected property

```sh
cargo test -p pwd-cli shift_arrows_move_and_nest_the_selected_property
```

## Status

- Result: PASS - 6 steps
- Updated: 2026-12-13T02:38:27.736Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
