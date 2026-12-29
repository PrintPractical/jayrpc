use super::fields::{ERROR, ID, METHOD, RESULT};
use super::{Notification, Request, Response, impl_message};
use crate::envelope::{Envelope, impl_any_message};
use crate::error::Error;

/// Any message, for programs that receive all kinds of them on one connection.
///
/// ```
/// use jayrpc::Message;
///
/// match Message::from_str(r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,3]}"#)? {
///     Message::Request(request) => assert_eq!(request.method(), "add"),
///     Message::Notification(_) | Message::Response(_) => unreachable!(),
/// }
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// It has a method and an id, which can be null.
    Request(Request),
    /// It has a method and no id.
    Notification(Notification),
    /// It has a result or an error.
    Response(Response),
}

impl Message {
    fn from_envelope(envelope: Envelope) -> Result<Self, Error> {
        if envelope.contains(METHOD) {
            if envelope.contains(ID) {
                Request::from_envelope(envelope).map(Message::Request)
            } else {
                Notification::from_envelope(envelope).map(Message::Notification)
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
