use serde::de::Deserialize;
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Value;

use super::{Error, ErrorCode, ErrorKind, from_value, to_value};

/// The error in a response: a code, a message and optional data.
///
/// ```
/// use jayrpc::{ErrorCode, ErrorObject};
///
/// let error = ErrorObject::new(ErrorCode::INVALID_PARAMS, "Two numbers, please")
///     .with_data(["a", "b"])?;
/// assert_eq!(error.code(), ErrorCode::INVALID_PARAMS);
/// assert_eq!(error.data::<Vec<String>>()?, ["a", "b"]);
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorObject {
    code: ErrorCode,
    message: String,
    data: Option<Value>,
}

impl ErrorObject {
    /// An error without data. The code can be one of the names in
    /// [`ErrorCode`] or a number.
    pub fn new(code: impl Into<ErrorCode>, message: impl Into<String>) -> Self {
        ErrorObject {
            code: code.into(),
            message: message.into(),
            data: None,
        }
    }

    /// The same error with data, which can be of any type that serde can write.
    /// It is an error if the data cannot become JSON.
    pub fn with_data(mut self, data: impl Serialize) -> Result<Self, Error> {
        self.data = Some(to_value("data", data)?);
        Ok(self)
    }

    /// What kind of error it is.
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    /// The error in a short sentence.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The data, read as a type of your own. Missing data is read like `null`,
    /// so an `Option` accepts both.
    pub fn data<'a, T: Deserialize<'a>>(&'a self) -> Result<T, Error> {
        from_value("data", self.data.as_ref().unwrap_or(&Value::Null))
    }

    /// What a sender may know about a text that could not be read.
    pub(crate) fn for_invalid(error: &Error) -> Self {
        match error.kind() {
            ErrorKind::Parse => ErrorObject::new(ErrorCode::PARSE_ERROR, "Parse error"),
            _ => ErrorObject::new(ErrorCode::INVALID_REQUEST, "Invalid Request"),
        }
    }

    /// Reads the field `error` of a response.
    pub(crate) fn from_field(value: Value) -> Result<Self, Error> {
        let mut object = match value {
            Value::Object(object) => object,
            other => return Err(Error::wrong_type("error", "an object", &other)),
        };
        let Some(code) = object.get("code").and_then(Value::as_i64) else {
            let detail = "must have a code that is an integer";
            return Err(Error::invalid_field("error", detail));
        };
        let Some(Value::String(message)) = object.remove("message") else {
            let detail = "must have a message that is a string";
            return Err(Error::invalid_field("error", detail));
        };
        Ok(ErrorObject {
            code: code.into(),
            message,
            data: object.remove("data"),
        })
    }
}

impl Serialize for ErrorObject {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("code", &self.code)?;
        map.serialize_entry("message", &self.message)?;
        if let Some(data) = &self.data {
            map.serialize_entry("data", data)?;
        }
        map.end()
    }
}
