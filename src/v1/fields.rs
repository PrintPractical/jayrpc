//! The rules for the single fields, which the kinds of messages share.

use serde::de::{Deserialize, Deserializer};
use serde::ser::Serialize;
use serde_json::Value;

use crate::envelope::Envelope;
use crate::error::{Error, from_value, to_value};
use crate::limits::Reading;

const JSONRPC: &str = "jsonrpc";
pub(super) const ID: &str = "id";
pub(super) const METHOD: &str = "method";
pub(super) const PARAMS: &str = "params";
pub(super) const RESULT: &str = "result";
pub(super) const ERROR: &str = "error";

pub(super) const NOT_NULL: &str = "any value except null";

/// Reads a root object and checks its version, if it has one.
pub(super) fn read<'de, D: Deserializer<'de>>(
    deserializer: D,
    reading: &Reading<'_>,
) -> Result<Result<Envelope, Error>, D::Error> {
    // Without the version, which 1.0 does not have. So it is an extra field.
    let names = &[ID, METHOD, PARAMS, RESULT, ERROR];
    let envelope = Envelope::read(deserializer, names, reading.field_values())?;
    Ok(envelope.and_then(|envelope| {
        let is_other_version =
            (envelope.extra().iter()).any(|(name, version)| name == JSONRPC && version != "1.0");
        if is_other_version {
            let detail = r#"must be "1.0" or missing"#;
            return Err(Error::invalid_field(JSONRPC, detail));
        }
        Ok(envelope)
    }))
}

/// Params from the outside.
pub(super) fn take_params(envelope: &mut Envelope) -> Result<Value, Error> {
    match envelope.require(PARAMS)? {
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
