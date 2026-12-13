# T11 Layout and navigation

The layout, the file tree, typing to jump, and the search over all folders work
as described.

## Steps

### Starts in the file tree with folders first and dotted hidden

```sh
cargo test -p pwd-cli starts_in_the_file_tree_with_folders_first_and_dotted_hidden
```

### Layout has an activity bar and the prompt between separators

```sh
cargo test -p pwd-cli layout_has_an_activity_bar_and_the_prompt_between_separators
```

### Ctrl f searches all folders and the bar returns to the files

```sh
cargo test -p pwd-cli ctrl_f_searches_all_folders_and_the_bar_returns_to_the_files
```

### Down moves from the search into the matches and up back

```sh
cargo test -p pwd-cli down_moves_from_the_search_into_the_matches_and_up_back
```

### The search box edits at the cursor

```sh
cargo test -p pwd-cli the_search_box_edits_at_the_cursor
```

### Typing in the tree jumps and shows a hint

```sh
cargo test -p pwd-cli typing_in_the_tree_jumps_and_shows_a_hint
```

### Right expands folders and enter opens entries

```sh
cargo test -p pwd-cli right_expands_folders_and_enter_opens_entries
```

### Search looks inside entries but not at secret values

```sh
cargo test -p pwd-cli search_looks_inside_entries_but_not_at_secret_values
```

### Tab moves between the bar the list and the entry

```sh
cargo test -p pwd-cli tab_moves_between_the_bar_the_list_and_the_entry
```

## Status

- Result: PASS - 9 steps
- Updated: 2026-12-13T02:37:08.621Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
