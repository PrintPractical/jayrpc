//! The messages of JSON-RPC 1.0: the forms of its specification, the rules for
//! reading, and what they share with 2.0.

use std::collections::HashMap;
use std::fmt::Debug;
use std::str::FromStr;

use jayrpc::v1::{Message, Notification, Request, Response};
use jayrpc::{Error, ErrorCode, ErrorKind, ErrorObject, Extension, Limits, Strict};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use ErrorKind::{InvalidMessage, LimitReached, Parse};

/// An extension that holds one number.
macro_rules! extension {
    ($type:ident, $name:literal) => {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct $type(i32);

        impl Extension for $type {
            const NAME: &'static str = $name;
        }
    };
}

extension!(Trace, "trace");
extension!(Auth, "auth");

const PLAIN: &str = r#"{"id":1,"method":"a","params":[]}"#;
const TRACE: &str = r#"{"id":1,"method":"a","params":[],"trace":1}"#;
const BOTH: &str = r#"{"id":1,"method":"a","params":[],"auth":2,"trace":1}"#;
const VERSION: &str = r#"{"id":1,"method":"a","params":[],"jsonrpc":"1.0"}"#;

/// Reads in every way that there is, and checks that all of them agree.
fn read<T>(text: &str) -> Result<T, Error>
where
    T: FromStr<Err = Error> + DeserializeOwned + Serialize + PartialEq + Debug,
{
    let ours = text.parse::<T>();
    let theirs = serde_json::from_str::<T>(text);
    match (&ours, theirs) {
        (Ok(ours), Ok(theirs)) => {
            assert_eq!(ours, &theirs, "{text}");
            let value = serde_json::from_str::<Value>(text).unwrap();
            assert_eq!(ours, &serde_json::from_value::<T>(value).unwrap(), "{text}");
        }
        (Err(ours), Err(theirs)) if ours.kind() != Parse => {
            assert!(theirs.to_string().starts_with(&ours.to_string()), "{text}: {theirs}");
        }
        (Err(_), Err(_)) => {}
        (ours, theirs) => panic!("{text}: {ours:?}, but serde_json {theirs:?}"),
    }
    ours
}

#[track_caller]
fn assert_refused<T>(text: &str, kind: ErrorKind, field: Option<&str>)
where
    T: FromStr<Err = Error> + DeserializeOwned + Serialize + PartialEq + Debug,
{
    let error = read::<T>(text).unwrap_err();
    assert_eq!((error.kind(), error.field()), (kind, field), "{text}: {error}");
}

/// Both ways, as the type itself and as any message.
macro_rules! assert_same {
    ($type:ident, $message:expr, $text:expr) => {{
        let message: $type = $message;
        assert_eq!(message.to_json().unwrap(), $text);
        assert_eq!(serde_json::to_string(&message).unwrap(), $text);
        assert_eq!(read::<$type>($text).unwrap(), message);
        let any = read::<Message>($text).unwrap();
        assert_eq!(any.to_json().unwrap(), $text);
        assert_eq!(any, message.into());
    }};
}

#[test]
fn the_forms_of_the_specification() {
    assert_same!(
        Request,
        Request::new(1, "echo", ["Hello JSON-RPC"]),
        r#"{"id":1,"method":"echo","params":["Hello JSON-RPC"]}"#
    );
    assert_same!(
        Response,
        Response::success(1, "Hello JSON-RPC"),
        r#"{"result":"Hello JSON-RPC","error":null,"id":1}"#
    );
    assert_same!(
        Notification,
        Notification::new("handleMessage", ("user1", "we were just talking")),
        r#"{"id":null,"method":"handleMessage","params":["user1","we were just talking"]}"#
    );
    assert_same!(
        Response,
        Response::failure(1, "no"),
        r#"{"result":null,"error":"no","id":1}"#
    );

    // As the specification has it, with the id last and spaces.
    let text = r#"{ "method": "postMessage", "params": ["Hello all!"], "id": 99}"#;
    let request = read::<Request>(text).unwrap();
    assert_eq!(request, Request::new(99, "postMessage", ["Hello all!"]));
    assert_eq!(request.id(), 99);
    assert_eq!(request.method(), "postMessage");
    assert_eq!(request.params::<(String,)>().unwrap().0, "Hello all!");
}

#[test]
fn an_id_is_any_value_except_null() {
    for id in [
        json!(1),
        json!(1.5),
        json!("a"),
        json!(false),
        json!([1, null]),
        json!({"a": {}}),
    ] {
        let text = format!(r#"{{"id":{id},"method":"a","params":[]}}"#);
        assert_same!(Request, Request::new(id.clone(), "a", ()), text.as_str());
        let text = format!(r#"{{"result":1,"error":null,"id":{id}}}"#);
        assert_same!(Response, Response::success(id.clone(), 1), text.as_str());
        assert_eq!(read::<Response>(&text).unwrap().id(), &id);
    }
}

#[test]
fn an_id_of_null_is_a_notification_but_a_request_in_2_0() {
    let text = r#"{"id":null,"method":"a","params":[]}"#;
    assert!(matches!(read(text).unwrap(), Message::Notification(_)));
    assert_refused::<Request>(text, InvalidMessage, Some("id"));
    assert_refused::<Notification>(PLAIN, InvalidMessage, Some("id"));

    let text = r#"{"jsonrpc":"2.0","id":null,"method":"a","params":[]}"#;
    assert!(matches!(
        read::<jayrpc::Message>(text).unwrap(),
        jayrpc::Message::Request(_)
    ));
}

#[test]
fn a_call_needs_all_of_its_fields_with_the_right_types() {
    for (text, field) in [
        (r#"{"id":1,"params":[]}"#, "method"),
        (r#"{"method":"a","params":[]}"#, "id"),
        (r#"{"id":1,"method":"a"}"#, "params"),
    ] {
        assert_refused::<Request>(text, InvalidMessage, Some(field));
        assert_refused::<Message>(text, InvalidMessage, Some(field));
    }
    let missing = r#"{"method":"a","params":[]}"#;
    assert_refused::<Notification>(missing, InvalidMessage, Some("id"));
    let missing = r#"{"id":null,"method":"a"}"#;
    assert_refused::<Notification>(missing, InvalidMessage, Some("params"));

    for params in ["null", "1", "true", r#""b""#, "{}"] {
        let text = format!(r#"{{"id":1,"method":"a","params":{params}}}"#);
        assert_refused::<Request>(&text, InvalidMessage, Some("params"));
        let text = format!(r#"{{"id":null,"method":"a","params":{params}}}"#);
        assert_refused::<Notification>(&text, InvalidMessage, Some("params"));
    }
    for method in ["null", "1", "[]", "{}"] {
        let text = format!(r#"{{"id":1,"method":{method},"params":[]}}"#);
        assert_refused::<Request>(&text, InvalidMessage, Some("method"));
        assert_refused::<Message>(&text, InvalidMessage, Some("method"));
    }
}

#[test]
fn a_response_needs_all_of_its_fields_and_one_outcome() {
    for (text, field) in [
        (r#"{"error":null,"id":1}"#, "result"),
        (r#"{"result":null,"id":1}"#, "error"),
        (r#"{"result":1,"error":null}"#, "id"),
        (r#"{"result":1,"error":2,"id":1}"#, "error"),
        (r#"{"result":1,"error":false,"id":1}"#, "error"),
        (r#"{"result":1,"error":null,"id":1,"params":[]}"#, "params"),
    ] {
        assert_refused::<Response>(text, InvalidMessage, Some(field));
        assert_refused::<Message>(text, InvalidMessage, Some(field));
    }

    let text = r#"{"result":null,"error":null,"id":1}"#;
    assert_same!(Response, Response::success(1, ()), text);
    let response = read::<Response>(text).unwrap();
    response.result::<()>().unwrap();
    assert_eq!(response.error::<Value>().unwrap(), None);
}

#[test]
fn a_method_does_not_stand_next_to_an_outcome() {
    for id in ["1", "null"] {
        for field in ["result", "error"] {
            let text = format!(r#"{{"id":{id},"method":"a","params":[],"{field}":null}}"#);
            assert_refused::<Message>(&text, InvalidMessage, Some(field));
        }
    }
    let text = r#"{"id":1,"method":"a","params":[],"result":1,"error":null}"#;
    assert_refused::<Request>(text, InvalidMessage, Some("result"));
    assert_refused::<Response>(text, InvalidMessage, Some("method"));
    let text = r#"{"id":null,"method":"a","params":[],"error":null}"#;
    assert_refused::<Notification>(text, InvalidMessage, Some("error"));
}

#[test]
fn a_version_of_1_0_is_an_extra_field() {
    assert_eq!(read::<Request>(VERSION).unwrap().to_json().unwrap(), VERSION);
    assert_refused::<Strict<Request>>(VERSION, InvalidMessage, Some("jsonrpc"));
    assert_refused::<Strict<Message, Trace>>(VERSION, InvalidMessage, Some("jsonrpc"));
    let error = read::<Request>(VERSION).unwrap().deny_extensions().unwrap_err();
    assert_eq!(error.field(), Some("jsonrpc"));

    // Even a type that claims the name does not allow it.
    extension!(Claim, "jsonrpc");
    assert_refused::<Strict<Request, Claim>>(VERSION, InvalidMessage, Some("jsonrpc"));

    let response = r#"{"result":1,"error":null,"id":1,"jsonrpc":"1.0"}"#;
    assert_eq!(read::<Response>(response).unwrap().to_json().unwrap(), response);

    for version in [r#""2.0""#, r#""1""#, "1.0", "null"] {
        let text = VERSION.replace(r#""1.0""#, version);
        assert_refused::<Request>(&text, InvalidMessage, Some("jsonrpc"));
        assert_refused::<Message>(&text, InvalidMessage, Some("jsonrpc"));
        let text = response.replace(r#""1.0""#, version);
        assert_refused::<Response>(&text, InvalidMessage, Some("jsonrpc"));
    }
    // This tells more than the fields that a message of 2.0 does not have.
    let text = r#"{"jsonrpc":"2.0","method":"a"}"#;
    assert_refused::<Message>(text, InvalidMessage, Some("jsonrpc"));
}

#[test]
fn a_repeated_field_and_other_json_are_refused() {
    for (text, field) in [
        (r#"{"id":1,"method":"a","params":[],"id":1}"#, "id"),
        (r#"{"id":1,"method":"a","params":[],"m\u0065thod":"a"}"#, "method"),
        (r#"{"id":1,"method":"a","params":[],"x":1,"x":1}"#, "x"),
        (r#"{"jsonrpc":"1.0","id":1,"method":"a","params":[],"jsonrpc":"1.0"}"#, "jsonrpc"),
    ] {
        assert_refused::<Request>(text, InvalidMessage, Some(field));
        assert_refused::<Message>(text, InvalidMessage, Some(field));
        assert_refused::<Strict<Request, Trace>>(text, InvalidMessage, Some(field));
    }
    for text in ["null", "1", r#""a""#, "[]", &format!("[{PLAIN}]")] {
        assert_refused::<Message>(text, InvalidMessage, None);
    }
    for text in ["", "{", r#"{"id":1,"id":1"#, &format!("{PLAIN} x")] {
        assert_refused::<Message>(text, Parse, None);
    }
}

#[test]
fn a_depth_holds_in_every_field_and_in_the_id() {
    // The message is one level around the others.
    fn nested(levels: usize) -> [String; 3] {
        let value = format!("{}{}", "[".repeat(levels), "]".repeat(levels));
        [
            format!(r#"{{"id":{value},"method":"a","params":[]}}"#),
            format!(r#"{{"id":1,"method":"a","params":{value}}}"#),
            format!(r#"{{"id":1,"method":"a","params":[],"trace":{value}}}"#),
        ]
    }
    for text in nested(125) {
        read::<Request>(&text).unwrap();
        read::<Strict<Message, Trace>>(&text).unwrap();
    }
    for text in nested(126).iter().chain(&nested(100_000)) {
        assert_refused::<Request>(text, LimitReached, None);
        assert_refused::<Strict<Message, Trace>>(text, LimitReached, None);
    }
    let limits = Limits::default().max_depth(4);
    for text in nested(3) {
        limits.from_str::<Request>(&text).unwrap();
        limits.from_str::<Strict<Message, Trace>>(&text).unwrap();
    }
    for text in nested(4) {
        let error = limits.from_str::<Request>(&text).unwrap_err();
        assert_eq!(error.kind(), LimitReached);
        let error = limits.from_str::<Strict<Message, Trace>>(&text).unwrap_err();
        assert_eq!(error.kind(), LimitReached);
    }
}

#[test]
fn params_are_always_an_array() {
    // As in 2.0, params that become null are none.
    for request in [Request::new(1, "a", ()), Request::new(1, "a", None::<[i32; 1]>)] {
        assert_eq!(request.to_json().unwrap(), PLAIN);
        request.params::<()>().unwrap();
        assert_eq!(request.params::<Vec<i32>>().unwrap(), [0; 0]);
        assert_eq!(request.params::<Option<(i32,)>>().unwrap(), None);
        let error = request.params::<(i32,)>().unwrap_err();
        assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("params")));
    }
    let request = Request::new(1, "a", ("b", 2));
    assert_eq!(request.params::<(&str, i32)>().unwrap(), ("b", 2));
    request.params::<()>().unwrap_err();
}

#[test]
fn a_wrong_value_is_remembered_and_names_the_field() {
    let unwritable = HashMap::from([((1, 2), 3)]);
    let messages: [(Message, &str); 9] = [
        (Request::new(Value::Null, "a", ()).into(), "id"),
        (Request::new(1, "a", 5).into(), "params"),
        (Request::new(1, "a", "b").into(), "params"),
        (Request::new(1, "a", json!({"b": 1})).into(), "params"),
        (Request::new(1, "a", &unwritable).into(), "params"),
        (Notification::new("a", false).into(), "params"),
        (Response::success(1, &unwritable).into(), "result"),
        (Response::failure(1, &unwritable).into(), "error"),
        (Response::failure(1, ()).into(), "error"),
    ];
    for (message, field) in messages {
        let error = message.to_json().unwrap_err();
        assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some(field)));
        let theirs = serde_json::to_string(&message).unwrap_err();
        assert_eq!(theirs.to_string(), error.to_string());
        let read = match &message {
            Message::Request(_) if field == "id" => continue,
            Message::Request(request) => request.params::<Value>().unwrap_err(),
            Message::Notification(notification) => notification.params::<Value>().unwrap_err(),
            Message::Response(response) => response.result::<Value>().unwrap_err(),
        };
        assert_eq!(read, error);
        if let (Message::Response(response), "error") = (&message, field) {
            assert_eq!(response.error::<Value>().unwrap_err(), error);
        }
    }
}

#[test]
fn an_error_is_any_value_except_null() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Failure {
        code: i64,
        message: String,
    }
    let error = ErrorObject::new(ErrorCode::METHOD_NOT_FOUND, "Method not found");
    let text = r#"{"result":null,"error":{"code":-32601,"message":"Method not found"},"id":1}"#;
    assert_same!(Response, Response::failure(1, error), text);

    let response = read::<Response>(text).unwrap();
    let failure = response.error::<Failure>().unwrap().unwrap();
    assert_eq!((failure.code, failure.message.as_str()), (-32601, "Method not found"));
    let error = response.error::<i32>().unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("error")));
    let error = response.result::<Option<i32>>().unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some("result")));
    assert!(error.to_string().contains("Method not found"), "{error}");

    for error in ["false", "0", r#""""#, "[]", "{}"] {
        let text = format!(r#"{{"result":null,"error":{error},"id":1}}"#);
        let response = read::<Response>(&text).unwrap();
        assert!(response.error::<Value>().unwrap().is_some());
        assert_eq!(response.to_json().unwrap(), text);
    }
}

#[test]
fn an_invalid_text_has_a_ready_answer() {
    for (text, answer) in [
        (
            "{",
            r#"{"result":null,"error":{"code":-32700,"message":"Parse error"},"id":null}"#,
        ),
        (
            r#"{"secret":1}"#,
            r#"{"result":null,"error":{"code":-32600,"message":"Invalid Request"},"id":null}"#,
        ),
    ] {
        let error = Message::from_str(text).unwrap_err();
        assert_same!(Response, Response::for_invalid(&error), answer);
    }
}

#[test]
fn extensions_work_as_in_2_0() {
    let request = Request::new(1, "a", ()).with_extension(Trace(1)).unwrap();
    assert_same!(Request, request.clone(), TRACE);
    assert_eq!(request.extension::<Trace>().unwrap(), Some(Trace(1)));
    assert_eq!(request.extension::<Auth>().unwrap(), None);
    request.deny_extensions_except::<Trace>().unwrap();
    assert_eq!(request.deny_extensions().unwrap_err().field(), Some("trace"));
    let error = request.with_extension(Trace(2)).unwrap_err();
    assert_eq!(error.field(), Some("trace"));

    let notification = Notification::new("a", ()).with_extension(Trace(1)).unwrap();
    let text = r#"{"id":null,"method":"a","params":[],"trace":1}"#;
    assert_same!(Notification, notification, text);
    let response = Response::success(1, 2).with_extension(Trace(1)).unwrap();
    let text = r#"{"result":2,"error":null,"id":1,"trace":1}"#;
    assert_same!(Response, response, text);
    let message = Message::from(Request::new(1, "a", ()));
    assert_eq!(message.with_extension(Trace(1)).unwrap().to_json().unwrap(), TRACE);
}

#[test]
fn a_message_is_passed_on_with_its_extra_fields() {
    let text = TRACE.replace('}', r#","unknown":{"a":[null]}}"#);
    let request = read::<Request>(&text).unwrap();
    let again = read::<Request>(&request.to_json().unwrap()).unwrap();
    assert_eq!(again, request);
    assert_eq!(again.extension::<Trace>().unwrap(), Some(Trace(1)));
    assert_eq!(again.to_json().unwrap(), text);
}

#[test]
fn strict_reading_works_as_in_2_0() {
    read::<Strict<Request>>(PLAIN).unwrap();
    assert_refused::<Strict<Request>>(TRACE, InvalidMessage, Some("trace"));
    read::<Strict<Request, Trace>>(PLAIN).unwrap();
    let request = read::<Strict<Request, Trace>>(TRACE).unwrap();
    assert_eq!(request.to_json().unwrap(), TRACE);
    assert_eq!(request.into_inner(), read::<Request>(TRACE).unwrap());
    assert_refused::<Strict<Request, Trace>>(BOTH, InvalidMessage, Some("auth"));
    read::<Strict<Message, (Trace, Auth)>>(BOTH).unwrap();

    let notification = r#"{"id":null,"method":"a","params":[],"trace":1}"#;
    assert_refused::<Strict<Notification>>(notification, InvalidMessage, Some("trace"));
    read::<Strict<Notification, Trace>>(notification).unwrap();
    let response = r#"{"result":1,"error":null,"id":1,"trace":1}"#;
    assert_refused::<Strict<Response>>(response, InvalidMessage, Some("trace"));
    read::<Strict<Response, Trace>>(response).unwrap();
}

#[cfg(feature = "arbitrary_precision")]
#[test]
fn numbers_with_many_digits_survive() {
    let number = "1234567890123456789012345678901234567890";
    for text in [
        format!(r#"{{"id":{number},"method":"a","params":[{number}],"trace":{number}}}"#),
        format!(r#"{{"result":{number},"error":null,"id":[{number}]}}"#),
        format!(r#"{{"result":null,"error":{number},"id":1}}"#),
    ] {
        assert_eq!(read::<Message>(&text).unwrap().to_json().unwrap(), text);
    }
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_values_can_be_params_and_results() {
    use serde_json::value::RawValue;

    let raw = RawValue::from_string("[1,2]".to_owned()).unwrap();
    let request = Request::new(1, "a", &raw);
    assert_eq!(request, Request::new(1, "a", [1, 2]));
    assert_eq!(Response::success(1, &raw), Response::success(1, [1, 2]));
}
