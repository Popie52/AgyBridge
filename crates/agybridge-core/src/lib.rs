#![forbid(unsafe_code)]

pub mod lifecycle;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod identity;
pub mod session;

pub mod storage;

pub mod delivery;

pub mod protocol;

mod strict_json;
pub mod tools;

pub mod runtime;
