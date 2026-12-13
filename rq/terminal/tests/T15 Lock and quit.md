# T15 Lock and quit

The app locks when idle, hides everything while locked, unlocks with the
password, and quits.

## Steps

### Locks when idle

```sh
cargo test -p pwd-cli locks_when_idle
```

### Locks hides everything and unlocks with the password

```sh
cargo test -p pwd-cli locks_hides_everything_and_unlocks_with_the_password
```

### Quit command and shortcut

```sh
cargo test -p pwd-cli quit_command_and_shortcut
```

### Locking drops the key until the password is given again

```sh
cargo test -p pwd-vault locking_drops_the_key_until_the_password_is_given_again
```

## Status

- Result: PASS - 4 steps
- Updated: 2026-12-13T02:40:28.732Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
