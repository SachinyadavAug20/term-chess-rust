//! Chess domain logic for the client: board primitives, algebraic input,
//! the shakmaty-backed rules engine, and the offline tactical bot.

pub mod board;
pub mod bot;
pub mod engine;
pub mod input;
pub mod openings;
pub mod san;
