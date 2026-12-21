//! Typing logic for the TouchPortal MessageKeyPress plugin: escapes, chunking, timing and job
//! building.

pub mod chunk;
pub mod escapes;
pub mod job;
pub mod log;
pub mod protocol;
pub mod serve;
pub mod timing;
pub mod typer;

pub use chunk::{chunks, Mods, Piece, INSTANT_RUN_MAX};
pub use escapes::{parse, Token};
pub use job::{build_job, to_ms, DataItem, Job};
pub use timing::{next_delay, Timing};
