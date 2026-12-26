//! UI wake-up callback shared with background threads.
//!
//! Background workers (server pipes, installers, the tray thread) call the
//! closure after sending a message, so the UI thread wakes up and drains the
//! queue without waiting for the next timer tick.

use std::sync::Arc;

pub type Notify = Arc<dyn Fn() + Send + Sync>;
