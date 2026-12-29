use std::cell::RefCell;

use serde::de::{Deserializer, Error as _};

use super::Limits;
use super::value::ValueReader;
use crate::error::Error;

/// A type that [`Limits::from_str`] can read. Only this library has such types,
/// and `impl_reading` makes their public methods out of it.
pub trait ReadMessage: Sized {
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

/// What belongs to the reading of one text.
pub struct Reading<'a> {
    limits: &'a Limits,
    // An error of ours that has to stop the reading at once can only pass
    // through a Deserializer as one of its own errors, so the real one is here.
    stopped: RefCell<Option<Error>>,
}

impl<'a> Reading<'a> {
    fn new(limits: &'a Limits) -> Self {
        Reading {
            limits,
            stopped: RefCell::new(None),
        }
    }

    /// Reads the value of a root field.
    pub(crate) fn field_values(&self) -> ValueReader<'_> {
        ValueReader::new(self, 1)
    }

    pub(super) fn max_depth(&self) -> usize {
        self.limits.max_depth
    }

    /// Keeps the error, and gives back the one that stops the reading.
    pub(super) fn stop<E: serde::de::Error>(&self, error: Error) -> E {
        let stop = E::custom(&error);
        self.stopped.replace(Some(error));
        stop
    }
}

pub(super) fn from_str<T: ReadMessage>(limits: &Limits, text: &str) -> Result<T, Error> {
    let reading = Reading::new(limits);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    match T::read(&mut deserializer, &reading) {
        Ok(message) => {
            deserializer.end().map_err(|error| Error::parse(&error))?;
            message
        }
        Err(error) => Err(reading
            .stopped
            .take()
            .unwrap_or_else(|| Error::parse(&error))),
    }
}

/// Reads with the default limits, as an implementation of `Deserialize`.
pub(crate) fn deserialize<'de, T: ReadMessage, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    T::read(deserializer, &Reading::new(&Limits::default()))?.map_err(D::Error::custom)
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
