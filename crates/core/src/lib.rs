//! Vault format, key derivation and encryption for pwd.
//!
//! This crate performs no I/O, so the same code runs natively in the
//! terminal app and compiled to WebAssembly in the browser. Callers read
//! and write files themselves and pass bytes and names in.
//!
//! Only the v1 format (the format of the original C# implementation) is
//! supported for now; see `docs/vision.md` for the v2 plan.
//!
//! `entry` holds the rules for what an entry is: YAML properties, which of
//! them are sensitive, how they are masked, searched and edited, and when
//! a file is binary. The terminal app and the browser both use them.

pub mod base64url;
pub mod check;
pub mod entry;
pub mod v1;

pub use check::{check_password, PasswordCheck};
