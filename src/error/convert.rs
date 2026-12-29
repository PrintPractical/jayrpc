use serde::de::Deserialize;
use serde::ser::Serialize;
use serde_json::Value;

use super::Error;

/// Turns a value of the developer into JSON. The error names `field`.
pub(crate) fn to_value(field: &str, value: impl Serialize) -> Result<Value, Error> {
    serde_json::to_value(value)
        .map_err(|error| Error::value(field, format!("cannot become JSON: {error}")))
}

/// Reads JSON as a type of the developer. The error names `field`.
pub(crate) fn from_value<'a, T: Deserialize<'a>>(
    field: &str,
    value: &'a Value,
) -> Result<T, Error> {
    T::deserialize(value)
        .map_err(|error| Error::value(field, format!("does not fit the type: {error}")))
}
