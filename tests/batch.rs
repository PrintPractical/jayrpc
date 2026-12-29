//! Batches, and texts that hold one message or a batch.

use std::fmt::Debug;
use std::str::FromStr;

use jayrpc::{
    Batch, Error, ErrorCode, ErrorKind, ErrorObject, Extension, Incoming, Message, Notification,
    Request, Response, Strict,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use ErrorKind::{InvalidMessage, Parse};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Trace(i32);

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

const INVALID: &str =
    r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid Request"}}"#;

/// Reads in both ways, and checks that they agree.
fn read<T>(text: &str) -> Result<T, Error>
where
    T: FromStr<Err = Error> + DeserializeOwned + PartialEq + Debug,
{
    let ours = text.parse::<T>();
    let theirs = serde_json::from_str::<T>(text);
    match (&ours, theirs) {
        (Ok(ours), Ok(theirs)) => assert_eq!(ours, &theirs, "{text}"),
        (Err(ours), Err(theirs)) if ours.kind() != Parse => {
            assert!(theirs.to_string().starts_with(&ours.to_string()), "{text}: {theirs}");
        }
        (Err(_), Err(_)) => {}
        (ours, theirs) => panic!("{text}: {ours:?}, but serde_json {theirs:?}"),
    }
    ours
}

#[track_caller]
fn assert_refused<T>(text: &str, kind: ErrorKind)
where
    T: FromStr<Err = Error> + DeserializeOwned + PartialEq + Debug,
{
    let error = read::<T>(text).unwrap_err();
    assert_eq!(error.kind(), kind, "{text}: {error}");
}

/// A server that knows the methods of the examples in the specification.
fn answer(text: &str) -> Option<String> {
    fn one(entry: Result<Message, Error>) -> Option<Response> {
        let request = match entry {
            Ok(Message::Request(request)) => request,
            Ok(_) => return None,
            Err(error) => return Some(Response::for_invalid(&error)),
        };
        let id = request.id().clone();
        Some(match request.method() {
            "sum" => Response::success(id, request.params::<Vec<i32>>().unwrap().iter().sum::<i32>()),
            "subtract" => {
                let (a, b): (i32, i32) = request.params().unwrap();
                Response::success(id, a - b)
            }
            "get_data" => Response::success(id, ("hello", 5)),
            _ => {
                let error = ErrorObject::new(ErrorCode::METHOD_NOT_FOUND, "Method not found");
                Response::failure(id, error)
            }
        })
    }
    match read::<Incoming>(text) {
        Ok(Incoming::Single(message)) => one(Ok(message)).map(|answer| answer.to_json().unwrap()),
        Ok(Incoming::Batch(batch)) => {
            let answers: Batch<Response> = batch.into_iter().filter_map(one).collect();
            answers.to_json().unwrap()
        }
        Err(error) => Some(Response::for_invalid(&error).to_json().unwrap()),
    }
}

#[test]
fn the_examples_of_the_specification() {
    let text = r#"[
        {"jsonrpc": "2.0", "method": "sum", "params": [1,2,4], "id": "1"},
        {"jsonrpc": "2.0", "method": "notify_hello", "params": [7]},
        {"jsonrpc": "2.0", "method": "subtract", "params": [42,23], "id": "2"},
        {"foo": "boo"},
        {"jsonrpc": "2.0", "method": "foo.get", "params": {"name": "myself"}, "id": "5"},
        {"jsonrpc": "2.0", "method": "get_data", "id": "9"}
    ]"#;
    let expected = [
        r#"{"jsonrpc":"2.0","id":"1","result":7}"#,
        r#"{"jsonrpc":"2.0","id":"2","result":19}"#,
        INVALID,
        r#"{"jsonrpc":"2.0","id":"5","error":{"code":-32601,"message":"Method not found"}}"#,
        r#"{"jsonrpc":"2.0","id":"9","result":["hello",5]}"#,
    ];
    assert_eq!(answer(text).unwrap(), format!("[{}]", expected.join(",")));

    let broken = r#"[
        {"jsonrpc": "2.0", "method": "sum", "params": [1,2,4], "id": "1"},
        {"jsonrpc": "2.0", "method"
    ]"#;
    let parse_error =
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#;
    assert_eq!(answer(broken).unwrap(), parse_error);

    // One object, and not an array.
    assert_eq!(answer("[]").unwrap(), INVALID);
    assert_eq!(answer("[1]").unwrap(), format!("[{INVALID}]"));
    assert_eq!(answer("[1,2,3]").unwrap(), format!("[{INVALID},{INVALID},{INVALID}]"));

    let notifications = r#"[
        {"jsonrpc": "2.0", "method": "notify_sum", "params": [1,2,4]},
        {"jsonrpc": "2.0", "method": "notify_hello", "params": [7]}
    ]"#;
    assert_eq!(answer(notifications), None);
}

#[test]
fn a_broken_entry_stays_alone_and_in_its_place() {
    let text = r#"[
        {"jsonrpc":"2.0","id":1,"method":"a","trace":7},
        {"jsonrpc":"2.0","id":2,"id":2,"method":"b"},
        {"jsonrpc":"2.0","method":"c","trace":8,"zone":[1]},
        [{"jsonrpc":"2.0","method":"d"}],
        {"jsonrpc":"2.0","id":3,"result":null}
    ]"#;
    let batch = read::<Batch>(text).unwrap();
    assert_eq!(batch.len(), 5);
    let entries: Vec<_> = batch.into_iter().collect();

    let first = entries[0].as_ref().unwrap();
    assert!(matches!(first, Message::Request(_)));
    assert_eq!(first.extension::<Trace>().unwrap(), Some(Trace(7)));

    let repeated = entries[1].as_ref().unwrap_err();
    assert_eq!((repeated.kind(), repeated.field()), (InvalidMessage, Some("id")));

    let third = entries[2].as_ref().unwrap();
    assert_eq!(third.extension::<Trace>().unwrap(), Some(Trace(8)));
    assert_eq!(
        third.to_json().unwrap(),
        r#"{"jsonrpc":"2.0","method":"c","trace":8,"zone":[1]}"#
    );

    assert_eq!(entries[3].as_ref().unwrap_err().kind(), InvalidMessage);
    let last = entries[4].as_ref().unwrap();
    assert!(matches!(last, Message::Response(_)));
    assert_eq!(last.extension::<Trace>().unwrap(), None);
}

#[test]
fn every_kind_of_json_can_be_a_broken_entry() {
    let text = r#"[null,true,-1,1.5,"a",[],{},[[1]],18446744073709551616,1e30,{"a":1}]"#;
    let batch = read::<Batch>(text).unwrap();
    assert_eq!(batch.len(), 11);
    // Also when it was read as a general value before.
    let value: Value = serde_json::from_str(text).unwrap();
    for batch in [batch, serde_json::from_value(value).unwrap()] {
        for entry in &batch {
            assert_eq!(entry.as_ref().unwrap_err().kind(), InvalidMessage);
        }
    }
    for text in ["18446744073709551616", "-9223372036854775809"] {
        let value: Value = serde_json::from_str(text).unwrap();
        let error = serde_json::from_value::<Incoming>(value).unwrap_err();
        assert!(error.to_string().starts_with("invalid message: "), "{error}");
    }
}

#[test]
fn a_batch_can_hold_one_kind_of_message() {
    let text = r#"[{"jsonrpc":"2.0","id":1,"method":"a"},{"jsonrpc":"2.0","method":"a"},{"jsonrpc":"2.0","id":1,"result":1}]"#;
    fn valid<M>(batch: Batch<M>) -> Vec<bool> {
        batch.iter().map(Result::is_ok).collect()
    }
    assert_eq!(valid(read::<Batch<Request>>(text).unwrap()), [true, false, false]);
    assert_eq!(valid(read::<Batch<Notification>>(text).unwrap()), [false, true, false]);
    assert_eq!(valid(read::<Batch<Response>>(text).unwrap()), [false, false, true]);
}

#[test]
fn a_strict_batch_refuses_only_the_entry_with_a_forbidden_field() {
    let text = r#"[{"jsonrpc":"2.0","id":1,"method":"a","trace":1},{"jsonrpc":"2.0","id":2,"method":"a","auth":1},{"jsonrpc":"2.0","id":3,"method":"a"}]"#;
    let entries: Vec<_> = read::<Batch<Strict<Request, Trace>>>(text).unwrap().into_iter().collect();
    assert_eq!(entries[0].as_ref().unwrap().extension::<Trace>().unwrap(), Some(Trace(1)));
    assert_eq!(entries[1].as_ref().unwrap_err().field(), Some("auth"));
    assert_eq!(entries[2].as_ref().unwrap().method(), "a");

    let valid: Batch<Strict<Request, Trace>> =
        entries.into_iter().filter(Result::is_ok).collect();
    assert_eq!(
        valid.to_json().unwrap().unwrap(),
        r#"[{"jsonrpc":"2.0","id":1,"method":"a","trace":1},{"jsonrpc":"2.0","id":3,"method":"a"}]"#
    );

    let Incoming::Batch(batch) = read::<Incoming<Strict<Message>>>(text).unwrap() else {
        panic!("it is a batch");
    };
    assert_eq!(batch.iter().filter(|entry| entry.is_err()).count(), 2);
}

#[test]
fn broken_json_anywhere_refuses_the_whole_text() {
    for text in [
        "",
        "[",
        "[1",
        "[1,",
        "[1,]",
        "[1 2]",
        "[] x",
        "[1] x",
        "{",
        r#"[1,{"jsonrpc":"2.0","id":1,"method":"a"]"#,
        r#"[{"jsonrpc":"2.0","id":1,"method":"a"},nul]"#,
    ] {
        assert_refused::<Batch>(text, Parse);
        assert_refused::<Batch<Strict<Request, Trace>>>(text, Parse);
        assert_refused::<Incoming>(text, Parse);
    }
}

#[test]
fn only_an_array_with_entries_is_a_batch() {
    let message = r#"{"jsonrpc":"2.0","id":1,"method":"a"}"#;
    for text in ["[]", " [ ] ", "null", "true", "1", "1.5", r#""a""#, "{}", message] {
        assert_refused::<Batch>(text, InvalidMessage);
        assert_refused::<Batch<Strict<Request>>>(text, InvalidMessage);
    }
}

#[test]
fn a_text_can_hold_one_message_or_a_batch() {
    let message = Message::from(Request::new(1, "a", [1]));
    let text = message.to_json().unwrap();
    assert_eq!(read::<Incoming>(&text).unwrap(), Incoming::Single(message.clone()));
    assert_eq!(
        read::<Incoming>(&format!("[{text}]")).unwrap(),
        Incoming::Batch(Batch::from_iter([message]))
    );

    // One invalid message is an error for the whole text.
    for text in ["null", "true", "1", "1.5", r#""a""#, "{}", "[]"] {
        assert_refused::<Incoming>(text, InvalidMessage);
    }
    let repeated = r#"{"jsonrpc":"2.0","id":1,"id":1,"method":"a"}"#;
    assert_eq!(read::<Incoming>(repeated).unwrap_err().field(), Some("id"));
    let trace = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":1}"#;
    read::<Incoming<Strict<Request, Trace>>>(trace).unwrap();
    let error = read::<Incoming<Strict<Request>>>(trace).unwrap_err();
    assert_eq!(error.field(), Some("trace"));
}

#[test]
fn a_batch_behaves_like_a_collection() {
    let mut batch = Batch::new();
    assert!(batch.is_empty());
    batch.push(Request::new(1, "a", ()));
    batch.extend([Request::new(2, "a", ()), Request::new(3, "a", ())]);
    assert_eq!(batch.len(), 3);

    let mut ids = Vec::new();
    for entry in &batch {
        ids.push(entry.as_ref().unwrap().id().as_i64().unwrap());
    }
    assert_eq!(ids, [1, 2, 3]);
    assert_eq!(batch.iter().count(), 3);

    let error = Request::from_str("{}").unwrap_err();
    batch.extend([Err(error)]);
    let copy: Batch<Request> = batch.clone().into_iter().collect();
    assert_eq!(copy, batch);

    let mut requests = Vec::new();
    for entry in batch {
        requests.extend(entry);
    }
    let batch: Batch<Request> = requests.into_iter().collect();
    assert_eq!(batch.len(), 3);
    assert_eq!(read::<Batch<Request>>(&batch.to_json().unwrap().unwrap()).unwrap(), batch);
}

#[test]
fn both_ways_of_writing_give_the_same_text() {
    let batch: Batch = [
        Message::from(Request::new(1, "a", [1]).with_extension(Trace(1)).unwrap()),
        Notification::new("b", ()).into(),
        Response::success(2, "c").into(),
    ]
    .into_iter()
    .collect();
    let text = r#"[{"jsonrpc":"2.0","id":1,"method":"a","params":[1],"trace":1},{"jsonrpc":"2.0","method":"b"},{"jsonrpc":"2.0","id":2,"result":"c"}]"#;
    assert_eq!(batch.to_json().unwrap().unwrap(), text);
    assert_eq!(serde_json::to_string(&batch).unwrap(), text);
}

#[test]
fn an_empty_batch_is_nothing_to_send() {
    let batch = Batch::<Response>::default();
    assert_eq!(batch.to_json().unwrap(), None);
    let error = serde_json::to_string(&batch).unwrap_err().to_string();
    assert!(error.contains("empty batch"), "{error}");
}

#[test]
fn what_cannot_be_written_is_named() {
    let batch = read::<Batch>(r#"[{"jsonrpc":"2.0","method":"a"},{"jsonrpc":"2.0"}]"#).unwrap();
    let error = batch.to_json().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Value);
    assert_eq!(
        error.to_string(),
        r#"wrong value: entry 2 of 2 is broken: invalid message: "method" is missing, and so are "result" and "error""#
    );
    assert_eq!(serde_json::to_string(&batch).unwrap_err().to_string(), error.to_string());

    // A valid message with params that cannot be sent.
    let batch = Batch::from_iter([Request::new(1, "a", 5)]);
    let error = batch.to_json().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Value);
    assert_eq!(
        error.to_string(),
        r#"wrong value: entry 1 of 1 cannot be written: wrong value: "params" must be an array or an object, but is a number"#
    );
    assert!(serde_json::to_string(&batch).is_err());
}

#[cfg(feature = "arbitrary_precision")]
#[test]
fn numbers_with_many_digits_survive() {
    let number = "1234567890123456789012345678901234567890";
    let text = format!(
        r#"[{{"jsonrpc":"2.0","id":{number},"method":"a","params":[{number}],"trace":{number}}}]"#
    );
    assert_eq!(read::<Batch>(&text).unwrap().to_json().unwrap().unwrap(), text);
}
