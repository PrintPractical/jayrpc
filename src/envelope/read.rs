use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

use crate::error::Error;
use crate::extension::Extra;

/// The fields of a root object, those of the specification apart from the
/// extra ones.
pub(crate) struct Envelope {
    fields: Vec<(&'static str, Value)>,
    extra: Extra,
}

impl Envelope {
    /// Reads a root object. `names` are the fields of the specification, and
    /// `values` reads the value of one field.
    ///
    /// The outer error means that the JSON itself failed. The inner one means
    /// that the JSON was read to its end, but is not an object or repeats a
    /// field.
    pub(crate) fn read<'de, D, V>(
        deserializer: D,
        names: &'static [&'static str],
        values: V,
    ) -> Result<Result<Self, Error>, D::Error>
    where
        D: Deserializer<'de>,
        V: DeserializeSeed<'de, Value = Value> + Copy,
    {
        deserializer.deserialize_any(RootVisitor { names, values })
    }

    /// Gives a field of the specification.
    pub(crate) fn get(&self, name: &str) -> Option<&Value> {
        let (_, value) = self.fields.iter().find(|(field, _)| *field == name)?;
        Some(value)
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Refuses the fields of other kinds of messages.
    pub(crate) fn refuse(&self, names: &[&str], kind: &str) -> Result<(), Error> {
        match names.iter().find(|name| self.contains(name)) {
            Some(name) => Err(Error::invalid_field(
                name,
                format!("does not belong in a {kind}"),
            )),
            None => Ok(()),
        }
    }

    /// Takes out a field of the specification.
    pub(crate) fn take(&mut self, name: &str) -> Option<Value> {
        let index = self.fields.iter().position(|(field, _)| *field == name)?;
        Some(self.fields.swap_remove(index).1)
    }

    /// Takes out a field that has to be there.
    pub(crate) fn require(&mut self, name: &str) -> Result<Value, Error> {
        self.take(name).ok_or_else(|| Error::missing(name))
    }

    /// Takes out a field that has to be there and to be a string.
    pub(crate) fn require_string(&mut self, name: &str) -> Result<String, Error> {
        match self.require(name)? {
            Value::String(text) => Ok(text),
            other => Err(Error::wrong_type(name, "a string", &other)),
        }
    }

    pub(crate) fn extra(&self) -> &Extra {
        &self.extra
    }

    pub(crate) fn into_extra(self) -> Extra {
        self.extra
    }
}

struct RootVisitor<V> {
    names: &'static [&'static str],
    values: V,
}

fn not_an_object<E>(found: &str) -> Result<Result<Envelope, Error>, E> {
    Ok(Err(Error::invalid(format!(
        "it must be an object, but is {found}"
    ))))
}

impl<'de, V> Visitor<'de> for RootVisitor<V>
where
    V: DeserializeSeed<'de, Value = Value> + Copy,
{
    type Value = Result<Envelope, Error>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut fields: Vec<(&'static str, Value)> = Vec::new();
        let mut extra = Extra::default();
        let mut repeated = None;
        while let Some(name) = map.next_key::<String>()? {
            let value = map.next_value_seed(self.values)?;
            let known = self.names.iter().find(|known| **known == name);
            let is_there = match known {
                Some(known) => fields.iter().any(|(field, _)| field == known),
                None => extra.contains(&name),
            };
            if is_there {
                repeated.get_or_insert(name);
            } else if let Some(known) = known {
                fields.push((known, value));
            } else {
                extra.insert(name, value);
            }
        }
        Ok(match repeated {
            Some(name) => Err(Error::invalid_field(&name, "appears more than once")),
            None => Ok(Envelope { fields, extra }),
        })
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while seq.next_element_seed(self.values)?.is_some() {}
        not_an_object("an array")
    }

    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        not_an_object("null")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Self::Value, E> {
        not_an_object("a boolean")
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> {
        not_an_object("a number")
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> {
        not_an_object("a number")
    }

    // These two come from a serde_json::Value with arbitrary_precision.
    fn visit_i128<E: de::Error>(self, _: i128) -> Result<Self::Value, E> {
        not_an_object("a number")
    }

    fn visit_u128<E: de::Error>(self, _: u128) -> Result<Self::Value, E> {
        not_an_object("a number")
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> {
        not_an_object("a number")
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<Self::Value, E> {
        not_an_object("a string")
    }
}
