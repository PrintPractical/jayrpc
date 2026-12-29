//! Typed extensions in the root message.

use std::collections::HashMap;

use jayrpc::{Error, ErrorKind, ErrorObject, Extension, Message, Notification, Request, Response};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Trace {
    id: String,
    sampled: bool,
}

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Auth(String);

impl Extension for Auth {
    const NAME: &'static str = "auth";
}

fn trace() -> Trace {
    Trace {
        id: "a".to_owned(),
        sampled: true,
    }
}

fn auth() -> Auth {
    Auth("b".to_owned())
}

fn assert_error<T>(result: Result<T, Error>, kind: ErrorKind, field: &str) {
    let error = result.err().expect("it has to be an error");
    assert_eq!((error.kind(), error.field()), (kind, Some(field)), "{error}");
}

#[test]
fn an_extension_stands_next_to_the_fields_of_the_spec() {
    let request = Request::new(1, "add", (2, 3)).with_extension(trace()).unwrap();
    let text = request.to_json().unwrap();
    assert_eq!(
        text,
        r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,3],"trace":{"id":"a","sampled":true}}"#
    );
    assert_eq!(serde_json::to_string(&request).unwrap(), text);

    let read = Request::from_str(&text).unwrap();
    assert_eq!(read, request);
    assert_eq!(read.extension::<Trace>().unwrap(), Some(trace()));
    assert_eq!(read.extension::<Auth>().unwrap(), None);
}

#[test]
fn every_message_has_the_same_methods() {
    macro_rules! check {
        ($type:ident, $message:expr) => {{
            let message: $type = $message;
            message.deny_extensions().unwrap();
            assert_eq!(message.extension::<Trace>().unwrap(), None);

            let message = message.with_extension(trace()).unwrap();
            let message = $type::from_str(&message.to_json().unwrap()).unwrap();
            assert_eq!(message.extension::<Trace>().unwrap(), Some(trace()));
            assert_error(message.deny_extensions(), ErrorKind::InvalidMessage, "trace");
            message.deny_extensions_except::<Trace>().unwrap();
            assert_error(message.with_extension(trace()), ErrorKind::Value, "trace");
        }};
    }
    check!(Request, Request::new(1, "a", ()));
    check!(Notification, Notification::new("a", ()));
    check!(Response, Response::success(1, 2));
    check!(Response, Response::failure(1, ErrorObject::new(1, "a")));
    check!(Message, Request::new(1, "a", ()).into());
    check!(Message, Notification::new("a", ()).into());
    check!(Message, Response::success(1, 2).into());
}

#[test]
fn several_extensions_work_together() {
    let request = Request::new(1, "a", ())
        .with_extension(trace())
        .and_then(|request| request.with_extension(auth()))
        .unwrap();
    let request = Request::from_str(&request.to_json().unwrap()).unwrap();
    assert_eq!(request.extension::<Trace>().unwrap(), Some(trace()));
    assert_eq!(request.extension::<Auth>().unwrap(), Some(auth()));

    request.deny_extensions_except::<(Trace, Auth)>().unwrap();
    assert_error(request.deny_extensions_except::<Trace>(), ErrorKind::InvalidMessage, "auth");
    assert_error(request.deny_extensions_except::<Auth>(), ErrorKind::InvalidMessage, "trace");
    assert_error(request.deny_extensions_except::<(Auth,)>(), ErrorKind::InvalidMessage, "trace");
}

#[test]
fn a_name_that_is_already_there_is_a_clash() {
    let request = Request::new(1, "a", ()).with_extension(trace()).unwrap();
    assert_error(request.with_extension(trace()), ErrorKind::Value, "trace");

    // Also if the sender put it there, as something else.
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":null}"#;
    let request = Request::from_str(text).unwrap();
    assert_error(request.with_extension(trace()), ErrorKind::Value, "trace");
}

#[test]
fn the_names_of_the_spec_are_no_extensions() {
    macro_rules! check {
        ($($name:literal)*) => {$({
            #[derive(Debug, Serialize, Deserialize)]
            struct Claim;

            impl Extension for Claim {
                const NAME: &'static str = $name;
            }

            // Also where the message does not have that field.
            for message in [
                Message::from(Request::new(1, "a", ())),
                Notification::new("a", ()).into(),
                Response::success(1, 2).into(),
            ] {
                assert_error(message.extension::<Claim>(), ErrorKind::Value, $name);
                assert_error(message.with_extension(Claim), ErrorKind::Value, $name);
            }
        })*};
    }
    check!("jsonrpc" "id" "method" "params" "result" "error");
}

#[test]
fn a_wrong_type_is_an_error_only_when_asked_for() {
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":5}"#;
    let request = Request::from_str(text).unwrap();
    assert_error(request.extension::<Trace>(), ErrorKind::Value, "trace");
    assert_eq!(request.to_json().unwrap(), text);
}

#[test]
fn a_value_that_cannot_become_json_names_the_extension() {
    #[derive(Serialize, Deserialize)]
    struct Unwritable(HashMap<(i32, i32), i32>);

    impl Extension for Unwritable {
        const NAME: &'static str = "unwritable";
    }

    let extension = Unwritable(HashMap::from([((1, 2), 3)]));
    let result = Request::new(1, "a", ()).with_extension(extension);
    assert_error(result, ErrorKind::Value, "unwritable");
}

#[test]
fn a_message_that_is_passed_on_keeps_known_and_unknown_fields() {
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":{"id":"a","sampled":true},"zone":[1,{"b":null}]}"#;
    let request = Request::from_str(text).unwrap();
    let passed_on = request.with_extension(auth()).unwrap().to_json().unwrap();
    let read = Request::from_str(&passed_on).unwrap();
    assert_eq!(read.extension::<Trace>().unwrap(), Some(trace()));
    assert_eq!(read.extension::<Auth>().unwrap(), Some(auth()));
    assert!(passed_on.contains(r#""zone":[1,{"b":null}]"#), "{passed_on}");
    assert_error(
        read.deny_extensions_except::<(Trace, Auth)>(),
        ErrorKind::InvalidMessage,
        "zone",
    );
}

#[cfg(feature = "arbitrary_precision")]
#[test]
fn a_number_with_many_digits_survives() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Big {
        number: serde_json::Number,
    }

    impl Extension for Big {
        const NAME: &'static str = "big";
    }

    let digits = "1234567890123456789012345678901234567890";
    let text = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","big":{{"number":{digits}}}}}"#);
    let big = Request::from_str(&text).unwrap().extension::<Big>().unwrap().unwrap();
    assert_eq!(big.number.to_string(), digits);
    let request = Request::new(1, "a", ()).with_extension(big).unwrap();
    assert_eq!(request.to_json().unwrap(), text);
}

#[cfg(feature = "raw_value")]
#[test]
fn a_raw_value_works_in_an_extension() {
    #[derive(Debug, Serialize, Deserialize)]
    struct Raw(Box<serde_json::value::RawValue>);

    impl Extension for Raw {
        const NAME: &'static str = "raw";
    }

    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","raw":{"b":[1]}}"#;
    let raw = Request::from_str(text).unwrap().extension::<Raw>().unwrap().unwrap();
    assert_eq!(raw.0.get(), r#"{"b":[1]}"#);
    let request = Request::new(1, "a", ()).with_extension(raw).unwrap();
    assert_eq!(request.to_json().unwrap(), text);
}
