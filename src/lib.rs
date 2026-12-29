#![doc = include_str!("../README.md")]
//!
//! ## Where to find what
//!
//! - The messages of 2.0: [`Request`], [`Notification`], [`Response`], and
//!   [`Message`] for any of them. Their parts are [`Id`], [`ErrorObject`] and
//!   [`ErrorCode`].
//! - Several messages: [`Batch`], and [`Incoming`] for one message or a batch.
//! - The messages of 1.0: the module [`v1`].
//! - Fields of your own: [`Extension`], and [`Strict`] to refuse all others.
//! - Reading: [`Limits`], and [`Error`] with its [`ErrorKind`].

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
