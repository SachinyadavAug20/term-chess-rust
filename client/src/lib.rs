#![allow(clippy::needless_return)]
//! termchess client library.
//!
//! Exposes the shared wire protocol bindings plus the TAE runtime pieces used
//! by the binary and integration tests.

pub mod app;
pub mod chess;
pub mod command;
pub mod config;
pub mod message;
pub mod model;
pub mod net;
pub mod protocol;
pub mod ui;
pub mod update;
pub mod view;

pub use command::Cmd;
pub use config::Config;
pub use message::Msg;
pub use model::Model;
