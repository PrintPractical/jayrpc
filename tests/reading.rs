//! Which texts are read, and that all ways of reading agree about it.

use std::fmt::Debug;
use std::str::FromStr;

use jayrpc::{Error, ErrorKind, Limits, Message, Notification, Request, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use ErrorKind::{InvalidMessage, LimitReached, Parse};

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

/// The text of a message that is as deep as `depth`.
fn nested(depth: usize) -> String {
    let inner = depth - 1;
    format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{}{}}}"#,
        "[".repeat(inner),
        "]".repeat(inner)
    )
}

#[test]
fn the_version_is_exactly_2_0() {
    for version in [r#""1.0""#, r#""2""#, r#"" 2.0""#, "2.0", "2", "null", "[]"] {
        let text = format!(r#"{{"jsonrpc":{version},"id":1,"method":"a"}}"#);
        assert_refused::<Request>(&text, InvalidMessage, Some("jsonrpc"));
        assert_refused::<Message>(&text, InvalidMessage, Some("jsonrpc"));
    }
    assert_refused::<Request>(r#"{"id":1,"method":"a"}"#, InvalidMessage, Some("jsonrpc"));
    assert_refused::<Response>(r#"{"id":1,"result":1}"#, InvalidMessage, Some("jsonrpc"));
}

#[test]
fn the_id_tells_requests_and_notifications_apart() {
    let request = r#"{"jsonrpc":"2.0","id":null,"method":"a"}"#;
    assert!(read::<Request>(request).unwrap().id().is_null());
    assert!(matches!(read(request).unwrap(), Message::Request(_)));
    assert_refused::<Notification>(request, InvalidMessage, Some("id"));

    let notification = r#"{"jsonrpc":"2.0","method":"a"}"#;
    assert_eq!(read::<Notification>(notification).unwrap().method(), "a");
    assert!(matches!(read(notification).unwrap(), Message::Notification(_)));
    assert_refused::<Request>(notification, InvalidMessage, Some("id"));
}

#[test]
fn fields_have_the_right_types() {
    for id in ["true", "[1]", "{}"] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"a"}}"#);
        assert_refused::<Request>(&text, InvalidMessage, Some("id"));
        let text = format!(r#"{{"jsonrpc":"2.0","id":{id},"result":1}}"#);
        assert_refused::<Response>(&text, InvalidMessage, Some("id"));
    }
    for method in ["null", "1", "[]", "{}"] {
        let text = format!(r#"{{"jsonrpc":"2.0","method":{method}}}"#);
        assert_refused::<Notification>(&text, InvalidMessage, Some("method"));
    }
    for params in ["null", "1", "true", r#""b""#] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{params}}}"#);
        assert_refused::<Request>(&text, InvalidMessage, Some("params"));
        let text = format!(r#"{{"jsonrpc":"2.0","method":"a","params":{params}}}"#);
        assert_refused::<Notification>(&text, InvalidMessage, Some("params"));
    }
}

#[test]
fn a_response_has_an_id_and_one_outcome() {
    let error = r#"{"code":1,"message":"a"}"#;
    assert_refused::<Response>(r#"{"jsonrpc":"2.0","result":1}"#, InvalidMessage, Some("id"));
    assert_refused::<Response>(r#"{"jsonrpc":"2.0","id":1}"#, InvalidMessage, Some("result"));
    let both = format!(r#"{{"jsonrpc":"2.0","id":1,"result":null,"error":{error}}}"#);
    assert_refused::<Response>(&both, InvalidMessage, Some("error"));
    assert_refused::<Message>(&both, InvalidMessage, Some("error"));

    let failure = format!(r#"{{"jsonrpc":"2.0","id":null,"error":{error}}}"#);
    assert!(read::<Response>(&failure).unwrap().id().is_null());
}

#[test]
fn an_error_has_a_code_and_a_message() {
    for error in [
        "null",
        "1",
        "[]",
        "{}",
        r#"{"code":1}"#,
        r#"{"message":"a"}"#,
        r#"{"code":"1","message":"a"}"#,
        r#"{"code":1.5,"message":"a"}"#,
        r#"{"code":1,"message":null}"#,
    ] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"error":{error}}}"#);
        assert_refused::<Response>(&text, InvalidMessage, Some("error"));
    }

    let text = r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"more":[],"message":"a"}}"#;
    assert_eq!(
        read::<Response>(text).unwrap().to_json().unwrap(),
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":1,"message":"a"}}"#
    );
}

#[test]
fn fields_of_different_messages_do_not_mix() {
    let result = r#"{"jsonrpc":"2.0","id":1,"method":"a","result":1}"#;
    assert_refused::<Message>(result, InvalidMessage, Some("result"));
    assert_refused::<Request>(result, InvalidMessage, Some("result"));
    assert_refused::<Response>(result, InvalidMessage, Some("method"));
    let error = r#"{"jsonrpc":"2.0","method":"a","error":{"code":1,"message":"a"}}"#;
    assert_refused::<Message>(error, InvalidMessage, Some("error"));
    assert_refused::<Notification>(error, InvalidMessage, Some("error"));
    let params = r#"{"jsonrpc":"2.0","id":1,"result":1,"params":[]}"#;
    assert_refused::<Message>(params, InvalidMessage, Some("params"));

    assert_refused::<Message>(r#"{"jsonrpc":"2.0","id":1}"#, InvalidMessage, Some("method"));
}

#[test]
fn a_root_field_appears_only_once() {
    for (fields, name) in [
        (r#""jsonrpc":"2.0""#, "jsonrpc"),
        (r#""id":1"#, "id"),
        (r#""\u0069d":2"#, "id"),
        (r#""method":null"#, "method"),
        (r#""trace":1,"trace":1"#, "trace"),
        (r#""trace":1,"tr\u0061ce":2"#, "trace"),
    ] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a",{fields}}}"#);
        assert_refused::<Message>(&text, InvalidMessage, Some(name));
        assert_refused::<Request>(&text, InvalidMessage, Some(name));
    }
}

#[test]
fn unknown_root_fields_are_kept() {
    let texts = [
        r#"{"jsonrpc":"2.0","id":1,"method":"a","params":[],"auth":null,"trace":{"b":[1]}}"#,
        r#"{"jsonrpc":"2.0","method":"a","auth":null,"trace":{"b":[1]}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":1,"auth":null,"trace":{"b":[1]}}"#,
    ];
    for text in texts {
        assert_eq!(read::<Message>(text).unwrap().to_json().unwrap(), text);
    }
    // They come last, wherever they were.
    let request = read::<Request>(r#"{"trace":1,"method":"a","id":1,"jsonrpc":"2.0"}"#).unwrap();
    let written = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":1}"#;
    assert_eq!(request.to_json().unwrap(), written);
    assert_eq!(serde_json::to_string(&request).unwrap(), written);
    assert_ne!(request, Request::new(1, "a", ()));
}

#[test]
fn only_an_object_is_a_message() {
    for text in ["null", "true", "1", "-1", "1.5", r#""a""#, "[]", "[1,[2]]"] {
        // Which field it names is left open: with arbitrary_precision,
        // serde_json hands over some numbers as if they were an object.
        let error = read::<Message>(text).unwrap_err();
        assert_eq!(error.kind(), InvalidMessage, "{text}: {error}");
    }
}

#[test]
fn broken_json_is_always_a_parse_error() {
    for text in [
        "",
        " ",
        "{",
        "nul",
        "[1,2",
        r#"{"jsonrpc":"2.0","id":1,"method":"a""#,
        r#"{"jsonrpc":"2.0","id":1,"method":"a",}"#,
        // Something behind the message.
        r#"{"jsonrpc":"2.0","id":1,"method":"a"} {}"#,
        // Not valid either way, but it is the JSON that counts.
        r#"{"jsonrpc":1,"id":[],"method":"a""#,
        r#"{"id":1,"id":1"#,
        r#"{"id":1,"id":1} x"#,
        "1 x",
        "[] x",
    ] {
        assert_refused::<Message>(text, Parse, None);
        assert_refused::<Request>(text, Parse, None);
    }
}

#[test]
fn the_default_depth_is_the_highest_where_our_error_comes_first() {
    read::<Request>(&nested(126)).unwrap();
    assert_refused::<Request>(&nested(127), LimitReached, None);
    assert_refused::<Request>(&nested(100_000), LimitReached, None);
    // The next one would be too deep for serde_json as well, so with a limit of
    // 127 its error would come instead of ours.
    let value = |depth| serde_json::from_str::<Value>(&nested(depth));
    assert!(value(127).is_ok());
    assert!(value(128).is_err());

    for levels in [126, 127, 128, usize::MAX] {
        let limits = Limits::default().max_depth(levels);
        limits.from_str::<Request>(&nested(126)).unwrap();
        let error = limits.from_str::<Request>(&nested(127)).unwrap_err();
        assert_eq!(error.kind(), LimitReached, "{levels}");
    }
}

#[test]
fn an_own_depth_holds_for_every_message_and_field() {
    fn check<T>(fits: &str, too_deep: &str)
    where
        T: FromStr<Err = Error> + DeserializeOwned + Serialize + PartialEq + Debug,
    {
        read::<T>(fits).unwrap();
        read::<T>(too_deep).unwrap();
    }
    let limits = Limits::default().max_depth(3);
    macro_rules! check {
        ($type:ty, $fits:expr, $too_deep:expr) => {
            check::<$type>($fits, $too_deep);
            limits.from_str::<$type>($fits).unwrap();
            let error = limits.from_str::<$type>($too_deep).unwrap_err();
            assert_eq!((error.kind(), error.field()), (LimitReached, None));
        };
    }
    check!(Request, &nested(3), &nested(4));
    check!(Message, &nested(3), &nested(4));
    check!(
        Notification,
        r#"{"jsonrpc":"2.0","method":"a","params":{"b":{"c":1}}}"#,
        r#"{"jsonrpc":"2.0","method":"a","params":{"b":{"c":{}}}}"#
    );
    check!(
        Response,
        r#"{"jsonrpc":"2.0","id":1,"result":[{"c":1}]}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":[{"c":[]}]}"#
    );
    check!(
        Response,
        r#"{"jsonrpc":"2.0","id":1,"result":1,"trace":[[]]}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":1,"trace":[[[]]]}"#
    );

    // Numbers are no level, however serde_json hands them over.
    for number in ["1", "1.5", "12345678901234567890123"] {
        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"result":[[{number}]]}}"#);
        limits.from_str::<Response>(&text).unwrap();
    }
}

#[test]
fn a_limit_stops_the_reading_at_once() {
    // Broken behind the place where it gets too deep.
    let text = r#"{"jsonrpc":"2.0","id":1,"id":1,"params":[[["#;
    let error = Limits::default().max_depth(3).from_str::<Request>(text).unwrap_err();
    assert_eq!(error.kind(), LimitReached);
    assert_eq!(
        Response::for_invalid(&error).to_json().unwrap(),
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid Request"}}"#
    );
    // A limit of 0 leaves room for the message itself.
    let limits = Limits::default().max_depth(0);
    let plain = r#"{"jsonrpc":"2.0","id":1,"method":"a"}"#;
    limits.from_str::<Request>(plain).unwrap();
    assert!(limits.from_str::<Request>(&nested(2)).is_err());
}

#[test]
fn the_private_names_of_serde_json_hide_no_depth() {
    for name in ["Number", "RawValue"] {
        let name = format!("$serde_json::private::{name}");
        let limits = Limits::default().max_depth(3);
        let text = |inner: &str| {
            format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":[{{"{name}":{inner}}}]}}"#)
        };
        for inner in ["[]", "{}", "[[[]]]"] {
            let error = limits.from_str::<Request>(&text(inner)).unwrap_err();
            assert_eq!(error.kind(), LimitReached, "{name}: {inner}");
        }
        // Without a limit of its own, it is a field like any other.
        for inner in ["[1]", r#"{"b":1}"#, r#""[[[1]]]""#, r#""1","b":2"#, "null"] {
            let text = text(inner);
            let request = Request::from_str(&text).unwrap();
            assert_eq!(request.to_json().unwrap(), text);
        }

        // Also where nothing but a number still fits.
        let limits = Limits::default().max_depth(2);
        for inner in ["[]", r#""a""#, r#""1","b":2"#] {
            let error = limits.from_str::<Request>(&text(inner)).unwrap_err();
            assert_eq!(error.kind(), LimitReached, "{name}: {inner}");
        }

        // And below the depth that serde_json itself allows.
        let levels = 125;
        let deep = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{}{{"{name}":[[[]]]}}{}}}"#,
            "[".repeat(levels),
            "]".repeat(levels)
        );
        assert_refused::<Request>(&deep, LimitReached, None);
    }
}

#[test]
fn private_names_are_fine_as_root_fields() {
    for name in ["Number", "RawValue"] {
        let text = format!(
            r#"{{"$serde_json::private::{name}":"1","jsonrpc":"2.0","id":1,"method":"a"}}"#
        );
        let request = Request::from_str(&text).unwrap();
        let written = request.to_json().unwrap();
        assert_eq!(Request::from_str(&written).unwrap(), request);
        assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), request);
    }
}

#[cfg(feature = "arbitrary_precision")]
#[test]
fn numbers_with_many_digits_survive_everywhere() {
    for number in [
        "1234567890123456789012345678901234567890",
        "-12345678901234567890123",
        "0.1234567890123456789012345678901234567890",
        "1e400",
        "1.10",
    ] {
        for text in [
            format!(
                r#"{{"jsonrpc":"2.0","id":{number},"method":"a","params":[{number}],"b":{number}}}"#
            ),
            format!(r#"{{"jsonrpc":"2.0","id":{number},"result":{number}}}"#),
            format!(
                r#"{{"jsonrpc":"2.0","id":1,"error":{{"code":1,"message":"a","data":{number}}}}}"#
            ),
        ] {
            let message = Message::from_str(&text).unwrap();
            let written = message.to_json().unwrap().replace("e+", "e");
            assert_eq!(written, text);
            let value = serde_json::to_value(&message).unwrap();
            assert_eq!(serde_json::from_value::<Message>(value).unwrap(), message);
        }

        let text = format!(r#"{{"jsonrpc":"2.0","id":1,"result":{number}}}"#);
        let limits = Limits::default().max_depth(1);
        let response = limits.from_str::<Response>(&text).unwrap();
        let result: serde_json::Number = response.result().unwrap();
        assert_eq!(result, serde_json::from_str(number).unwrap());
    }
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_values_work_as_params_and_results() {
    use serde_json::value::RawValue;

    let raw = RawValue::from_string("[1,2]".to_owned()).unwrap();
    let request = Request::new(1, "a", &raw);
    assert_eq!(
        request.to_json().unwrap(),
        r#"{"jsonrpc":"2.0","id":1,"method":"a","params":[1,2]}"#
    );
    assert_eq!(request.params::<Box<RawValue>>().unwrap().get(), "[1,2]");
}
