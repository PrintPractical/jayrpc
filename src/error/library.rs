use std::borrow::Cow;
use std::fmt::{self, Write as _};

use serde_json::Value;

/// Says why a message could not be read, written or used.
///
/// ```
/// use jayrpc::{ErrorKind, Request};
///
/// let error = Request::from_str(r#"{"jsonrpc":"2.0","method":"add"}"#).unwrap_err();
/// assert_eq!(error.kind(), ErrorKind::InvalidMessage);
/// assert_eq!(error.field(), Some("id"));
/// assert_eq!(error.to_string(), r#"invalid message: "id" is missing"#);
/// ```
///
/// This is for the program that uses the library. What the sender may know is
/// in [`Response::for_invalid`](crate::Response::for_invalid).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    field: Option<Box<str>>,
    // Follows the name of the field, if there is one, in the text of the error.
    detail: Cow<'static, str>,
}

/// What kind of [`Error`] it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The text is not JSON.
    Parse,
    /// The text is JSON, but not a valid message.
    InvalidMessage,
    /// The text goes over one of the [`Limits`](crate::Limits).
    LimitReached,
    /// A value of the program does not fit: it cannot become JSON or cannot
    /// stand in its field, or a field cannot be read as the type asked for.
    Value,
}

impl Error {
    /// What kind of error it is.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// The name of the field that is wrong, if it is about one.
    ///
    /// It can come from the sender, and stands here as it was sent. The text of
    /// the error shows it escaped.
    pub fn field(&self) -> Option<&str> {
        self.field.as_deref()
    }

    pub(crate) fn parse(error: &serde_json::Error) -> Self {
        Error::new(ErrorKind::Parse, None, error.to_string())
    }

    /// The message as a whole is not valid.
    pub(crate) fn invalid(detail: impl Into<Cow<'static, str>>) -> Self {
        Error::new(ErrorKind::InvalidMessage, None, detail)
    }

    pub(crate) fn invalid_field(field: &str, detail: impl Into<Cow<'static, str>>) -> Self {
        Error::new(ErrorKind::InvalidMessage, Some(field), detail)
    }

    pub(crate) fn missing(field: &str) -> Self {
        Error::invalid_field(field, "is missing")
    }

    pub(crate) fn wrong_type(field: &str, expected: &str, found: &Value) -> Self {
        Error::invalid_field(field, must_be(expected, found))
    }

    pub(crate) fn limit(detail: impl Into<Cow<'static, str>>) -> Self {
        Error::new(ErrorKind::LimitReached, None, detail)
    }

    pub(crate) fn value(field: &str, detail: impl Into<Cow<'static, str>>) -> Self {
        Error::new(ErrorKind::Value, Some(field), detail)
    }

    /// The message as a whole cannot be written.
    pub(crate) fn unwritable(error: &serde_json::Error) -> Self {
        let detail = format!("the message cannot become JSON: {error}");
        Error::new(ErrorKind::Value, None, detail)
    }

    pub(crate) fn unwritable_batch(detail: impl Into<Cow<'static, str>>) -> Self {
        Error::new(ErrorKind::Value, None, detail)
    }

    /// Like `wrong_type`, for a value that comes from the program itself.
    pub(crate) fn wrong_value(field: &str, expected: &str, found: &Value) -> Self {
        Error::value(field, must_be(expected, found))
    }

    fn new(kind: ErrorKind, field: Option<&str>, detail: impl Into<Cow<'static, str>>) -> Self {
        Error {
            kind,
            field: field.map(Into::into),
            detail: detail.into(),
        }
    }
}

fn must_be(expected: &str, found: &Value) -> String {
    let found = match found {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    };
    format!("must be {expected}, but is {found}")
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.kind {
            ErrorKind::Parse => "not JSON: ",
            ErrorKind::InvalidMessage => "invalid message: ",
            ErrorKind::LimitReached => "limit reached: ",
            ErrorKind::Value => "wrong value: ",
        })?;
        if let Some(field) = &self.field {
            write!(f, "{field:?} ")?;
        }
        // The errors of serde can repeat names from the message as they are.
        for character in self.detail.chars() {
            match character {
                '"' | '\'' | '\\' => f.write_char(character)?,
                _ => write!(f, "{}", character.escape_debug())?,
            }
        }
        Ok(())
    }
}

impl std::error::Error for Error {}
