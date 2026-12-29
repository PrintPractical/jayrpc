//! The root object of a message, whatever its version.

mod any;
mod extensions;
mod read;
mod write;

pub(crate) use any::impl_any_message;
pub use extensions::RootMessage;
pub(crate) use extensions::impl_extensions;
pub(crate) use read::Envelope;
pub(crate) use write::{WriteMessage, impl_writing, serialize, to_json};
