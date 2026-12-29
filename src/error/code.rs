use std::fmt;

use serde::ser::{Serialize, Serializer};

/// The code of an [`ErrorObject`](crate::ErrorObject), which says what kind of
/// error it is.
///
/// The codes of the specification have names. Every other number can be used
/// for errors of your own:
///
/// ```
/// use jayrpc::ErrorCode;
///
/// assert_eq!(ErrorCode::METHOD_NOT_FOUND.as_i64(), -32601);
/// assert!(ErrorCode::from(-32000).is_server_error());
/// assert!(!ErrorCode::from(7).is_server_error());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ErrorCode(i64);

impl ErrorCode {
    /// -32700: the text is not JSON.
    pub const PARSE_ERROR: ErrorCode = ErrorCode(-32700);
    /// -32600: the JSON is not a valid message.
    pub const INVALID_REQUEST: ErrorCode = ErrorCode(-32600);
    /// -32601: there is no such method.
    pub const METHOD_NOT_FOUND: ErrorCode = ErrorCode(-32601);
    /// -32602: the params do not fit the method.
    pub const INVALID_PARAMS: ErrorCode = ErrorCode(-32602);
    /// -32603: something went wrong inside of the JSON-RPC server.
    pub const INTERNAL_ERROR: ErrorCode = ErrorCode(-32603);

    /// The code as a number.
    pub const fn as_i64(self) -> i64 {
        self.0
    }

    /// Whether the code is one of -32099 to -32000, which the specification
    /// leaves to servers for errors of their own.
    pub const fn is_server_error(self) -> bool {
        -32099 <= self.0 && self.0 <= -32000
    }
}

impl From<i64> for ErrorCode {
    fn from(code: i64) -> Self {
        ErrorCode(code)
    }
}

impl From<i32> for ErrorCode {
    fn from(code: i32) -> Self {
        ErrorCode(code.into())
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(self.0)
    }
}
