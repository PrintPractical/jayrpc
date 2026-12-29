//! Input that is made to crash the program or to get around a limit.

mod common;

use common::{Text, Trace, check};
use jayrpc::{ErrorKind, Incoming, Limits, Message, Request, Response, Strict, v1};
use serde_json::Value;

const NUMBER: &str = "$serde_json::private::Number";
const RAW_VALUE: &str = "$serde_json::private::RawValue";

/// Runs the check where a recursion that has no end, or a deep one, does not
/// fit. The program ends at once if the stack is too small.
fn with_a_small_stack(check: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(STACK);
    thread.spawn(check).unwrap().join().unwrap();
}

const STACK: usize = 1024 * 1024;

/// Messages in which `value` stands in every place that takes any JSON.
fn with_value(value: &str) -> Vec<String> {
    vec![
        // Params that are not an array or an object are refused, so this is
        // also one that is accepted.
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{value}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":[{value}]}}"#),
        format!(r#"{{"jsonrpc":"2.0","method":"a","params":{{"b":{value}}}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":{value},"method":"a"}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","trace":{value}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","zone":{value}}}"#),
        format!(r#"{{"jsonrpc":{value},"id":1,"method":{value}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":1,"result":{value}}}"#),
        format!(r#"{{"jsonrpc":"2.0","id":1,"error":{value}}}"#),
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"error":{{"code":1,"message":"a","data":{value}}}}}"#
        ),
        format!(r#"{{"id":{value},"method":"a","params":[]}}"#),
        format!(r#"{{"id":1,"method":"a","params":[{value}],"trace":{value}}}"#),
        format!(r#"{{"result":{value},"error":null,"id":{value}}}"#),
        format!(r#"{{"result":null,"error":{value},"id":1}}"#),
    ]
}

/// The same messages, the value alone, and all of them in batches.
fn everywhere(value: &str) -> Vec<String> {
    let mut texts = with_value(value);
    texts.push(value.to_owned());
    let batches: Vec<_> = texts.iter().map(|text| format!("[1,{text}]")).collect();
    texts.extend(batches);
    texts
}

fn arrays(levels: usize) -> String {
    "[".repeat(levels) + &"]".repeat(levels)
}

fn objects(levels: usize) -> String {
    r#"{"a":"#.repeat(levels) + "1" + &"}".repeat(levels)
}

#[test]
fn a_hundred_thousand_levels() {
    with_a_small_stack(|| {
        for value in [arrays(100_000), objects(100_000), "[".repeat(100_000)] {
            for text in everywhere(&value) {
                check(&text, Text::OverLimit);
            }
        }
    });
}

#[test]
fn as_many_levels_as_there_may_be() {
    with_a_small_stack(|| {
        for value in [arrays(123), objects(123)] {
            for text in everywhere(&value) {
                check(&text, Text::Json);
            }
        }
        // Without an end, it is the JSON that is broken.
        for text in everywhere(&"[".repeat(123)) {
            check(&text, Text::NotJson);
        }
    });
}

#[test]
fn private_names_of_serde_json_are_never_a_crash() {
    let deep = arrays(200);
    let contents = [
        r#""1""#,
        r#""1.50""#,
        r#""1e999""#,
        r#"" 1 ""#,
        r#""""#,
        r#""abc""#,
        r#""1 2""#,
        r#""[[1]]""#,
        r#""{\"$serde_json::private::RawValue\":\"[\"}""#,
        r#""\u0000""#,
        "1",
        "null",
        "[]",
        r#"{"b":"1"}"#,
        r#"{"$serde_json::private::Number":"1"}"#,
        &format!(r#""{deep}""#),
    ];
    with_a_small_stack({
        let contents = contents.map(str::to_owned);
        move || {
            for name in [NUMBER, RAW_VALUE] {
                for content in &contents {
                    for value in [
                        format!(r#"{{"{name}":{content}}}"#),
                        format!(r#"{{"{name}":{content},"b":2}}"#),
                        format!(r#"{{"b":2,"{name}":{content}}}"#),
                        format!(r#"{{"{name}":{content},"{name}":"2"}}"#),
                    ] {
                        for text in everywhere(&value) {
                            check(&text, Text::Json);
                        }
                    }
                }
                // As names of root fields.
                for content in ["1", r#""1""#, r#""[""#, "[]"] {
                    let fields = r#""jsonrpc":"2.0","id":1,"method":"a""#;
                    for text in [
                        format!(r#"{{"{name}":{content},{fields}}}"#),
                        format!(r#"{{{fields},"{name}":{content}}}"#),
                    ] {
                        // As a message or a request, also where a batch could be.
                        assert_eq!(check(&text, Text::Json).len(), 4, "{text}");
                    }
                }
            }
        }
    });
}

#[test]
fn private_names_of_serde_json_hide_no_levels() {
    fn assert_too_deep(limits: &Limits, text: &str) {
        macro_rules! check {
            ($($type:ty)*) => {$(
                let error = limits.from_str::<$type>(text).unwrap_err();
                assert_eq!(error.kind(), ErrorKind::LimitReached, "{text}");
            )*};
        }
        check!(Message Strict<Request> v1::Message Strict<v1::Request> Incoming);
    }
    for name in [NUMBER, RAW_VALUE] {
        for content in [arrays(3), objects(3)] {
            let value = format!(r#"{{"{name}":{content}}}"#);
            for text in with_value(&value) {
                assert_too_deep(&Limits::default().max_depth(4), &text);
            }
        }
        let value = format!(r#"{{"{name}":{}}}"#, arrays(100_000));
        for text in everywhere(&value) {
            check(&text, Text::OverLimit);
        }
        // The name again on every level.
        let start = format!(r#"{{"{name}":"#);
        let value = format!("{}1{}", start.repeat(10_000), "}".repeat(10_000));
        for text in everywhere(&value) {
            check(&text, Text::OverLimit);
        }
    }
}

fn depth(value: &Value) -> usize {
    match value {
        Value::Array(values) => 1 + values.iter().map(depth).max().unwrap_or(0),
        Value::Object(fields) => 1 + fields.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

/// With raw_value, serde_json reads the text in such an object as JSON, and
/// counts its levels from the beginning. The getters must not give that out.
#[test]
fn getters_do_not_read_text_from_the_sender_as_json() {
    fn assert_fine(value: Result<Value, jayrpc::Error>, field: &str) {
        match value {
            Ok(value) => assert!(depth(&value) <= 126, "{field}"),
            Err(error) => {
                assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some(field)));
            }
        }
    }

    fn check(value: &str) {
        let text = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{value},"trace":{value}}}"#
        );
        let request = Request::from_str(&text).unwrap();
        assert_fine(request.params(), "params");
        let trace = request.extension::<Trace>().map(|trace| trace.unwrap().0);
        assert_fine(trace, "trace");
        // It can still be passed on.
        assert_eq!(Request::from_str(&request.to_json().unwrap()).unwrap(), request);

        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"result":{value}}}"#);
        assert_fine(Response::from_str(&text).unwrap().result(), "result");
        let text = format!(
            r#"{{"jsonrpc":"2.0","id":1,"error":{{"code":1,"message":"a","data":{value}}}}}"#
        );
        let response = Response::from_str(&text).unwrap();
        assert_fine(response.error().unwrap().data(), "data");

        let text = format!(r#"{{"id":1,"method":"a","params":{value}}}"#);
        assert_fine(v1::Request::from_str(&text).unwrap().params(), "params");
        let text = format!(r#"{{"result":null,"error":{value},"id":1}}"#);
        let error = v1::Response::from_str(&text).unwrap().error();
        assert_fine(error.map(Option::unwrap), "error");
    }

    with_a_small_stack(|| {
        let mut value = arrays(100);
        for _ in 0..60 {
            // One more text around it. These escapes keep it short.
            let text = value.replace('\\', r"\u005c").replace('"', r"\u0022");
            value = format!(
                r#"{}{{"{RAW_VALUE}":"{text}"}}{}"#,
                "[".repeat(100),
                "]".repeat(100)
            );
            check(&value);
        }
    });
}
