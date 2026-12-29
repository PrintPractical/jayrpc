use std::collections::HashSet;

use jayrpc::Id;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn read(text: &str) -> Id {
    serde_json::from_str(text).unwrap()
}

fn assert_unchanged(text: &str) {
    assert_eq!(serde_json::to_string(&read(text)).unwrap(), text);
}

#[test]
fn numbers_are_read_and_written() {
    assert_eq!(read("1"), Id::from(1));
    assert_eq!(read("-7"), Id::from(-7));
    for text in ["0", "1", "-7", "1.5", "18446744073709551615", "-9223372036854775808"] {
        assert!(matches!(read(text), Id::Number(_)), "{text}");
        assert_unchanged(text);
    }
}

#[test]
fn text_is_read_and_written() {
    assert_eq!(read(r#""abc""#), Id::from("abc"));
    // A number in quotes stays a text.
    assert_eq!(read(r#""1""#), Id::from("1"));
    assert_ne!(read(r#""1""#), Id::from(1));
    for text in [r#""""#, r#""abc""#, r#""1""#, r#""a\"b\nc""#] {
        assert_unchanged(text);
    }
}

#[test]
fn null_is_read_and_written() {
    assert_eq!(read("null"), Id::Null);
    assert_unchanged("null");
}

#[test]
fn wrong_types_are_refused() {
    for text in [
        "true",
        "false",
        "[]",
        "[1]",
        "{}",
        r#"{"a":1}"#,
        r#"{"$serde_json::private::Number":"x"}"#,
        r#"{"$serde_json::private::RawValue":"1"}"#,
    ] {
        let error = serde_json::from_str::<Id>(text).unwrap_err();
        assert!(error.is_data(), "{text}: {error}");
    }
    for value in [json!(true), json!([1]), json!({"a": 1})] {
        assert!(serde_json::from_value::<Id>(value).is_err());
    }
    let error = serde_json::from_str::<Id>("true").unwrap_err().to_string();
    assert!(error.contains("expected a string, a number or null"), "{error}");
}

#[test]
fn broken_json_is_refused() {
    for text in ["", "nul", "01", "1.", "\"a", "[", "{", "1 2"] {
        assert!(serde_json::from_str::<Id>(text).is_err(), "{text}");
    }
}

#[test]
fn works_as_a_field_and_through_a_value() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Message {
        id: Id,
    }

    for text in [r#"{"id":1}"#, r#"{"id":2.5}"#, r#"{"id":"a"}"#, r#"{"id":null}"#] {
        let message: Message = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::to_string(&message).unwrap(), text);

        let value = serde_json::to_value(&message).unwrap();
        assert_eq!(value, serde_json::from_str::<Value>(text).unwrap());
        assert_eq!(serde_json::from_value::<Message>(value).unwrap(), message);
    }
    assert!(serde_json::from_str::<Message>("{}").is_err());
}

#[cfg(feature = "arbitrary_precision")]
#[test]
fn long_numbers_survive() {
    for text in [
        "1234567890123456789012345678901234567890",
        "12345678901234567890123",
        "-12345678901234567890123",
        "-1234567890123456789012345678901234567890",
        "0.1234567890123456789012345678901234567890",
        "1.10",
    ] {
        assert_unchanged(text);
        assert_eq!(read(text).to_string(), text);

        let value: Value = serde_json::from_str(text).unwrap();
        assert_eq!(serde_json::from_value::<Id>(value).unwrap(), read(text));
    }
}

#[test]
fn is_made_from_integers_and_text() {
    assert_eq!(Id::from(1_u8), Id::from(1_i64));
    assert_eq!(Id::from(1_usize), Id::from(1_i32));
    assert_eq!(Id::from(u64::MAX).as_u64(), Some(u64::MAX));
    assert_eq!(Id::from(i64::MIN).as_i64(), Some(i64::MIN));
    assert_eq!(Id::from("a"), Id::from(String::from("a")));
}

#[test]
fn gives_out_what_it_holds() {
    let number = Id::from(-1);
    assert_eq!((number.as_i64(), number.as_u64()), (Some(-1), None));
    assert_eq!((number.as_str(), number.is_null()), (None, false));

    let text = Id::from("1");
    assert_eq!((text.as_i64(), text.as_u64()), (None, None));
    assert_eq!((text.as_str(), text.is_null()), (Some("1"), false));

    assert!(Id::Null.is_null());
    assert_eq!(Id::Null.as_str(), None);
    assert_eq!(read("1.5").as_i64(), None);
}

#[test]
fn is_shown_as_in_the_message() {
    assert_eq!(Id::Null.to_string(), "null");
    assert_eq!(Id::from(1).to_string(), "1");
    assert_eq!(Id::from("1").to_string(), r#""1""#);
    assert_eq!(Id::from("a\nb").to_string(), r#""a\nb""#);
}

#[test]
fn works_as_a_key() {
    let ids = HashSet::from([Id::Null, Id::from(1), Id::from("1"), read("1")]);
    assert_eq!(ids.len(), 3);
}
