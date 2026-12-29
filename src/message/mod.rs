//! The messages of JSON-RPC 2.0.

mod any;
mod fields;
mod id;
mod notification;
mod request;
mod response;

pub use any::Message;
pub use id::Id;
pub use notification::Notification;
pub use request::Request;
pub use response::Response;

/// Marks what is read as one message of 2.0.
pub struct V2;

/// Gives a type its public methods for reading, writing and extensions. It
/// needs `WriteMessage` and a function `from_envelope`.
macro_rules! impl_message {
    ($type:ty) => {
        impl $crate::limits::ReadMessage for $type {
            type Version = $crate::message::V2;

            fn read<'de, D: serde::Deserializer<'de>>(
                deserializer: D,
                reading: &$crate::limits::Reading<'_>,
            ) -> Result<Result<Self, $crate::Error>, D::Error> {
                let envelope = $crate::message::fields::read(deserializer, reading)?;
                Ok(envelope.and_then(Self::from_envelope))
            }
        }

        $crate::limits::impl_reading!($type);
        $crate::envelope::impl_writing!($type);
        $crate::envelope::impl_extensions!($type);
    };
}

use impl_message;
