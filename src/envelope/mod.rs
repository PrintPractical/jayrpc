//! The root object of a message, whatever its version.

mod extensions;
mod read;
mod write;

pub use extensions::RootMessage;
pub(crate) use extensions::impl_extensions;
pub(crate) use read::Envelope;
pub(crate) use write::{WriteMessage, impl_writing, serialize, to_json};
