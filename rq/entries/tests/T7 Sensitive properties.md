# T7 Sensitive properties

Sensitive names are recognised, their values masked, and search skips them.

## Steps

### Knows sensitive names

```sh
cargo test -p pwd-core knows_sensitive_names
```

### Obscures sensitive properties

```sh
cargo test -p pwd-core obscures_sensitive_properties
```

### Searches everything but secret values

```sh
cargo test -p pwd-core searches_everything_but_secret_values
```

### Obscures secrets in text that is not yaml

```sh
cargo test -p pwd-core obscures_secrets_in_text_that_is_not_yaml
```

### Hides everything under a secret

```sh
cargo test -p pwd-core hides_everything_under_a_secret
```

### What is under a secret is hidden and revealed together

```sh
cargo test -p pwd-cli what_is_under_a_secret_is_hidden_and_revealed_together
```

### A reveal holds only for its own entry

```sh
cargo test -p pwd-cli a_reveal_holds_only_for_its_own_entry
```

## Status

- Result: PASS - 7 steps
- Updated: 2026-12-13T02:43:09.751Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
