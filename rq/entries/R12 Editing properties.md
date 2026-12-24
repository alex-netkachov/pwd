# R12 Editing properties

Properties can be renamed, moved and nested, together with their nested lines.
A property right after a list is nested in two steps: first into an item of its
own, then into the item before it; Shift+← takes the same steps back.
An edit started from one version of an entry is not saved over a change made
meanwhile (in the browser, by another pwd, a pull): pwd says so and writes
nothing. A value of just `***` becomes a generated password; other values are
kept as typed.

## Implementation

- [T9 Property editing][T9]

[T9]: <tests/T9 Property editing.md>

## Status

- Result: PASS
- Updated: 2026-12-24T15:50:36.618Z
