//! The examples of the 2.0 specification, except for batches.

use jayrpc::{ErrorCode, ErrorKind, ErrorObject, Id, Message, Notification, Request, Response};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Subtraction {
    subtrahend: i32,
    minuend: i32,
}

/// Both ways, as the type itself and as any message.
macro_rules! assert_same {
    ($type:ident, $message:expr, $text:expr) => {{
        let message: $type = $message;
        assert_eq!(message.to_json().unwrap(), $text);
        assert_eq!($type::from_str($text).unwrap(), message);
        let any = Message::from_str($text).unwrap();
        assert_eq!(any.to_json().unwrap(), $text);
        assert_eq!(any, message.into());
    }};
}

#[test]
fn positional_params() {
    assert_same!(
        Request,
        Request::new(1, "subtract", [42, 23]),
        r#"{"jsonrpc":"2.0","id":1,"method":"subtract","params":[42,23]}"#
    );
    assert_same!(
        Response,
        Response::success(1, 19),
        r#"{"jsonrpc":"2.0","id":1,"result":19}"#
    );
    assert_same!(
        Response,
        Response::success(2, -19),
        r#"{"jsonrpc":"2.0","id":2,"result":-19}"#
    );
}

#[test]
fn named_params() {
    // As the specification has it, with the id last and spaces.
    let text = r#"{"jsonrpc": "2.0", "method": "subtract", "params": {"subtrahend": 23, "minuend": 42}, "id": 3}"#;
    let params = Subtraction {
        subtrahend: 23,
        minuend: 42,
    };
    let request = Request::from_str(text).unwrap();
    assert_eq!(request, Request::new(3, "subtract", &params));
    assert_eq!(request.id(), &Id::from(3));
    assert_eq!(request.method(), "subtract");
    assert_eq!(request.params::<Subtraction>().unwrap(), params);

    let written = request.to_json().unwrap();
    assert!(written.starts_with(r#"{"jsonrpc":"2.0","id":3,"method":"subtract","params":{"#));
    assert_eq!(Request::from_str(&written).unwrap(), request);
}

#[test]
fn notifications() {
    assert_same!(
        Notification,
        Notification::new("update", [1, 2, 3, 4, 5]),
        r#"{"jsonrpc":"2.0","method":"update","params":[1,2,3,4,5]}"#
    );
    assert_same!(
        Notification,
        Notification::new("foobar", ()),
        r#"{"jsonrpc":"2.0","method":"foobar"}"#
    );
}

#[test]
fn method_that_does_not_exist() {
    assert_same!(
        Request,
        Request::new("1", "foobar", ()),
        r#"{"jsonrpc":"2.0","id":"1","method":"foobar"}"#
    );
    let error = ErrorObject::new(ErrorCode::METHOD_NOT_FOUND, "Method not found");
    assert_same!(
        Response,
        Response::failure("1", error),
        r#"{"jsonrpc":"2.0","id":"1","error":{"code":-32601,"message":"Method not found"}}"#
    );
}

#[test]
fn invalid_json() {
    let text = r#"{"jsonrpc": "2.0", "method": "foobar, "params": "bar", "baz]"#;
    let error = Message::from_str(text).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Parse);
    let answer = r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#;
    assert_same!(Response, Response::for_invalid(&error), answer);
}

#[test]
fn invalid_request() {
    let text = r#"{"jsonrpc": "2.0", "method": 1, "params": "bar"}"#;
    let error = Message::from_str(text).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidMessage);
    assert_eq!(error.field(), Some("method"));
    let answer =
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid Request"}}"#;
    assert_same!(Response, Response::for_invalid(&error), answer);
}
