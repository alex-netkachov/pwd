# T9 Property editing

Properties are renamed, moved and nested with their nested lines.

## Steps

### Renames properties

```sh
cargo test -p pwd-core renames_properties
```

### Moves properties with their nested lines

```sh
cargo test -p pwd-core blocks::tests::moves_
```

### Nests properties with their nested lines

```sh
cargo test -p pwd-core blocks::tests::nests_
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
- Updated: 2026-12-24T15:43:46.758Z
- Execution: [E15 T9][E15]

[E15]: <../../../.rq/E15 T9.md>
