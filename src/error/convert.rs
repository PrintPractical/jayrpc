use std::sync::OnceLock;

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
    if raw_values_are_read() && has_raw_value_key(value) {
        let detail = format!("has an object with the name {RAW_VALUE_KEY:?}, which is not allowed");
        return Err(Error::value(field, detail));
    }
    T::deserialize(value)
        .map_err(|error| Error::value(field, format!("does not fit the type: {error}")))
}

/// With raw_value, serde_json takes an object with this key for JSON inside of
/// a text, and reads that text when it makes a `serde_json::Value`. What a
/// sender hides in there has not been checked by any limit.
const RAW_VALUE_KEY: &str = "$serde_json::private::RawValue";

/// Whether serde_json does so in this build. This asks serde_json and not our
/// own feature, because another crate can turn it on as well.
fn raw_values_are_read() -> bool {
    static ANSWER: OnceLock<bool> = OnceLock::new();
    *ANSWER.get_or_init(|| {
        let text = format!(r#"{{"{RAW_VALUE_KEY}":"1"}}"#);
        serde_json::from_str::<Value>(&text).is_ok_and(|value| value.is_number())
    })
}

fn has_raw_value_key(value: &Value) -> bool {
    match value {
        Value::Array(values) => values.iter().any(has_raw_value_key),
        Value::Object(fields) => fields
            .iter()
            .any(|(name, value)| name == RAW_VALUE_KEY || has_raw_value_key(value)),
        _ => false,
    }
}
