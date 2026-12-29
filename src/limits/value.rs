use std::fmt;
use std::sync::OnceLock;

use serde::de::value::{I128Deserializer, U128Deserializer};
use serde::de::{self, Deserialize, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};

use super::Reading;

/// Reads any JSON value, and stops where it goes deeper than allowed.
#[derive(Clone, Copy)]
pub(crate) struct ValueReader<'a> {
    reading: &'a Reading<'a>,
    // How many arrays and objects are around the value.
    depth: usize,
}

/// With arbitrary_precision, serde_json hands over a number as a map with this
/// single key and the digits as text.
const NUMBER_KEY: &str = "$serde_json::private::Number";

/// Whether serde_json does so in this build. This asks serde_json and not our
/// own feature, because another crate can turn it on as well.
fn numbers_come_as_maps() -> bool {
    static ANSWER: OnceLock<bool> = OnceLock::new();
    *ANSWER.get_or_init(|| serde_json::from_str::<Number>("1e400").is_ok())
}

fn number_from(digits: &Value) -> Option<Number> {
    serde_json::from_str(digits.as_str()?).ok()
}

impl<'a> ValueReader<'a> {
    pub(super) fn new(reading: &'a Reading<'a>, depth: usize) -> Self {
        ValueReader { reading, depth }
    }

    /// The reader for what is in this array or object, if it may be that deep.
    fn inside(self) -> Option<Self> {
        let depth = self.depth + 1;
        (depth <= self.reading.max_depth()).then_some(ValueReader { depth, ..self })
    }
}

impl<'de> DeserializeSeed<'de> for ValueReader<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for ValueReader<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    // These two come from a serde_json::Value with arbitrary_precision.
    fn visit_i128<E: de::Error>(self, value: i128) -> Result<Value, E> {
        Number::deserialize(I128Deserializer::new(value)).map(Value::Number)
    }

    fn visit_u128<E: de::Error>(self, value: u128) -> Result<Value, E> {
        Number::deserialize(U128Deserializer::new(value)).map(Value::Number)
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::invalid_value(de::Unexpected::Float(value), &self))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let inside = self.inside().ok_or_else(|| self.reading.too_deep())?;
        let mut array = Vec::new();
        while let Some(value) = seq.next_element_seed(inside)? {
            array.push(value);
        }
        Ok(Value::Array(array))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        let mut next = map.next_key::<String>()?;
        let may_be_number = next.as_deref() == Some(NUMBER_KEY) && numbers_come_as_maps();

        if may_be_number {
            // A number is no level of its own, so it is fine even where an
            // object is not. There, everything but text is too deep.
            let digits = match self.inside() {
                Some(inside) => map.next_value_seed(inside)?,
                None => map
                    .next_value::<String>()
                    .map(Value::String)
                    .map_err(|_| self.reading.too_deep())?,
            };
            next = map.next_key()?;
            if next.is_none() {
                if let Some(number) = number_from(&digits) {
                    return Ok(Value::Number(number));
                }
            }
            // The sender chose that name for a field of an object.
            object.insert(NUMBER_KEY.to_owned(), digits);
        }

        let inside = self.inside().ok_or_else(|| self.reading.too_deep())?;
        while let Some(name) = next {
            object.insert(name, map.next_value_seed(inside)?);
            next = map.next_key()?;
        }
        // The sender may repeat that name. The last one counts, as everywhere,
        // and what is left then is written as a number and read as one again.
        if may_be_number && object.len() == 1 {
            if let Some(number) = object.get(NUMBER_KEY).and_then(number_from) {
                return Ok(Value::Number(number));
            }
        }
        Ok(Value::Object(object))
    }
}
