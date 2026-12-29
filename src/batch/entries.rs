use serde::de::Deserializer;
use serde::ser::{Error as _, Serialize, SerializeSeq, Serializer};

use super::read::{self, Root};
use crate::error::Error;
use crate::limits::{ReadMessage, Reading, impl_reading};
use crate::message::{Message, V2};

/// Several messages that are sent together, as an array.
///
/// Each entry is a valid message or an [`Error`] of its own, so one that is
/// broken does not spoil the others. `Batch` holds any [`Message`], and for
/// example `Batch<Response>` or `Batch<Strict<Request, Trace>>` only what the
/// type inside accepts.
///
/// ```
/// use jayrpc::{Batch, Message, Response};
///
/// let text = r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"log"},5]"#;
/// let batch: Batch = Batch::from_str(text)?;
///
/// let mut answers = Batch::new();
/// for entry in batch {
///     match entry {
///         Ok(Message::Request(request)) => {
///             answers.push(Response::success(request.id().clone(), "pong"));
///         }
///         Ok(_) => {}
///         Err(error) => answers.push(Response::for_invalid(&error)),
///     }
/// }
/// // It is `None` if there is nothing to send.
/// if let Some(text) = answers.to_json()? {
///     assert!(text.starts_with(r#"[{"jsonrpc":"2.0","id":1,"result":"pong"},"#));
/// }
/// # Ok::<(), jayrpc::Error>(())
/// ```
///
/// An empty batch is not valid: reading `[]` is an error. How many entries a
/// batch may have is one of the [`Limits`](crate::Limits).
///
/// JSON-RPC 1.0 has no batches, so this does not compile:
///
/// ```compile_fail
/// use jayrpc::{Batch, v1};
///
/// let batch = Batch::<v1::Request>::from_str("[]");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Batch<M = Message> {
    entries: Vec<Result<M, Error>>,
}

// Whatever makes a batch asks for messages of 2.0, because 1.0 has no batches.

impl<M: ReadMessage<Version = V2>> Batch<M> {
    /// A batch without entries.
    pub fn new() -> Self {
        Batch {
            entries: Vec::new(),
        }
    }

    /// Makes a batch out of the entries of an array that was read.
    pub(super) fn from_array(entries: Vec<Result<M, Error>>) -> Result<Self, Error> {
        if entries.is_empty() {
            return Err(Error::invalid("a batch must have at least one entry"));
        }
        Ok(Batch { entries })
    }
}

impl<M> Batch<M> {
    /// The number of entries, with the broken ones.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Goes through the entries in their order.
    pub fn iter(&self) -> std::slice::Iter<'_, Result<M, Error>> {
        self.entries.iter()
    }

    /// Adds a message at the end.
    pub fn push(&mut self, message: M) {
        self.entries.push(Ok(message));
    }

    /// The error for a broken entry, which cannot be written.
    fn broken(&self, index: usize, error: &Error) -> Error {
        self.unwritable(index, format_args!("is broken: {error}"))
    }

    fn unwritable(&self, index: usize, detail: std::fmt::Arguments<'_>) -> Error {
        let (number, count) = (index + 1, self.len());
        Error::unwritable_batch(format!("entry {number} of {count} {detail}"))
    }
}

impl<M: Serialize> Batch<M> {
    /// Writes the batch as JSON text, or gives `None` if it is empty, because
    /// then nothing may be sent.
    ///
    /// It is an error if an entry is broken, or is a message that cannot be
    /// written. The text of the error says which entry it is.
    pub fn to_json(&self) -> Result<Option<String>, Error> {
        if self.is_empty() {
            return Ok(None);
        }
        let mut json = String::new();
        for (index, entry) in self.iter().enumerate() {
            let message = entry.as_ref().map_err(|error| self.broken(index, error))?;
            let text = serde_json::to_string(message).map_err(|error| {
                self.unwritable(index, format_args!("cannot be written: {error}"))
            })?;
            json.push(if index == 0 { '[' } else { ',' });
            json.push_str(&text);
        }
        json.push(']');
        Ok(Some(json))
    }
}

/// An empty batch is an error here, because serde cannot write nothing.
impl<M: Serialize> Serialize for Batch<M> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.is_empty() {
            let error = Error::unwritable_batch("an empty batch cannot be sent");
            return Err(S::Error::custom(error));
        }
        let mut seq = serializer.serialize_seq(Some(self.len()))?;
        for (index, entry) in self.iter().enumerate() {
            match entry {
                Ok(message) => seq.serialize_element(message)?,
                Err(error) => return Err(S::Error::custom(self.broken(index, error))),
            }
        }
        seq.end()
    }
}

impl<M: ReadMessage<Version = V2>> ReadMessage for Batch<M> {
    // It cannot be an entry of another batch.
    type Version = ();

    fn read<'de, D: Deserializer<'de>>(
        deserializer: D,
        reading: &Reading<'_>,
    ) -> Result<Result<Self, Error>, D::Error> {
        Ok(match read::root(deserializer, reading)? {
            Root::Array(entries) => Batch::from_array(entries),
            Root::Other(_) => Err(Error::invalid("a batch must be an array")),
        })
    }
}

impl_reading!([M: ReadMessage<Version = V2>] Batch<M>);

impl<M: ReadMessage<Version = V2>> Default for Batch<M> {
    fn default() -> Self {
        Batch::new()
    }
}

impl<M: ReadMessage<Version = V2>> FromIterator<M> for Batch<M> {
    fn from_iter<I: IntoIterator<Item = M>>(messages: I) -> Self {
        messages.into_iter().map(Ok).collect()
    }
}

impl<M: ReadMessage<Version = V2>> FromIterator<Result<M, Error>> for Batch<M> {
    fn from_iter<I: IntoIterator<Item = Result<M, Error>>>(entries: I) -> Self {
        Batch {
            entries: entries.into_iter().collect(),
        }
    }
}

impl<M> Extend<M> for Batch<M> {
    fn extend<I: IntoIterator<Item = M>>(&mut self, messages: I) {
        self.entries.extend(messages.into_iter().map(Ok));
    }
}

impl<M> Extend<Result<M, Error>> for Batch<M> {
    fn extend<I: IntoIterator<Item = Result<M, Error>>>(&mut self, entries: I) {
        self.entries.extend(entries);
    }
}

impl<M> IntoIterator for Batch<M> {
    type Item = Result<M, Error>;
    type IntoIter = std::vec::IntoIter<Result<M, Error>>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<'a, M> IntoIterator for &'a Batch<M> {
    type Item = &'a Result<M, Error>;
    type IntoIter = std::slice::Iter<'a, Result<M, Error>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
