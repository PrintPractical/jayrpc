use serde_json::Value;

use super::fields::{ERROR, ID, METHOD, RESULT};
use super::{Notification, Request, Response, impl_message};
use crate::envelope::{Envelope, impl_any_message};
use crate::error::Error;

/// Any message of JSON-RPC 1.0, for programs that receive all kinds of them on
/// one connection.
///
/// ```
/// use jayrpc::v1::Message;
///
/// match Message::from_str(r#"{"id":null,"method":"update","params":[]}"#)? {
///     Message::Notification(notification) => assert_eq!(notification.method(), "update"),
///     Message::Request(_) | Message::Response(_) => unreachable!(),
/// }
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// It has a method and an id that is not null.
    Request(Request),
    /// It has a method and an id of null.
    Notification(Notification),
    /// It has a result and an error, one of which is null.
    Response(Response),
}

impl Message {
    fn from_envelope(envelope: Envelope) -> Result<Self, Error> {
        if envelope.contains(METHOD) {
            if envelope.get(ID) == Some(&Value::Null) {
                Notification::from_envelope(envelope).map(Message::Notification)
            } else {
                Request::from_envelope(envelope).map(Message::Request)
            }
        } else if envelope.contains(RESULT) || envelope.contains(ERROR) {
            Response::from_envelope(envelope).map(Message::Response)
        } else {
            let detail = r#"is missing, and so are "result" and "error""#;
            Err(Error::invalid_field(METHOD, detail))
        }
    }
}

impl_any_message!(Message { Request, Notification, Response });
impl_message!(Message);
