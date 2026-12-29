//! Strict reading, with and without allowed extensions.

use std::fmt::Debug;
use std::str::FromStr;

use jayrpc::{Error, ErrorKind, Extension, Limits, Message, Notification, Request, Response, Strict};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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

const PLAIN: &str = r#"{"jsonrpc":"2.0","id":1,"method":"a"}"#;
const TRACE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":1}"#;
const BOTH: &str = r#"{"jsonrpc":"2.0","id":1,"method":"a","auth":2,"trace":1}"#;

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

#[test]
fn without_allowed_extensions_every_extra_field_is_refused() {
    read::<Strict<Request>>(PLAIN).unwrap();
    assert_refused::<Strict<Request>>(TRACE, InvalidMessage, Some("trace"));
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","a\nb":null}"#;
    assert_refused::<Strict<Request>>(text, InvalidMessage, Some("a\nb"));
    // Normal reading stays as it is.
    read::<Request>(TRACE).unwrap();
}

#[test]
fn allowed_extensions_are_optional_and_others_are_refused() {
    read::<Strict<Request, Trace>>(PLAIN).unwrap();
    let request = read::<Strict<Request, Trace>>(TRACE).unwrap();
    assert_eq!(request.extension::<Trace>().unwrap(), Some(Trace(1)));
    assert_refused::<Strict<Request, Trace>>(BOTH, InvalidMessage, Some("auth"));

    for text in [PLAIN, TRACE, BOTH] {
        read::<Strict<Request, (Trace, Auth)>>(text).unwrap();
    }
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":1,"zone":3,"auth":2}"#;
    assert_refused::<Strict<Request, (Trace, Auth)>>(text, InvalidMessage, Some("zone"));
    // The name counts exactly.
    let text = TRACE.replace("trace", "Trace");
    assert_refused::<Strict<Request, Trace>>(&text, InvalidMessage, Some("Trace"));
}

#[test]
fn up_to_eight_extensions_can_be_allowed() {
    extension!(A, "a");
    extension!(B, "b");
    extension!(C, "c");
    extension!(D, "d");
    extension!(E, "e");
    extension!(F, "f");
    type Eight = (A, B, C, D, E, F, Trace, Auth);

    let text = |last: &str| {
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"a","a":1,"b":1,"c":1,"d":1,"e":1,"f":1,"trace":1,"{last}":1}}"#
        )
    };
    read::<Strict<Request, Eight>>(&text("auth")).unwrap();
    assert_refused::<Strict<Request, Eight>>(&text("g"), InvalidMessage, Some("g"));
}

#[test]
fn every_kind_of_message_can_be_read_strictly() {
    let notification = r#"{"jsonrpc":"2.0","method":"a","trace":1}"#;
    let response = r#"{"jsonrpc":"2.0","id":1,"result":2,"trace":1}"#;
    assert_refused::<Strict<Notification>>(notification, InvalidMessage, Some("trace"));
    assert_refused::<Strict<Response>>(response, InvalidMessage, Some("trace"));
    read::<Strict<Notification, Trace>>(notification).unwrap();
    read::<Strict<Response, Trace>>(response).unwrap();
    for text in [TRACE, notification, response] {
        assert_refused::<Strict<Message>>(text, InvalidMessage, Some("trace"));
        read::<Strict<Message, Trace>>(text).unwrap();
    }
}

#[test]
fn a_strict_message_is_used_and_written_like_a_normal_one() {
    let strict = Strict::<Request, Trace>::from_str(TRACE).unwrap();
    assert_eq!(strict.method(), "a");
    assert_eq!(strict.to_json().unwrap(), TRACE);
    assert_eq!(serde_json::to_string(&strict).unwrap(), TRACE);
    assert_eq!(strict.clone(), strict);

    let request: Request = strict.into_inner();
    assert_eq!(request, Request::from_str(TRACE).unwrap());

    // Without a second type, nothing is allowed.
    let error = Strict::<Request>::from_str(TRACE).unwrap_err();
    assert_eq!(error.field(), Some("trace"));
}

#[test]
fn own_limits_hold_in_strict_reading() {
    let limits = Limits::default().max_depth(2);
    limits.from_str::<Strict<Request>>(PLAIN).unwrap();
    limits.from_str::<Strict<Request, Trace>>(TRACE).unwrap();
    limits.from_str::<Strict<Request, (Trace, Auth)>>(BOTH).unwrap();
    let error = limits.from_str::<Strict<Request, Trace>>(BOTH).unwrap_err();
    assert_eq!((error.kind(), error.field()), (InvalidMessage, Some("auth")));

    let deep = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":[[1]]}"#;
    let error = limits.from_str::<Strict<Request, Trace>>(deep).unwrap_err();
    assert_eq!(error.kind(), LimitReached);
}

#[test]
fn everything_that_normal_reading_refuses_is_refused() {
    type Allowed = Strict<Request, Trace>;
    // Broken JSON goes before a field that is not allowed.
    assert_refused::<Allowed>(r#"{"jsonrpc":"2.0","id":1,"method":"a","auth":2"#, Parse, None);
    assert_refused::<Allowed>(&format!("{BOTH} x"), Parse, None);
    assert_refused::<Allowed>("[]", InvalidMessage, None);
    let repeated = r#"{"jsonrpc":"2.0","id":1,"method":"a","trace":1,"trace":1}"#;
    assert_refused::<Allowed>(repeated, InvalidMessage, Some("trace"));
    let missing = r#"{"jsonrpc":"2.0","method":"a","auth":2}"#;
    assert_refused::<Allowed>(missing, InvalidMessage, Some("id"));
}

#[test]
fn a_type_that_claims_a_name_of_the_spec_allows_nothing_more() {
    extension!(Claim, "result");

    read::<Strict<Request, Claim>>(PLAIN).unwrap();
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"a","result":1}"#;
    assert_refused::<Strict<Request, Claim>>(text, InvalidMessage, Some("result"));
}

#[cfg(feature = "arbitrary_precision")]
#[test]
fn a_number_with_many_digits_survives() {
    let text = TRACE.replace(r#""trace":1"#, r#""trace":1234567890123456789012345678901234567890"#);
    let strict = read::<Strict<Request, Trace>>(&text).unwrap();
    assert_eq!(strict.to_json().unwrap(), text);
}
