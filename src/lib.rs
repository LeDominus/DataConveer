//! Library crate: all pipeline logic lives here.
//!
//! `src/main.rs` is a thin binary that only parses config and calls `pipeline::run`.
//! Integration tests in `tests/` import this crate as `data_conveer`.

pub mod chunk;
pub mod error;
pub mod expressions;
pub mod pipeline;
pub mod processor;
pub mod projection;
pub mod reader;
pub mod reader_impl;
pub mod schema;
pub mod storage;
pub mod value;
