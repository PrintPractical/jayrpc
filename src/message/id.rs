use std::fmt;

use serde::de::value::{I128Deserializer, MapAccessDeserializer, U128Deserializer};
use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, Serializer};
use serde_json::Number;

/// The id of a JSON-RPC 2.0 message: a number, a text or null.
///
/// ```
/// use jayrpc::Id;
///
/// assert_eq!(Id::from(7).as_u64(), Some(7));
/// assert_eq!(Id::from("abc").as_str(), Some("abc"));
/// assert!(Id::Null.is_null());
/// ```
///
/// Numbers may have decimals, although the specification advises against them.
/// Integers that fit neither `i64` nor `u64`, and decimals with many digits,
/// are rounded when they are read. With the feature `arbitrary_precision` they
/// stay as they are.
///
/// Two ids are equal if they are of the same kind and hold the same: the number
/// `1` is neither the text `"1"` nor the number `1.0`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    /// The id `null`.
    Null,
    /// A number, such as `1`.
    Number(Number),
    /// A text, such as `"abc"`.
    String(String),
}

impl Id {
    /// The number, if this is an integer that fits an `i64`.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Id::Number(number) => number.as_i64(),
            _ => None,
        }
    }

    /// The number, if this is an integer that fits a `u64`.
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Id::Number(number) => number.as_u64(),
            _ => None,
        }
    }

    /// The text, if this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Id::String(text) => Some(text),
            _ => None,
        }
    }

    /// Whether this is `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Id::Null)
    }
}

/// Shows the id as it stands in a message, so a text has quotes. Use
/// [`Id::as_str`] for the text alone.
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let json = serde_json::to_string(self).map_err(|_| fmt::Error)?;
        f.write_str(&json)
    }
}

macro_rules! from_integers {
    ($($integer:ty)*) => {$(
        impl From<$integer> for Id {
            fn from(number: $integer) -> Self {
                Id::Number(number.into())
            }
        }
    )*};
}

from_integers!(i8 i16 i32 i64 isize u8 u16 u32 u64 usize);

impl From<&str> for Id {
    fn from(text: &str) -> Self {
        Id::String(text.to_owned())
    }
}

impl From<String> for Id {
    fn from(text: String) -> Self {
        Id::String(text)
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Id::Null => serializer.serialize_unit(),
            Id::Number(number) => number.serialize(serializer),
            Id::String(text) => serializer.serialize_str(text),
        }
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(IdVisitor)
    }
}

struct IdVisitor;

impl<'de> Visitor<'de> for IdVisitor {
    type Value = Id;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string, a number or null")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Id, E> {
        Ok(Id::Null)
    }

    fn visit_i64<E: de::Error>(self, number: i64) -> Result<Id, E> {
        Ok(number.into())
    }

    fn visit_u64<E: de::Error>(self, number: u64) -> Result<Id, E> {
        Ok(number.into())
    }

    // These two come from a serde_json::Value with arbitrary_precision.
    fn visit_i128<E: de::Error>(self, number: i128) -> Result<Id, E> {
        Number::deserialize(I128Deserializer::new(number)).map(Id::Number)
    }

    fn visit_u128<E: de::Error>(self, number: u128) -> Result<Id, E> {
        Number::deserialize(U128Deserializer::new(number)).map(Id::Number)
    }

    fn visit_f64<E: de::Error>(self, number: f64) -> Result<Id, E> {
        Number::from_f64(number)
            .map(Id::Number)
            .ok_or_else(|| E::invalid_value(de::Unexpected::Float(number), &self))
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Id, E> {
        Ok(text.into())
    }

    fn visit_string<E: de::Error>(self, text: String) -> Result<Id, E> {
        Ok(text.into())
    }

    // With arbitrary_precision, serde_json hands over a number as a map with a
    // key of its own, which only Number knows. It refuses every other map, and
    // without that feature all of them. There is no cfg here, because another
    // crate in the same build can turn the feature on in serde_json.
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Id, A::Error> {
        Number::deserialize(MapAccessDeserializer::new(map)).map(Id::Number)
    }
}
