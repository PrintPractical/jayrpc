use serde::ser::SerializeMap;

use super::fields::{ERROR, ID, METHOD, RESULT};
use super::{Notification, Request, Response, impl_message};
use crate::envelope::{Envelope, RootMessage, WriteMessage};
use crate::error::Error;
use crate::extension::Extra;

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

impl RootMessage for Message {
    fn extra(&self) -> &Extra {
        match self {
            Message::Request(request) => request.extra(),
            Message::Notification(notification) => notification.extra(),
            Message::Response(response) => response.extra(),
        }
    }

    fn extra_mut(&mut self) -> &mut Extra {
        match self {
            Message::Request(request) => request.extra_mut(),
            Message::Notification(notification) => notification.extra_mut(),
            Message::Response(response) => response.extra_mut(),
        }
    }
}

impl WriteMessage for Message {
    fn check(&self) -> Result<(), Error> {
        match self {
            Message::Request(request) => request.check(),
            Message::Notification(notification) => notification.check(),
            Message::Response(response) => response.check(),
        }
    }

    fn write_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        match self {
            Message::Request(request) => request.write_fields(map),
            Message::Notification(notification) => notification.write_fields(map),
            Message::Response(response) => response.write_fields(map),
        }
    }
}

impl_message!(Message);

impl From<Request> for Message {
    fn from(request: Request) -> Self {
        Message::Request(request)
    }
}

impl From<Notification> for Message {
    fn from(notification: Notification) -> Self {
        Message::Notification(notification)
    }
}

impl From<Response> for Message {
    fn from(response: Response) -> Self {
        Message::Response(response)
    }
}
