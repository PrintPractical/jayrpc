//! What the messages hold, and what a developer can put into them.

use std::collections::HashMap;
use std::error::Error as StdError;

use jayrpc::{Error, ErrorCode, ErrorKind, ErrorObject, Message, Notification, Request, Response};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Point {
    x: i32,
    label: Option<String>,
}

fn point() -> Point {
    Point {
        x: 1,
        label: Some("a".to_owned()),
    }
}

/// A map whose keys cannot become JSON.
fn unwritable() -> HashMap<(i32, i32), i32> {
    HashMap::from([((1, 2), 3)])
}

#[test]
fn own_types_are_params_results_and_data() {
    let request = Request::from_str(&Request::new(1, "a", point()).to_json().unwrap()).unwrap();
    assert_eq!(request.params::<Point>().unwrap(), point());

    let notification = Notification::new("a", vec![point()]);
    assert_eq!(notification.params::<[Point; 1]>().unwrap(), [point()]);

    let text = Response::success(1, point()).to_json().unwrap();
    let response = Response::from_str(&text).unwrap();
    assert_eq!(response.result::<Point>().unwrap(), point());
    assert_eq!(response.error(), None);

    let error = ErrorObject::new(7, "no").with_data(point()).unwrap();
    let text = Response::failure(1, error.clone()).to_json().unwrap();
    let response = Response::from_str(&text).unwrap();
    assert_eq!(response.error(), Some(&error));
    assert_eq!(response.error().unwrap().data::<Point>().unwrap(), point());
}

#[test]
fn text_can_be_borrowed_from_a_message() {
    let request = Request::new(1, "a", ("b", 2));
    let (text, number): (&str, i32) = request.params().unwrap();
    assert_eq!((text, number), ("b", 2));
}

#[test]
fn params_that_become_null_are_left_out() {
    let plain = r#"{"jsonrpc":"2.0","id":1,"method":"a"}"#;
    for request in [
        Request::new(1, "a", ()),
        Request::new(1, "a", None::<Point>),
        Request::from_str(plain).unwrap(),
    ] {
        assert_eq!(request.to_json().unwrap(), plain);
        request.params::<()>().unwrap();
        assert_eq!(request.params::<Option<Point>>().unwrap(), None);
        let error = request.params::<Point>().unwrap_err();
        assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("params")));
    }
}

#[test]
fn a_wrong_value_is_remembered_and_names_the_field() {
    let messages: [(Message, &str); 6] = [
        (Request::new(1, "a", 5).into(), "params"),
        (Request::new(1, "a", "b").into(), "params"),
        (Request::new(1, "a", true).into(), "params"),
        (Request::new(1, "a", unwritable()).into(), "params"),
        (Notification::new("a", 5).into(), "params"),
        (Response::success(1, unwritable()).into(), "result"),
    ];
    for (message, field) in messages {
        let error = message.to_json().unwrap_err();
        assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some(field)));
        let theirs = serde_json::to_string(&message).unwrap_err();
        assert_eq!(theirs.to_string(), error.to_string());
        let read = match &message {
            Message::Request(request) => request.params::<Value>().unwrap_err(),
            Message::Notification(notification) => notification.params::<Value>().unwrap_err(),
            Message::Response(response) => response.result::<Value>().unwrap_err(),
        };
        assert_eq!(read, error);
    }

    let error = ErrorObject::new(1, "a").with_data(unwritable()).unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("data")));
}

#[test]
fn a_value_of_another_type_names_the_field() {
    let error = Request::new(1, "a", ["b"]).params::<Vec<i32>>().unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("params")));
    let error = Response::success(1, "b").result::<i32>().unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("result")));
}

#[test]
fn a_failure_has_no_result() {
    let response = Response::failure(1, ErrorObject::new(-32000, "busy"));
    let error = response.result::<Option<i32>>().unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("result")));
    assert!(error.to_string().contains("busy (-32000)"), "{error}");
}

#[test]
fn a_result_can_be_null() {
    let text = r#"{"jsonrpc":"2.0","id":1,"result":null}"#;
    let response = Response::from_str(text).unwrap();
    assert_eq!(response, Response::success(1, ()));
    assert_eq!(response.error(), None);
    response.result::<()>().unwrap();
    assert_eq!(response.to_json().unwrap(), text);
}

#[test]
fn codes_have_names_and_a_range() {
    for (code, number) in [
        (ErrorCode::PARSE_ERROR, -32700),
        (ErrorCode::INVALID_REQUEST, -32600),
        (ErrorCode::METHOD_NOT_FOUND, -32601),
        (ErrorCode::INVALID_PARAMS, -32602),
        (ErrorCode::INTERNAL_ERROR, -32603),
    ] {
        assert_eq!(code, ErrorCode::from(number));
        assert_eq!(code.to_string(), number.to_string());
        assert!(!code.is_server_error());
    }
    for (code, is_server_error) in [
        (-32100, false),
        (-32099, true),
        (-32000, true),
        (-31999, false),
    ] {
        assert_eq!(ErrorCode::from(code).is_server_error(), is_server_error, "{code}");
    }
}

#[test]
fn missing_data_and_null_stay_as_they_are() {
    for text in [
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"a"}}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"a","data":null}}"#,
    ] {
        let response = Response::from_str(text).unwrap();
        let error = response.error().unwrap();
        assert_eq!(error.data::<Option<i32>>().unwrap(), None);
        assert_eq!(response.to_json().unwrap(), text);
    }
}

#[test]
fn the_error_works_like_every_other_in_rust() {
    fn is_an_error<T: StdError + Clone + Send + Sync + 'static>() {}
    is_an_error::<Error>();

    fn read(text: &str) -> Result<Request, Box<dyn StdError + Send + Sync>> {
        Ok(text.parse::<Request>()?)
    }
    let text = r#"{"jsonrpc":"2.0","id":true,"method":"a"}"#;
    assert_eq!(
        read(text).unwrap_err().to_string(),
        r#"invalid message: "id" must be a string, a number or null, but is a boolean"#
    );
}

#[test]
fn names_from_the_sender_are_shown_escaped() {
    let text = r#"{"a\n\u001b\u202e":1,"a\n\u001b\u202e":1}"#;
    let error = Request::from_str(text).unwrap_err();
    assert_eq!(error.field(), Some("a\n\u{1b}\u{202e}"));
    assert_eq!(
        error.to_string(),
        r#"invalid message: "a\n\u{1b}\u{202e}" appears more than once"#
    );

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Nothing {}
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","params":{"b\n\u202e":1}}"#;
    let request = Request::from_str(text).unwrap();
    let error = request.params::<Nothing>().unwrap_err().to_string();
    assert!(error.contains(r"`b\n\u{202e}`"), "{error}");
}
