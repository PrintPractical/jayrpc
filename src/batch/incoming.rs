use serde::de::Deserializer;

use super::Batch;
use super::read::{self, Root};
use crate::error::Error;
use crate::limits::{ReadMessage, Reading, impl_reading};
use crate::message::{Message, V2};

/// What a text holds that may be one message or a batch. It is only for
/// reading.
///
/// ```
/// use jayrpc::{Incoming, Response};
///
/// fn count(text: &str) -> Result<usize, jayrpc::Error> {
///     let incoming: Incoming = Incoming::from_str(text)?;
///     Ok(match incoming {
///         Incoming::Single(_) => 1,
///         Incoming::Batch(batch) => batch.len(),
///     })
/// }
///
/// assert_eq!(count(r#"{"jsonrpc":"2.0","method":"log"}"#)?, 1);
/// assert_eq!(count(r#"[{"jsonrpc":"2.0","method":"log"},5]"#)?, 2);
///
/// // The answer to an invalid message or an empty batch is one response.
/// let error = count("[]").unwrap_err();
/// assert!(Response::for_invalid(&error).to_json()?.starts_with('{'));
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming<M = Message> {
    /// One message, which is valid.
    Single(M),
    /// A batch, in which each entry is a valid message or an error.
    Batch(Batch<M>),
}

impl<M: ReadMessage<Version = V2>> ReadMessage for Incoming<M> {
    // It cannot be an entry of a batch.
    type Version = ();

    fn read<'de, D: Deserializer<'de>>(
        deserializer: D,
        reading: &Reading<'_>,
    ) -> Result<Result<Self, Error>, D::Error> {
        Ok(match read::root(deserializer, reading)? {
            Root::Array(entries) => Batch::from_array(entries).map(Incoming::Batch),
            Root::Other(message) => message.map(Incoming::Single),
        })
    }
}

impl_reading!([M: ReadMessage<Version = V2>] Incoming<M>);
