use serde::de::Deserialize;
use serde::ser::{Serialize, SerializeMap};
use serde_json::Value;

use super::fields::{self, ERROR, Fields, ID, METHOD, NOT_NULL, PARAMS, RESULT};
use super::impl_message;
use crate::envelope::{RootMessage, WriteMessage};
use crate::error::{Error, ErrorObject, from_value, to_value};
use crate::extension::Extra;

/// The answer to a request: a result, or an error, in JSON-RPC 1.0.
///
/// ```
/// use jayrpc::v1::Response;
///
/// let response = Response::success(1, 5);
/// assert_eq!(response.to_json()?, r#"{"result":5,"error":null,"id":1}"#);
/// assert_eq!(response.result::<i32>()?, 5);
///
/// let response = Response::failure(1, "no such method");
/// assert_eq!(response.to_json()?, r#"{"result":null,"error":"no such method","id":1}"#);
/// assert_eq!(response.error::<String>()?.as_deref(), Some("no such method"));
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    id: Value,
    outcome: Outcome,
    extra: Extra,
}

// The errors of the library are those that the constructors could not give.
#[derive(Clone, Debug, PartialEq)]
enum Outcome {
    Success(Result<Value, Error>),
    Failure(Result<Value, Error>),
}

impl Response {
    /// The answer to a request that worked, with a result of any type that
    /// serde can write.
    ///
    /// A result that cannot become JSON is an error, which comes when the
    /// response is written, or its result is read.
    pub fn success(id: impl Into<Value>, result: impl Serialize) -> Self {
        Response::new(id.into(), Outcome::Success(to_value(RESULT, result)))
    }

    /// The answer to a request that failed, with an error of any type that
    /// serde can write, such as a text or an [`ErrorObject`].
    ///
    /// An error that becomes null, which would mean success, or that cannot
    /// become JSON, is an error when the response is written or read from.
    pub fn failure(id: impl Into<Value>, error: impl Serialize) -> Self {
        let error = to_value(ERROR, error).and_then(|error| match error {
            Value::Null => Err(Error::wrong_value(ERROR, NOT_NULL, &error)),
            error => Ok(error),
        });
        Response::new(id.into(), Outcome::Failure(error))
    }

    /// The answer to a text that could not be read as a message: "Parse error"
    /// if it is not JSON, and "Invalid Request" for everything else. The id is
    /// null, and nothing tells the sender what exactly was wrong.
    ///
    /// The specification of 1.0 has no codes. These are the ones of 2.0.
    ///
    /// ```
    /// use jayrpc::v1::{Request, Response};
    ///
    /// let error = Request::from_str("{").unwrap_err();
    /// assert_eq!(
    ///     Response::for_invalid(&error).to_json()?,
    ///     r#"{"result":null,"error":{"code":-32700,"message":"Parse error"},"id":null}"#,
    /// );
    /// # Ok::<(), jayrpc::Error>(())
    /// ```
    pub fn for_invalid(error: &Error) -> Self {
        Response::failure(Value::Null, ErrorObject::for_invalid(error))
    }

    fn new(id: Value, outcome: Outcome) -> Self {
        Response {
            id,
            outcome,
            extra: Extra::default(),
        }
    }

    /// The id of the request that this answers, or null if that is not known.
    pub fn id(&self) -> &Value {
        &self.id
    }

    /// The result, read as a type of your own. It is an error if the request
    /// failed, which [`Response::error`] tells apart.
    pub fn result<'a, T: Deserialize<'a>>(&'a self) -> Result<T, Error> {
        match &self.outcome {
            Outcome::Success(Ok(result)) => from_value(RESULT, result),
            Outcome::Failure(Ok(error)) => Err(Error::value(
                RESULT,
                format!("is not there, because the request failed: {error}"),
            )),
            Outcome::Success(Err(error)) | Outcome::Failure(Err(error)) => Err(error.clone()),
        }
    }

    /// The error, read as a type of your own, or `None` if the request worked.
    pub fn error<'a, T: Deserialize<'a>>(&'a self) -> Result<Option<T>, Error> {
        match &self.outcome {
            Outcome::Success(_) => Ok(None),
            Outcome::Failure(Ok(error)) => from_value(ERROR, error).map(Some),
            Outcome::Failure(Err(error)) => Err(error.clone()),
        }
    }

    pub(super) fn from_fields(fields: Fields) -> Result<Self, Error> {
        fields::refuse(METHOD, &fields.method, "response")?;
        fields::refuse(PARAMS, &fields.params, "response")?;
        let result = fields::require(RESULT, fields.result)?;
        let error = fields::require(ERROR, fields.error)?;
        let outcome = match (result, error) {
            (result, Value::Null) => Outcome::Success(Ok(result)),
            (Value::Null, error) => Outcome::Failure(Ok(error)),
            _ => {
                let detail = r#"must be null, because "result" is not"#;
                return Err(Error::invalid_field(ERROR, detail));
            }
        };
        Ok(Response {
            id: fields::require(ID, fields.id)?,
            outcome,
            extra: fields.extra,
        })
    }
}

impl RootMessage for Response {
    fn extra(&self) -> &Extra {
        &self.extra
    }

    fn extra_mut(&mut self) -> &mut Extra {
        &mut self.extra
    }
}

impl WriteMessage for Response {
    fn check(&self) -> Result<(), Error> {
        match &self.outcome {
            Outcome::Success(value) | Outcome::Failure(value) => {
                value.as_ref().map(drop).map_err(Clone::clone)
            }
        }
    }

    fn write_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        let (result, error) = match &self.outcome {
            Outcome::Success(result) => (result.as_ref().ok(), None),
            Outcome::Failure(error) => (None, error.as_ref().ok()),
        };
        // None is written as null.
        map.serialize_entry(RESULT, &result)?;
        map.serialize_entry(ERROR, &error)?;
        map.serialize_entry(ID, &self.id)
    }
}

impl_message!(Response);
