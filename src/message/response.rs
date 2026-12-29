use serde::de::Deserialize;
use serde::ser::{Serialize, SerializeMap};
use serde_json::Value;

use super::fields::{self, ERROR, ID, METHOD, PARAMS, RESULT};
use super::{Id, impl_message};
use crate::envelope::{Envelope, RootMessage, WriteMessage};
use crate::error::{Error, ErrorObject, from_value, to_value};
use crate::extension::Extra;

/// The answer to a request: a result, or an error.
///
/// ```
/// use jayrpc::{ErrorCode, ErrorObject, Response};
///
/// let response = Response::success(1, 5);
/// assert_eq!(response.to_json()?, r#"{"jsonrpc":"2.0","id":1,"result":5}"#);
/// assert_eq!(response.result::<i32>()?, 5);
///
/// let error = ErrorObject::new(ErrorCode::METHOD_NOT_FOUND, "Method not found");
/// let response = Response::failure(1, error);
/// assert_eq!(response.error().unwrap().code(), ErrorCode::METHOD_NOT_FOUND);
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    id: Id,
    outcome: Outcome,
    extra: Extra,
}

#[derive(Clone, Debug, PartialEq)]
enum Outcome {
    // The error is the one that `success` could not give.
    Success(Result<Value, Error>),
    Failure(ErrorObject),
}

impl Response {
    /// The answer to a request that worked, with a result of any type that
    /// serde can write.
    ///
    /// A result that cannot become JSON is an error, which comes when the
    /// response is written, or its result is read.
    pub fn success(id: impl Into<Id>, result: impl Serialize) -> Self {
        Response::new(id.into(), Outcome::Success(to_value(RESULT, result)))
    }

    /// The answer to a request that failed.
    pub fn failure(id: impl Into<Id>, error: ErrorObject) -> Self {
        Response::new(id.into(), Outcome::Failure(error))
    }

    /// The answer to a text that could not be read as a message: "Parse error"
    /// if it is not JSON, and "Invalid Request" for everything else. The id is
    /// null, and nothing tells the sender what exactly was wrong.
    ///
    /// ```
    /// use jayrpc::{Request, Response};
    ///
    /// let error = Request::from_str("{").unwrap_err();
    /// assert_eq!(
    ///     Response::for_invalid(&error).to_json()?,
    ///     r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#,
    /// );
    /// # Ok::<(), jayrpc::Error>(())
    /// ```
    pub fn for_invalid(error: &Error) -> Self {
        Response::failure(Id::Null, ErrorObject::for_invalid(error))
    }

    fn new(id: Id, outcome: Outcome) -> Self {
        Response {
            id,
            outcome,
            extra: Extra::default(),
        }
    }

    /// The id of the request that this answers, or null if that is not known.
    pub fn id(&self) -> &Id {
        &self.id
    }

    /// The result, read as a type of your own. It is an error if the request
    /// failed, which [`Response::error`] tells apart.
    pub fn result<'a, T: Deserialize<'a>>(&'a self) -> Result<T, Error> {
        match &self.outcome {
            Outcome::Success(Ok(result)) => from_value(RESULT, result),
            Outcome::Success(Err(error)) => Err(error.clone()),
            Outcome::Failure(error) => Err(Error::value(
                RESULT,
                format!(
                    "is not there, because the request failed: {} ({})",
                    error.message(),
                    error.code(),
                ),
            )),
        }
    }

    /// The error, if the request failed.
    pub fn error(&self) -> Option<&ErrorObject> {
        match &self.outcome {
            Outcome::Success(_) => None,
            Outcome::Failure(error) => Some(error),
        }
    }

    pub(super) fn from_envelope(mut envelope: Envelope) -> Result<Self, Error> {
        fields::refuse(&envelope, &[METHOD, PARAMS], "response")?;
        let outcome = match (envelope.take(RESULT), envelope.take(ERROR)) {
            (Some(result), None) => Outcome::Success(Ok(result)),
            (None, Some(error)) => Outcome::Failure(ErrorObject::from_field(error)?),
            (Some(_), Some(_)) => {
                let detail = r#"cannot stand next to "result""#;
                return Err(Error::invalid_field(ERROR, detail));
            }
            (None, None) => {
                let detail = r#"is missing, and so is "error""#;
                return Err(Error::invalid_field(RESULT, detail));
            }
        };
        Ok(Response {
            id: fields::take_id(&mut envelope)?,
            outcome,
            extra: envelope.into_extra(),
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
            Outcome::Success(Err(error)) => Err(error.clone()),
            _ => Ok(()),
        }
    }

    fn write_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        fields::write_version(map)?;
        map.serialize_entry(ID, &self.id)?;
        match &self.outcome {
            Outcome::Success(Ok(result)) => map.serialize_entry(RESULT, result),
            Outcome::Success(Err(_)) => Ok(()),
            Outcome::Failure(error) => map.serialize_entry(ERROR, error),
        }
    }
}

impl_message!(Response);
