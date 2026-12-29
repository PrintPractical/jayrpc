//! Reads one text as every message type, in every way that there is.

use std::fmt::Debug;

use jayrpc::{
    Batch, Error, ErrorKind, Extension, Incoming, Limits, Message, Notification, Request, Response,
    Strict, v1,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Any value is fine, because this is about the names of the root fields.
#[derive(Debug, Serialize, Deserialize)]
pub struct Trace(pub Value);

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Auth(Value);

impl Extension for Auth {
    const NAME: &'static str = "auth";
}

/// What a text is, whatever type it is read as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Text {
    /// It is JSON. Each type can accept it, or refuse it as an invalid message.
    Json,
    /// Every type has to refuse it as broken.
    NotJson,
    /// Every type has to refuse it because of a limit.
    OverLimit,
}

/// Both ways of writing.
type Written = (Result<String, Error>, serde_json::Result<String>);

/// One way of reading a type.
type Read<T> = fn(&str) -> Result<T, Error>;

/// A type that is read. `write` gives nothing for what cannot be written.
trait Subject: DeserializeOwned + PartialEq + Debug {
    fn write(&self) -> Option<Written>;
}

macro_rules! messages {
    ($($type:ty)*) => {$(
        impl Subject for $type {
            fn write(&self) -> Option<Written> {
                Some((self.to_json(), serde_json::to_string(self)))
            }
        }

        impl<A> Subject for Strict<$type, A>
        where
            Strict<$type, A>: DeserializeOwned,
        {
            fn write(&self) -> Option<Written> {
                Some((self.to_json(), serde_json::to_string(self)))
            }
        }
    )*};
}

messages!(Message Request Notification Response);
messages!(v1::Message v1::Request v1::Notification v1::Response);

impl<M: Subject + Serialize> Subject for Batch<M>
where
    Batch<M>: DeserializeOwned,
{
    fn write(&self) -> Option<Written> {
        for error in self.iter().filter_map(|entry| entry.as_ref().err()) {
            assert_eq!(error.kind(), ErrorKind::InvalidMessage, "{error}");
            assert_answer(error);
        }
        let ours = self.to_json().map(|text| text.expect("no batch that was read is empty"));
        let theirs = serde_json::to_string(self);
        if self.iter().all(Result::is_ok) {
            return Some((ours, theirs));
        }
        ours.unwrap_err();
        theirs.unwrap_err();
        None
    }
}

impl<M: Subject + Serialize> Subject for Incoming<M>
where
    Incoming<M>: DeserializeOwned,
    Batch<M>: DeserializeOwned,
{
    fn write(&self) -> Option<Written> {
        match self {
            Incoming::Single(message) => message.write(),
            Incoming::Batch(batch) => batch.write(),
        }
    }
}

/// The answer is the same text whatever was sent, so it can hold nothing of it.
fn assert_answer(error: &Error) {
    let (code, message) = match error.kind() {
        ErrorKind::Parse => (-32700, "Parse error"),
        _ => (-32600, "Invalid Request"),
    };
    let error_object = format!(r#"{{"code":{code},"message":"{message}"}}"#);
    assert_eq!(
        Response::for_invalid(error).to_json().unwrap(),
        format!(r#"{{"jsonrpc":"2.0","id":null,"error":{error_object}}}"#)
    );
    assert_eq!(
        v1::Response::for_invalid(error).to_json().unwrap(),
        format!(r#"{{"result":null,"error":{error_object},"id":null}}"#)
    );
}

/// Checks one type, and says whether it accepts the text. `ways` are the ways
/// of the library itself, which all have to give the same.
fn accepts<T: Subject>(text: &str, is: Text, ways: [Read<T>; 3]) -> bool {
    // The start is enough to find a text, and some are very long.
    let shown: String = text.chars().take(300).collect();
    let name = std::any::type_name::<T>();

    let [ours, parsed, limited] = ways.map(|read| read(text));
    assert_eq!(ours, parsed, "{name}: {shown}");
    assert_eq!(ours, limited, "{name}: {shown}");
    let theirs = serde_json::from_str::<T>(text);
    let message = match (ours, theirs) {
        (Ok(ours), Ok(theirs)) => {
            assert_eq!(ours, theirs, "{name}: {shown}");
            ours
        }
        (Err(ours), Err(theirs)) => {
            let kind = match is {
                Text::Json => ErrorKind::InvalidMessage,
                Text::NotJson => ErrorKind::Parse,
                Text::OverLimit => ErrorKind::LimitReached,
            };
            assert_eq!(ours.kind(), kind, "{name}: {shown}: {ours}");
            if kind != ErrorKind::Parse {
                let theirs = theirs.to_string();
                assert!(theirs.starts_with(&ours.to_string()), "{name}: {shown}: {theirs}");
            }
            assert_answer(&ours);
            return false;
        }
        (ours, theirs) => panic!("{name}: {shown}: {ours:?}, but serde_json {theirs:?}"),
    };
    assert_eq!(is, Text::Json, "{name} accepts {shown}");

    if let Some((ours, theirs)) = message.write() {
        let written = ours.unwrap();
        assert_eq!(written, theirs.unwrap(), "{name}: {shown}");
        assert_eq!(ways[0](&written).as_ref(), Ok(&message), "{name}: {shown}");
    }
    true
}

/// Checks a text with every type, and gives the names of those that accept it.
pub fn check(text: &str, is: Text) -> Vec<&'static str> {
    let mut accepting = Vec::new();
    macro_rules! check {
        ($($type:ty),*) => {$(
            let ways: [Read<$type>; 3] = [
                |text| <$type>::from_str(text),
                |text| text.parse(),
                |text| Limits::default().from_str(text),
            ];
            if accepts(text, is, ways) {
                accepting.push(stringify!($type));
            }
        )*};
    }
    macro_rules! check_strict_too {
        ($($type:ty),*) => {$(
            check!($type, Strict<$type>, Strict<$type, Trace>, Strict<$type, (Trace, Auth)>);
        )*};
    }
    macro_rules! check_batches_too {
        ($($type:ty),*) => {$(
            check_strict_too!($type);
            check!(
                Batch<$type>,
                Batch<Strict<$type>>,
                Batch<Strict<$type, Trace>>,
                Batch<Strict<$type, (Trace, Auth)>>,
                Incoming<$type>,
                Incoming<Strict<$type>>,
                Incoming<Strict<$type, Trace>>,
                Incoming<Strict<$type, (Trace, Auth)>>
            );
        )*};
    }
    check_batches_too!(Message, Request, Notification, Response);
    check_strict_too!(v1::Message, v1::Request, v1::Notification, v1::Response);
    accepting
}
