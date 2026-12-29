//! The rules for the single fields, which the kinds of messages share.

use serde::de::Deserializer;
use serde::ser::{Serialize, SerializeMap};
use serde_json::Value;

use super::Id;
use crate::envelope::Envelope;
use crate::error::{Error, to_value};
use crate::limits::Reading;

pub(super) const JSONRPC: &str = "jsonrpc";
pub(super) const ID: &str = "id";
pub(super) const METHOD: &str = "method";
pub(super) const PARAMS: &str = "params";
pub(super) const RESULT: &str = "result";
pub(super) const ERROR: &str = "error";

const VERSION: &str = "2.0";

/// Reads a root object and checks its version.
pub(super) fn read<'de, D: Deserializer<'de>>(
    deserializer: D,
    reading: &Reading<'_>,
) -> Result<Result<Envelope, Error>, D::Error> {
    let names = &[JSONRPC, ID, METHOD, PARAMS, RESULT, ERROR];
    let envelope = Envelope::read(deserializer, names, reading.field_values())?;
    Ok(envelope.and_then(|mut envelope| match envelope.take(JSONRPC) {
        Some(Value::String(version)) if version == VERSION => Ok(envelope),
        Some(_) => Err(Error::invalid_field(JSONRPC, r#"must be "2.0""#)),
        None => Err(Error::missing(JSONRPC)),
    }))
}

pub(super) fn write_version<M: SerializeMap>(map: &mut M) -> Result<(), M::Error> {
    map.serialize_entry(JSONRPC, VERSION)
}

/// Refuses the fields of other kinds of messages.
pub(super) fn refuse(envelope: &Envelope, names: &[&str], kind: &str) -> Result<(), Error> {
    match names.iter().find(|name| envelope.contains(name)) {
        Some(name) => Err(Error::invalid_field(
            name,
            format!("does not belong in a {kind}"),
        )),
        None => Ok(()),
    }
}

pub(super) fn take_id(envelope: &mut Envelope) -> Result<Id, Error> {
    match envelope.take(ID) {
        Some(Value::Null) => Ok(Id::Null),
        Some(Value::Number(number)) => Ok(Id::Number(number)),
        Some(Value::String(text)) => Ok(Id::String(text)),
        Some(other) => Err(Error::wrong_type(ID, "a string, a number or null", &other)),
        None => Err(Error::missing(ID)),
    }
}

pub(super) fn take_method(envelope: &mut Envelope) -> Result<String, Error> {
    match envelope.take(METHOD) {
        Some(Value::String(method)) => Ok(method),
        Some(other) => Err(Error::wrong_type(METHOD, "a string", &other)),
        None => Err(Error::missing(METHOD)),
    }
}

const PARAMS_TYPES: &str = "an array or an object";

/// Params from the outside, where null is not the same as none.
pub(super) fn take_params(envelope: &mut Envelope) -> Result<Option<Value>, Error> {
    match envelope.take(PARAMS) {
        Some(params @ (Value::Array(_) | Value::Object(_))) => Ok(Some(params)),
        Some(other) => Err(Error::wrong_type(PARAMS, PARAMS_TYPES, &other)),
        None => Ok(None),
    }
}

/// Params from the developer, where `()` means that there are none.
pub(super) fn new_params(params: impl Serialize) -> Result<Option<Value>, Error> {
    match to_value(PARAMS, params)? {
        params @ (Value::Array(_) | Value::Object(_)) => Ok(Some(params)),
        Value::Null => Ok(None),
        other => Err(Error::wrong_value(PARAMS, PARAMS_TYPES, &other)),
    }
}
