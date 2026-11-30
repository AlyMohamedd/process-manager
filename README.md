# Process Manager (Rust)

An operating-systems project: an interactive terminal process manager for Linux, written in Rust with the `sysinfo` crate.

## Features

Menu options:

1. View all processes in a table
2. Search, sort and manage processes (including sending signals)
3. View the process tree
4. Quick system overview (CPU and memory)
5. Change the refresh rate
6. Track a process's usage over time and log it to a file

## Run

Requires a [Rust toolchain](https://rustup.rs/).

```bash
cargo run --release
```

Dependencies (`Cargo.toml`): `sysinfo` 0.28 and `libc`. The crate uses Rust edition 2024.
