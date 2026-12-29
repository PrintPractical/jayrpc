use serde::de::Deserialize;
use serde::ser::{Serialize, SerializeMap};
use serde_json::Value;

use super::fields::{self, ERROR, Fields, ID, METHOD, NOT_NULL, PARAMS, RESULT};
use super::impl_message;
use crate::envelope::{RootMessage, WriteMessage};
use crate::error::Error;
use crate::extension::Extra;

/// A call of a method that wants an answer, in JSON-RPC 1.0.
///
/// ```
/// use jayrpc::v1::Request;
///
/// let request = Request::new(1, "add", (2, 3));
/// let text = request.to_json()?;
/// assert_eq!(text, r#"{"id":1,"method":"add","params":[2,3]}"#);
///
/// let request = Request::from_str(&text)?;
/// assert_eq!(request.method(), "add");
/// let (a, b): (i32, i32) = request.params()?;
/// assert_eq!(a + b, 5);
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    // It is null only if `new` was given that.
    id: Value,
    method: String,
    // The error is the one that `new` could not give.
    params: Result<Value, Error>,
    extra: Extra,
}

impl Request {
    /// A request with params of any type that serde can write as an array, such
    /// as a tuple or a `Vec`. Params that become null, such as `()`, become an
    /// empty array.
    ///
    /// Params of any other type are an error, which comes when the request is
    /// written, or its params are read. The id can be a number, a text or any
    /// other JSON value. An id of null is an error when the request is written,
    /// because that would be a [`Notification`](super::Notification).
    pub fn new(id: impl Into<Value>, method: impl Into<String>, params: impl Serialize) -> Self {
        Request {
            id: id.into(),
            method: method.into(),
            params: fields::new_params(params),
            extra: Extra::default(),
        }
    }

    /// The id that the answer has to have as well.
    pub fn id(&self) -> &Value {
        &self.id
    }

    /// The name of the method.
    pub fn method(&self) -> &str {
        &self.method
    }

    /// The params, read as a type of your own. If there are none, `()` and
    /// `Option` accept them as well.
    pub fn params<'a, T: Deserialize<'a>>(&'a self) -> Result<T, Error> {
        fields::params_as(&self.params)
    }

    pub(super) fn from_fields(fields: Fields) -> Result<Self, Error> {
        fields::refuse(RESULT, &fields.result, "request")?;
        fields::refuse(ERROR, &fields.error, "request")?;
        let method = fields::read_method(fields.method)?;
        let id = fields::require(ID, fields.id)?;
        if id.is_null() {
            return Err(Error::wrong_type(ID, NOT_NULL, &id));
        }
        Ok(Request {
            id,
            method,
            params: Ok(fields::read_params(fields.params)?),
            extra: fields.extra,
        })
    }
}

impl RootMessage for Request {
    fn extra(&self) -> &Extra {
        &self.extra
    }

    fn extra_mut(&mut self) -> &mut Extra {
        &mut self.extra
    }
}

impl WriteMessage for Request {
    fn check(&self) -> Result<(), Error> {
        if self.id.is_null() {
            return Err(Error::wrong_value(ID, NOT_NULL, &self.id));
        }
        self.params.as_ref().map(drop).map_err(Clone::clone)
    }

    fn write_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        map.serialize_entry(ID, &self.id)?;
        map.serialize_entry(METHOD, &self.method)?;
        if let Ok(params) = &self.params {
            map.serialize_entry(PARAMS, params)?;
        }
        Ok(())
    }
}

impl_message!(Request);
