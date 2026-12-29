//! jayrpc is a library of its own for the messages of JSON-RPC: their
//! structure, and reading and writing them.
//!
//! The messages of 2.0 are [`Request`], [`Notification`] and [`Response`], and
//! [`Message`] is any of them. A [`Batch`] holds several, and [`Incoming`] is
//! one message or a batch. The messages of 1.0 have the same names in the
//! module [`v1`]. An [`Extension`] adds a field of your own to the root message,
//! and [`Strict`] reads a message only if it has no other extra fields than the
//! ones you name.
//!
//! ```
//! use jayrpc::{Request, Response};
//!
//! fn answer(text: &str) -> Result<String, jayrpc::Error> {
//!     let request = match Request::from_str(text) {
//!         Ok(request) => request,
//!         Err(error) => return Response::for_invalid(&error).to_json(),
//!     };
//!     let (a, b): (i32, i32) = request.params()?;
//!     Response::success(request.id().clone(), a + b).to_json()
//! }
//!
//! let request = Request::new(1, "add", (2, 3)).to_json()?;
//! assert_eq!(answer(&request)?, r#"{"jsonrpc":"2.0","id":1,"result":5}"#);
//! # Ok::<(), jayrpc::Error>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod batch;
mod envelope;
mod error;
mod extension;
mod limits;
mod message;
mod strict;
pub mod v1;

pub use batch::{Batch, Incoming};
pub use error::{Error, ErrorCode, ErrorKind, ErrorObject};
pub use extension::Extension;
pub use limits::Limits;
pub use message::{Id, Message, Notification, Request, Response};
pub use strict::Strict;
