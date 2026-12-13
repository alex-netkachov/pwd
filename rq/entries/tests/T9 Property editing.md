# T9 Property editing

Properties are renamed, moved and nested with their nested lines.

## Steps

### Renames properties

```sh
cargo test -p pwd-core renames_properties
```

### Moves properties with their nested lines

```sh
cargo test -p pwd-core moves_properties_with_their_nested_lines
```

### Nests properties with their nested lines

```sh
cargo test -p pwd-core nests_properties_with_their_nested_lines
```

### An edit never overwrites a change made meanwhile

```sh
cargo test -p pwd-cli an_edit_never_overwrites_a_change_made_meanwhile
```

### Edits of the whole text, shared by the terminal and the browser

```sh
cargo test -p pwd-core edit::
```

## Status

- Result: PASS - 5 steps
- Updated: 2026-12-13T02:43:56.773Z
- Execution: [E14 T9][E14]

[E14]: <../../../.rq/E14 T9.md>
