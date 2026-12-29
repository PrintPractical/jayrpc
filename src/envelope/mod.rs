//! The root object of a message, whatever its version.

mod read;
mod write;

pub(crate) use read::Envelope;
pub(crate) use write::{WriteMessage, impl_writing, serialize, to_json};
