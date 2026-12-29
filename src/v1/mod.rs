//! The messages of JSON-RPC 1.0, for programs that talk to older ones.
//!
//! The types have the same names and methods as those of 2.0 at the top of the
//! library, and [`Extension`](crate::Extension), [`Strict`](crate::Strict) and
//! [`Limits`](crate::Limits) work with them in the same way.
//!
//! ```
//! use jayrpc::{Strict, v1};
//!
//! let request = v1::Request::new(1, "add", (2, 3));
//! let text = request.to_json()?;
//! assert_eq!(text, r#"{"id":1,"method":"add","params":[2,3]}"#);
//!
//! let request: Strict<v1::Request> = Strict::from_str(&text)?;
//! let (a, b): (i32, i32) = request.params()?;
//! let response = v1::Response::success(request.id().clone(), a + b);
//! assert_eq!(response.to_json()?, r#"{"result":5,"error":null,"id":1}"#);
//! # Ok::<(), jayrpc::Error>(())
//! ```
//!
//! What is different in 1.0:
//!
//! - The id can be any JSON value. An id of null makes a notification, which in
//!   2.0 has no id at all.
//! - Params are always there, and always an array.
//! - The error of a response can be any JSON value except null.
//! - There are no batches.
//!
//! Some programs send `"jsonrpc":"1.0"`, which the specification does not have.
//! It is an extra field here: normal reading accepts and keeps it, and strict
//! reading refuses it. Any other version is always refused.

mod any;
mod fields;
mod notification;
mod request;
mod response;

pub use any::Message;
pub use notification::Notification;
pub use request::Request;
pub use response::Response;

/// Marks what is read as one message of 1.0.
pub struct V1;

/// Gives a type its public methods for reading, writing and extensions. It
/// needs `WriteMessage` and a function `from_envelope`.
macro_rules! impl_message {
    ($type:ty) => {
        impl $crate::limits::ReadMessage for $type {
            type Version = $crate::v1::V1;

            fn read<'de, D: serde::Deserializer<'de>>(
                deserializer: D,
                reading: &$crate::limits::Reading<'_>,
            ) -> Result<Result<Self, $crate::Error>, D::Error> {
                let envelope = $crate::v1::fields::read(deserializer, reading)?;
                Ok(envelope.and_then(Self::from_envelope))
            }
        }

        $crate::limits::impl_reading!($type);
        $crate::envelope::impl_writing!($type);
        $crate::envelope::impl_extensions!($type);
    };
}

use impl_message;
