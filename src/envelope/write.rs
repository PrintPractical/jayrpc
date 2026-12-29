use serde::ser::{Error as _, Serialize, SerializeMap, Serializer};

use crate::error::Error;
use crate::extension::Extra;

/// A message that can be written as a root object. `impl_writing` makes the
/// public methods out of it.
pub(crate) trait WriteMessage: Serialize {
    /// Gives the error that a constructor remembered, if there is one.
    fn check(&self) -> Result<(), Error>;

    /// Writes the fields of the specification, in the order that they have
    /// there. It is only called after `check` found nothing.
    fn write_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error>;

    fn extra(&self) -> &Extra;
}

pub(crate) fn to_json<T: WriteMessage>(message: &T) -> Result<String, Error> {
    message.check()?;
    serde_json::to_string(message).map_err(|error| Error::unwritable(&error))
}

pub(crate) fn serialize<T: WriteMessage, S: Serializer>(
    message: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    message.check().map_err(S::Error::custom)?;
    let mut map = serializer.serialize_map(None)?;
    message.write_fields(&mut map)?;
    for (name, value) in message.extra().iter() {
        map.serialize_entry(name, value)?;
    }
    map.end()
}

/// Gives a type that is `WriteMessage` its `to_json` and `Serialize`.
macro_rules! impl_writing {
    ($type:ty) => {
        impl $type {
            /// Writes the message as JSON text.
            ///
            /// It is an error if a value given to the constructor cannot stand
            /// in the message. The error names the field.
            pub fn to_json(&self) -> Result<String, $crate::Error> {
                $crate::envelope::to_json(self)
            }
        }

        impl serde::Serialize for $type {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $crate::envelope::serialize(self, serializer)
            }
        }
    };
}

pub(crate) use impl_writing;
