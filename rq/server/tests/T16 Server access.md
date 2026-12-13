# T16 Server access

The server starts on a free port and stops, needs the token, and refuses other
hosts and origins.

## Steps

### Starts on a free port and stops

```sh
cargo test -p pwd-server starts_on_a_free_port_and_stops
```

### Api needs the token

```sh
cargo test -p pwd-server api_needs_the_token
```

### Other hosts and origins are refused

```sh
cargo test -p pwd-server other_hosts_and_origins_are_refused
```

## Status

- Result: PASS - 3 steps
- Updated: 2026-12-13T02:41:19.419Z
- Execution: [E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9][E13]

[E13]: <../../../.rq/E13 T1 T10 T11 T12 T13 T14 T15 T16 T17 T18 T19 T2 T20 T21 T22 T23 T3 T4 T5 T6 T7 T8 T9.md>
