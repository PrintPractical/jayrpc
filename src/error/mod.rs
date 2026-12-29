//! The error object of a response, and the errors of the library itself.

mod code;
mod convert;
mod library;
mod object;

pub use code::ErrorCode;
pub(crate) use convert::{from_value, to_value};
pub use library::{Error, ErrorKind};
pub use object::ErrorObject;
