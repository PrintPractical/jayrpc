use serde::ser::SerializeMap;
use serde_json::Value;

use super::fields::{Fields, METHOD};
use super::{Notification, Request, Response, impl_message};
use crate::envelope::{RootMessage, WriteMessage};
use crate::error::Error;
use crate::extension::Extra;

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
    fn from_fields(fields: Fields) -> Result<Self, Error> {
        if fields.method.is_some() {
            if fields.id == Some(Value::Null) {
                Notification::from_fields(fields).map(Message::Notification)
            } else {
                Request::from_fields(fields).map(Message::Request)
            }
        } else if fields.result.is_some() || fields.error.is_some() {
            Response::from_fields(fields).map(Message::Response)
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
