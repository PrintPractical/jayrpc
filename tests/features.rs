//! What the optional features of serde_json change and what they must not, for
//! 2.0 and 1.0, and values that cannot be written with any of them.
//!
//! The tests for numbers do not ask which feature of this package is on, but
//! what serde_json does. So they also hold when another crate turns the feature
//! on, as in `cargo test --features serde_json/arbitrary_precision`.

use std::collections::HashMap;
use std::fmt::Debug;

use jayrpc::{Batch, Error, ErrorKind, ErrorObject, Extension, Request, Response, Strict, v1};
use serde::ser::Error as _;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Number, Value};

/// Numbers that only stay as they are with arbitrary_precision.
const LONG: &[&str] = &[
    "1234567890123456789012345678901234567890",
    "-1234567890123456789012345678901234567890",
    "0.1234567890123456789012345678901234567890",
    "31415926535897932384.62643383279502884197",
    "1.10",
];

/// The number as serde_json gives it back: unchanged with arbitrary_precision,
/// and rounded without.
fn kept(number: &str) -> String {
    let kept = serde_json::from_str::<Value>(number).unwrap().to_string();
    if cfg!(feature = "arbitrary_precision") {
        assert_eq!(kept, number);
    }
    kept
}

/// An own type for everything that a message can hold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Amount {
    exact: Number,
    list: Vec<Value>,
}

impl Extension for Amount {
    const NAME: &'static str = "amount";
}

#[test]
fn long_numbers_are_passed_on() {
    for number in LONG {
        let messages = |number: &str| {
            [
                format!(
                    r#"{{"jsonrpc":"2.0","id":{number},"method":"a","params":{{"b":[{number}]}},"zone":{number}}}"#
                ),
                format!(r#"{{"jsonrpc":"2.0","method":"a","params":[{number}]}}"#),
                format!(r#"{{"jsonrpc":"2.0","id":{number},"result":{number}}}"#),
                format!(
                    r#"{{"jsonrpc":"2.0","id":1,"error":{{"code":1,"message":"a","data":{number}}}}}"#
                ),
            ]
        };
        let expected = messages(&kept(number));
        for (text, expected) in messages(number).iter().zip(&expected) {
            let message = jayrpc::Message::from_str(text).unwrap();
            assert_eq!(&message.to_json().unwrap(), expected);
            assert_eq!(&serde_json::to_string(&message).unwrap(), expected);
            // Through a Value, numbers take another way than from a text.
            let value = serde_json::to_value(&message).unwrap();
            assert_eq!(serde_json::from_value::<jayrpc::Message>(value).unwrap(), message);
        }
        let batch: Batch = Batch::from_str(&format!("[{}]", messages(number).join(","))).unwrap();
        assert_eq!(batch.to_json().unwrap().unwrap(), format!("[{}]", expected.join(",")));

        let messages = |number: &str| {
            [
                format!(
                    r#"{{"id":[{number}],"method":"a","params":[{number}],"zone":{{"b":{number}}}}}"#
                ),
                format!(r#"{{"id":null,"method":"a","params":[{number}]}}"#),
                format!(r#"{{"result":{number},"error":null,"id":{number}}}"#),
                format!(r#"{{"result":null,"error":[{number}],"id":1}}"#),
            ]
        };
        for (text, expected) in messages(number).iter().zip(messages(&kept(number))) {
            let message = v1::Message::from_str(text).unwrap();
            assert_eq!(message.to_json().unwrap(), expected);
            assert_eq!(serde_json::to_string(&message).unwrap(), expected);
            let value = serde_json::to_value(&message).unwrap();
            assert_eq!(serde_json::from_value::<v1::Message>(value).unwrap(), message);
        }
    }
}

#[test]
fn long_numbers_survive_in_own_types() {
    for number in LONG {
        let kept = kept(number);
        let json = format!(r#"{{"exact":{kept},"list":[{kept}]}}"#);
        let amount = Amount {
            exact: serde_json::from_str(number).unwrap(),
            list: vec![serde_json::from_str(number).unwrap()],
        };

        let request = Request::new(1, "a", &amount).with_extension(amount.clone()).unwrap();
        let text = request.to_json().unwrap();
        assert_eq!(
            text,
            format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{json},"amount":{json}}}"#)
        );
        let request = Strict::<Request, Amount>::from_str(&text).unwrap();
        assert_eq!(request.params::<Amount>().unwrap(), amount);
        assert_eq!(request.extension::<Amount>().unwrap().unwrap(), amount);

        let text = Response::success(1, &amount).to_json().unwrap();
        assert_eq!(text, format!(r#"{{"jsonrpc":"2.0","id":1,"result":{json}}}"#));
        assert_eq!(Response::from_str(&text).unwrap().result::<Amount>().unwrap(), amount);

        let error = ErrorObject::new(1, "a").with_data(&amount).unwrap();
        let text = Response::failure(1, error).to_json().unwrap();
        assert!(text.contains(&format!(r#""data":{json}"#)), "{text}");
        let response = Response::from_str(&text).unwrap();
        assert_eq!(response.error().unwrap().data::<Amount>().unwrap(), amount);

        let request = v1::Request::new(1, "a", [&amount]).with_extension(amount.clone()).unwrap();
        let text = request.to_json().unwrap();
        assert_eq!(text, format!(r#"{{"id":1,"method":"a","params":[{json}],"amount":{json}}}"#));
        let request = Strict::<v1::Request, Amount>::from_str(&text).unwrap();
        assert_eq!(request.params::<(Amount,)>().unwrap().0, amount);
        assert_eq!(request.extension::<Amount>().unwrap().unwrap(), amount);

        let text = v1::Response::success(1, &amount).to_json().unwrap();
        assert_eq!(v1::Response::from_str(&text).unwrap().result::<Amount>().unwrap(), amount);
        let text = v1::Response::failure(1, &amount).to_json().unwrap();
        let error = v1::Response::from_str(&text).unwrap().error::<Amount>().unwrap();
        assert_eq!(error, Some(amount));
    }
}

/// The numbers of Rust work with each feature. The largest ones of 128 bits need
/// arbitrary_precision, and without it they are an error and are not rounded.
#[test]
fn numbers_of_rust_are_params() {
    fn check<T: Serialize + for<'a> Deserialize<'a> + PartialEq + Debug>(number: T) {
        let text = Request::new(1, "a", [&number]).to_json().unwrap();
        assert_eq!(Request::from_str(&text).unwrap().params::<(T,)>().unwrap().0, number);
        let text = v1::Request::new(1, "a", [&number]).to_json().unwrap();
        assert_eq!(v1::Request::from_str(&text).unwrap().params::<(T,)>().unwrap().0, number);
    }
    check(u64::MAX);
    check(i64::MIN);
    check(0.1_f64);
    check(-1.5_f32);
    check(f64::MAX);
    if kept(LONG[0]) == LONG[0] {
        check(u128::MAX);
        check(i128::MIN);
    } else {
        assert_value_error(Request::new(1, "a", [u128::MAX]).to_json(), "params");
    }
}

#[test]
fn extra_fields_keep_their_order() {
    for start in [
        r#"{"jsonrpc":"2.0","id":1,"method":"a","params":{"y":1,"b":2}"#,
        r#"{"jsonrpc":"2.0","method":"a""#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"y":1,"b":2}"#,
        r#"{"id":1,"method":"a","params":[{"y":1,"b":2}]"#,
        r#"{"result":null,"error":{"y":1,"b":2},"id":{"y":1,"b":2}"#,
    ] {
        let text = format!(r#"{start},"zone":1,"auth":{{"d":1,"c":2}},"trace":3,"b":4}}"#);
        let written = if start.contains("jsonrpc") {
            jayrpc::Message::from_str(&text).unwrap().to_json().unwrap()
        } else {
            v1::Message::from_str(&text).unwrap().to_json().unwrap()
        };
        if cfg!(feature = "preserve_order") {
            assert_eq!(written, text);
        }
        // Whatever the order, nothing is lost and nothing changes any more.
        let value = |text| serde_json::from_str::<Value>(text).unwrap();
        assert_eq!(value(&written), value(&text));
    }
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_values_work_everywhere() {
    use serde_json::value::RawValue;

    #[derive(Debug, Serialize, Deserialize)]
    struct Raw(Box<RawValue>);

    impl Extension for Raw {
        const NAME: &'static str = "raw";
    }

    const JSON: &str = r#"[1,{"b":[null,"c"]}]"#;
    let raw = || RawValue::from_string(JSON.to_owned()).unwrap();

    let request = Request::new(1, "a", raw()).with_extension(Raw(raw())).unwrap();
    let text = request.to_json().unwrap();
    assert_eq!(
        text,
        format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":{JSON},"raw":{JSON}}}"#)
    );
    let request = Strict::<Request, Raw>::from_str(&text).unwrap();
    assert_eq!(request.params::<Box<RawValue>>().unwrap().get(), JSON);
    assert_eq!(request.extension::<Raw>().unwrap().unwrap().0.get(), JSON);

    let text = Response::success(1, raw()).to_json().unwrap();
    assert_eq!(text, format!(r#"{{"jsonrpc":"2.0","id":1,"result":{JSON}}}"#));
    let response = Response::from_str(&text).unwrap();
    assert_eq!(response.result::<Box<RawValue>>().unwrap().get(), JSON);

    let error = ErrorObject::new(1, "a").with_data(raw()).unwrap();
    assert_eq!(error.data::<Box<RawValue>>().unwrap().get(), JSON);

    let request = v1::Request::new(1, "a", raw()).with_extension(Raw(raw())).unwrap();
    let text = request.to_json().unwrap();
    assert_eq!(text, format!(r#"{{"id":1,"method":"a","params":{JSON},"raw":{JSON}}}"#));
    let request = Strict::<v1::Request, Raw>::from_str(&text).unwrap();
    assert_eq!(request.params::<Box<RawValue>>().unwrap().get(), JSON);
    assert_eq!(request.extension::<Raw>().unwrap().unwrap().0.get(), JSON);

    let response = v1::Response::success(1, raw());
    assert_eq!(response.result::<Box<RawValue>>().unwrap().get(), JSON);
    let response = v1::Response::failure(1, raw());
    assert_eq!(response.error::<Box<RawValue>>().unwrap().unwrap().get(), JSON);

    // Any other JSON than an array or an object is refused as usual.
    let number = RawValue::from_string("1".to_owned()).unwrap();
    assert_value_error(Request::new(1, "a", number).to_json(), "params");
}

/// A type whose Serialize fails.
struct Failing;

impl Serialize for Failing {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        Err(S::Error::custom("no luck"))
    }
}

#[track_caller]
fn assert_value_error<T: Debug>(result: Result<T, Error>, field: &str) {
    let error = result.unwrap_err();
    assert_eq!((error.kind(), error.field()), (ErrorKind::Value, Some(field)), "{error}");
    assert!(error.to_string().contains(&format!("{field:?}")), "{error}");
}

/// Both ways of writing fail, and say the same.
macro_rules! assert_unwritable {
    ($message:expr, $field:expr) => {
        let message = $message;
        let theirs = serde_json::to_string(&message).unwrap_err().to_string();
        assert_eq!(theirs, message.to_json().unwrap_err().to_string());
        assert_value_error(message.to_json(), $field);
    };
}

#[test]
fn values_that_cannot_be_written_name_the_field() {
    fn check<T: Serialize + Clone>(value: T) {
        assert_unwritable!(Request::new(1, "a", value.clone()), "params");
        assert_unwritable!(jayrpc::Notification::new("a", value.clone()), "params");
        assert_unwritable!(Response::success(1, value.clone()), "result");
        assert_unwritable!(jayrpc::Message::from(Request::new(1, "a", value.clone())), "params");
        assert_value_error(ErrorObject::new(1, "a").with_data(value.clone()), "data");

        assert_unwritable!(v1::Request::new(1, "a", value.clone()), "params");
        assert_unwritable!(v1::Notification::new("a", value.clone()), "params");
        assert_unwritable!(v1::Response::success(1, value.clone()), "result");
        assert_unwritable!(v1::Response::failure(1, value.clone()), "error");
        assert_unwritable!(v1::Message::from(v1::Request::new(1, "a", value)), "params");
    }
    // A map whose keys are not text, alone and deep inside.
    let map = HashMap::from([((1, 2), 3)]);
    check(map.clone());
    check((1, [Some(map)]));
    check(&Failing);
    check([&Failing]);

    // JSON, but not what params can be.
    fn check_params<T: Serialize + Copy>(value: T) {
        assert_unwritable!(Request::new(1, "a", value), "params");
        assert_unwritable!(jayrpc::Notification::new("a", value), "params");
        assert_unwritable!(v1::Request::new(1, "a", value), "params");
        assert_unwritable!(v1::Notification::new("a", value), "params");
    }
    check_params(5);
    check_params(1.5);
    check_params(u64::MAX);
    check_params(true);
    check_params("text");
}

#[test]
fn extensions_that_cannot_be_written_name_the_field() {
    struct Broken;

    impl Serialize for Broken {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            Failing.serialize(serializer)
        }
    }

    impl<'de> Deserialize<'de> for Broken {
        fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
            Ok(Broken)
        }
    }

    impl Extension for Broken {
        const NAME: &'static str = "broken";
    }

    #[derive(Serialize, Deserialize)]
    struct Map(HashMap<(i32, i32), i32>);

    impl Extension for Map {
        const NAME: &'static str = "map";
    }

    let map = || Map(HashMap::from([((1, 2), 3)]));
    assert_value_error(Request::new(1, "a", ()).with_extension(Broken), "broken");
    assert_value_error(Request::new(1, "a", ()).with_extension(map()), "map");
    assert_value_error(Response::success(1, 1).with_extension(map()), "map");
    assert_value_error(v1::Request::new(1, "a", ()).with_extension(Broken), "broken");
    assert_value_error(v1::Response::success(1, 1).with_extension(map()), "map");
}
