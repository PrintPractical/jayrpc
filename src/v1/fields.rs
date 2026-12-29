//! The rules for the single fields, which the kinds of messages share.

use serde::de::{Deserialize, Deserializer};
use serde::ser::Serialize;
use serde_json::Value;

use crate::envelope::Envelope;
use crate::error::{Error, from_value, to_value};
use crate::extension::Extra;
use crate::limits::Reading;

const JSONRPC: &str = "jsonrpc";
pub(super) const ID: &str = "id";
pub(super) const METHOD: &str = "method";
pub(super) const PARAMS: &str = "params";
pub(super) const RESULT: &str = "result";
pub(super) const ERROR: &str = "error";

pub(super) const NOT_NULL: &str = "any value except null";

/// Marks what is read as one message of 1.0.
pub struct V1;

/// What a root object holds, before it is clear which kind of message it is.
pub(super) struct Fields {
    pub(super) id: Option<Value>,
    pub(super) method: Option<Value>,
    pub(super) params: Option<Value>,
    pub(super) result: Option<Value>,
    pub(super) error: Option<Value>,
    pub(super) extra: Extra,
}

impl Fields {
    /// Reads a root object and checks its version, if it has one.
    pub(super) fn read<'de, D: Deserializer<'de>>(
        deserializer: D,
        reading: &Reading<'_>,
    ) -> Result<Result<Self, Error>, D::Error> {
        // Without the version, which 1.0 does not have. So it is an extra field.
        let names = &[ID, METHOD, PARAMS, RESULT, ERROR];
        let envelope = Envelope::read(deserializer, names, reading.field_values())?;
        Ok(envelope.and_then(|mut envelope| {
            let fields = Fields {
                id: envelope.take(ID),
                method: envelope.take(METHOD),
                params: envelope.take(PARAMS),
                result: envelope.take(RESULT),
                error: envelope.take(ERROR),
                extra: envelope.into_extra(),
            };
            let is_other_version =
                (fields.extra.iter()).any(|(name, version)| name == JSONRPC && version != "1.0");
            if is_other_version {
                let detail = r#"must be "1.0" or missing"#;
                return Err(Error::invalid_field(JSONRPC, detail));
            }
            Ok(fields)
        }))
    }
}

/// Refuses a field of another kind of message.
pub(super) fn refuse(name: &str, value: &Option<Value>, kind: &str) -> Result<(), Error> {
    match value {
        Some(_) => Err(Error::invalid_field(
            name,
            format!("does not belong in a {kind}"),
        )),
        None => Ok(()),
    }
}

/// Gives a field that has to be there.
pub(super) fn require(name: &str, value: Option<Value>) -> Result<Value, Error> {
    value.ok_or_else(|| Error::missing(name))
}

pub(super) fn read_method(method: Option<Value>) -> Result<String, Error> {
    match require(METHOD, method)? {
        Value::String(method) => Ok(method),
        other => Err(Error::wrong_type(METHOD, "a string", &other)),
    }
}

/// Params from the outside.
pub(super) fn read_params(params: Option<Value>) -> Result<Value, Error> {
    match require(PARAMS, params)? {
        params @ Value::Array(_) => Ok(params),
        other => Err(Error::wrong_type(PARAMS, "an array", &other)),
    }
}

/// Params from the developer, where `()` means that there are none.
pub(super) fn new_params(params: impl Serialize) -> Result<Value, Error> {
    match to_value(PARAMS, params)? {
        params @ Value::Array(_) => Ok(params),
        Value::Null => Ok(Value::Array(Vec::new())),
        other => Err(Error::wrong_value(PARAMS, "an array", &other)),
    }
}

/// Reads params as a type of the developer. An empty array also fits a type
/// that is made for no params, such as `()`.
pub(super) fn params_as<'a, T: Deserialize<'a>>(
    params: &'a Result<Value, Error>,
) -> Result<T, Error> {
    let params = params.as_ref().map_err(Clone::clone)?;
    from_value(PARAMS, params).or_else(|error| match params {
        Value::Array(values) if values.is_empty() => {
            from_value(PARAMS, &Value::Null).map_err(|_| error)
        }
        _ => Err(error),
    })
}
