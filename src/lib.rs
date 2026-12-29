//! jayrpc is a library of its own for the messages of JSON-RPC: their
//! structure, and reading and writing them.
//!
//! It is at its very beginning. So far there is only [`Id`], the id of a 2.0
//! message:
//!
//! ```
//! use jayrpc::Id;
//!
//! let id = Id::from(1);
//! assert_eq!(id.as_i64(), Some(1));
//! assert_eq!(id.to_string(), "1");
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod message;

pub use message::Id;
