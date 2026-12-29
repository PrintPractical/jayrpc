//! jayrpc is a library of its own for the messages of JSON-RPC: their
//! structure, and reading and writing them.
//!
//! It is at its beginning. So far there are the single messages of 2.0:
//! [`Request`], [`Notification`] and [`Response`], and [`Message`] for any of
//! them.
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

mod envelope;
mod error;
mod extension;
mod limits;
mod message;

pub use error::{Error, ErrorCode, ErrorKind, ErrorObject};
pub use limits::Limits;
pub use message::{Id, Message, Notification, Request, Response};
