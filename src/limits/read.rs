use std::cell::RefCell;

use serde::de::{Deserializer, Error as _};

use super::Limits;
use super::value::ValueReader;
use crate::error::Error;

/// A type that [`Limits::from_str`] can read. Only this library has such types,
/// and `impl_reading` makes their public methods out of it.
pub trait ReadMessage: Sized {
    /// A type that stands for the version of JSON-RPC that a single message
    /// belongs to, for code that accepts only one of them.
    type Version;

    /// Reads a message from any source.
    ///
    /// The outer error means that the JSON itself failed or a limit was
    /// reached. The inner one means that the JSON was read to its end, but is
    /// not a valid message.
    fn read<'de, D: Deserializer<'de>>(
        deserializer: D,
        reading: &Reading<'_>,
    ) -> Result<Result<Self, Error>, D::Error>;
}

/// What belongs to the reading of one text, at the place of one message.
pub struct Reading<'a> {
    limits: &'a Limits,
    // The level of the message: 1, or 2 for an entry of a batch.
    depth: usize,
    // An error of ours that has to stop the reading at once can only pass
    // through a Deserializer as one of its own errors, so the real one is here.
    stopped: &'a RefCell<Option<Error>>,
}

impl<'a> Reading<'a> {
    fn new(limits: &'a Limits, stopped: &'a RefCell<Option<Error>>) -> Self {
        Reading {
            limits,
            depth: 1,
            stopped,
        }
    }

    /// The same reading for one entry of a batch, one level deeper. It stops if
    /// a batch may not have an entry at this index, which counts from 0.
    pub(crate) fn entry<E: serde::de::Error>(&self, index: usize) -> Result<Self, E> {
        let entries = self.limits.max_batch_entries;
        if index >= entries {
            return Err(self.stop(Error::limit(format!(
                "the batch has more than {entries} entries"
            ))));
        }
        let depth = self.depth + 1;
        if depth > self.max_depth() {
            return Err(self.too_deep());
        }
        Ok(Reading { depth, ..*self })
    }

    /// Reads the value of a root field.
    pub(crate) fn field_values(&self) -> ValueReader<'_> {
        ValueReader::new(self, self.depth)
    }

    pub(super) fn max_depth(&self) -> usize {
        self.limits.max_depth
    }

    pub(super) fn too_deep<E: serde::de::Error>(&self) -> E {
        let levels = self.max_depth();
        self.stop(Error::limit(format!(
            "the text is nested deeper than {levels} levels"
        )))
    }

    /// Keeps the error, and gives back the one that stops the reading.
    fn stop<E: serde::de::Error>(&self, error: Error) -> E {
        let stop = E::custom(&error);
        self.stopped.replace(Some(error));
        stop
    }
}

pub(super) fn from_str<T: ReadMessage>(limits: &Limits, text: &str) -> Result<T, Error> {
    let stopped = RefCell::new(None);
    let reading = Reading::new(limits, &stopped);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    match T::read(&mut deserializer, &reading) {
        Ok(message) => {
            deserializer.end().map_err(|error| Error::parse(&error))?;
            message
        }
        Err(error) => Err(stopped.take().unwrap_or_else(|| Error::parse(&error))),
    }
}

/// Reads with the default limits, as an implementation of `Deserialize`.
pub(crate) fn deserialize<'de, T: ReadMessage, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    let (limits, stopped) = (Limits::default(), RefCell::new(None));
    T::read(deserializer, &Reading::new(&limits, &stopped))?.map_err(D::Error::custom)
}

/// Gives a type that is `ReadMessage` its `from_str`, `FromStr` and
/// `Deserialize`. Type parameters stand before it in brackets.
macro_rules! impl_reading {
    ([$($parameters:tt)*] $type:ty) => {
        impl<$($parameters)*> $type {
            /// Reads the message from JSON text, with the default
            /// [`Limits`](crate::Limits).
            #[allow(
                clippy::should_implement_trait,
                reason = "it does, and this one needs no import"
            )]
            pub fn from_str(text: &str) -> Result<Self, $crate::Error> {
                $crate::Limits::default().from_str(text)
            }
        }

        impl<$($parameters)*> std::str::FromStr for $type {
            type Err = $crate::Error;

            fn from_str(text: &str) -> Result<Self, $crate::Error> {
                $crate::Limits::default().from_str(text)
            }
        }

        impl<'de, $($parameters)*> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                $crate::limits::deserialize(deserializer)
            }
        }
    };
    ($type:ty) => {
        $crate::limits::impl_reading!([] $type);
    };
}

pub(crate) use impl_reading;
