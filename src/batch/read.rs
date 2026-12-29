use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{
    self, DeserializeSeed, Deserializer, IntoDeserializer, MapAccess, SeqAccess, Visitor,
};

use crate::error::Error;
use crate::limits::{ReadMessage, Reading};

/// What a text holds.
pub(super) enum Root<M> {
    /// An array, with what each of its entries is.
    Array(Vec<Result<M, Error>>),
    /// Anything else, read as one message.
    Other(Result<M, Error>),
}

/// Reads an array of messages, or a single one. The error means that the JSON
/// itself failed or a limit was reached.
pub(super) fn root<'de, M: ReadMessage, D: Deserializer<'de>>(
    deserializer: D,
    reading: &Reading<'_>,
) -> Result<Root<M>, D::Error> {
    deserializer.deserialize_any(RootVisitor {
        reading,
        message: PhantomData,
    })
}

struct RootVisitor<'a, M> {
    reading: &'a Reading<'a>,
    message: PhantomData<M>,
}

impl<M: ReadMessage> RootVisitor<'_, M> {
    fn other<'de, D: Deserializer<'de>>(self, deserializer: D) -> Result<Root<M>, D::Error> {
        M::read(deserializer, self.reading).map(Root::Other)
    }
}

impl<'de, M: ReadMessage> Visitor<'de> for RootVisitor<'_, M> {
    type Value = Root<M>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object or an array")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Root<M>, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = seq.next_element_seed(EntryReader {
            reading: self.reading,
            index: entries.len(),
            message: PhantomData,
        })? {
            entries.push(entry);
        }
        Ok(Root::Array(entries))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Root<M>, A::Error> {
        self.other(MapAccessDeserializer::new(map))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Root<M>, E> {
        self.other(().into_deserializer())
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }

    // These two come from a serde_json::Value with arbitrary_precision.
    fn visit_i128<E: de::Error>(self, value: i128) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }

    fn visit_u128<E: de::Error>(self, value: u128) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Root<M>, E> {
        self.other(value.into_deserializer())
    }
}

/// Reads one entry of an array, if the limits leave room for it.
struct EntryReader<'a, M> {
    reading: &'a Reading<'a>,
    index: usize,
    message: PhantomData<M>,
}

impl<'de, M: ReadMessage> DeserializeSeed<'de> for EntryReader<'_, M> {
    type Value = Result<M, Error>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        M::read(deserializer, &self.reading.entry(self.index)?)
    }
}
