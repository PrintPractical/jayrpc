//! The limits for a batch, by default and set by the developer.

use std::fmt::Debug;
use std::str::FromStr;

use jayrpc::{
    Batch, Error, ErrorKind, Extension, Incoming, Limits, Message, Notification, Request, Response,
    Strict,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use ErrorKind::{InvalidMessage, LimitReached, Parse};

#[derive(Serialize, Deserialize)]
struct Trace(Vec<Vec<i32>>);

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

const REQUEST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"a"}"#;

fn batch_of(count: usize, entry: &str) -> String {
    format!("[{}]", vec![entry; count].join(","))
}

/// Runs the check for each type that can hold a batch.
macro_rules! for_batches {
    ($check:ident($($argument:expr),*)) => {
        $check::<Batch>($($argument),*);
        $check::<Batch<Request>>($($argument),*);
        $check::<Batch<Strict<Request>>>($($argument),*);
        $check::<Batch<Strict<Message, Trace>>>($($argument),*);
        $check::<Incoming>($($argument),*);
        $check::<Incoming<Strict<Request, Trace>>>($($argument),*);
    };
}

#[test]
fn a_batch_has_1000_entries_by_default() {
    fn check<T: FromStr<Err = Error> + DeserializeOwned + Debug>(entry: &str) {
        let fits = batch_of(1000, entry);
        fits.parse::<T>().unwrap();
        serde_json::from_str::<T>(&fits).unwrap();

        let error = batch_of(1001, entry).parse::<T>().unwrap_err();
        assert_eq!(error.kind(), LimitReached);
        let text = "limit reached: the batch has more than 1000 entries";
        assert_eq!(error.to_string(), text);
        let error = serde_json::from_str::<T>(&batch_of(1001, entry)).unwrap_err();
        assert!(error.to_string().starts_with(text), "{error}");
    }
    for_batches!(check(REQUEST));
    for_batches!(check("1"));
}

#[test]
fn an_own_number_of_entries_can_be_higher_or_lower() {
    macro_rules! check {
        ($($type:ty),*) => {$(
            let limits = Limits::default().max_batch_entries(2000);
            limits.from_str::<$type>(&batch_of(1001, REQUEST)).unwrap();
            limits.from_str::<$type>(&batch_of(2000, REQUEST)).unwrap();
            let error = limits.from_str::<$type>(&batch_of(2001, REQUEST)).unwrap_err();
            assert_eq!(error.kind(), LimitReached);

            let limits = Limits::default().max_batch_entries(50);
            limits.from_str::<$type>(&batch_of(50, REQUEST)).unwrap();
            let error = limits.from_str::<$type>(&batch_of(51, REQUEST)).unwrap_err();
            assert_eq!(error.to_string(), "limit reached: the batch has more than 50 entries");
        )*};
    }
    check!(Batch, Batch<Strict<Request, Trace>>, Incoming, Incoming<Strict<Message>>);
}

#[test]
fn with_a_limit_of_0_only_single_messages_are_read() {
    let limits = Limits::default().max_batch_entries(0);
    limits.from_str::<Incoming>(REQUEST).unwrap();
    let error = limits.from_str::<Incoming>(&batch_of(1, REQUEST)).unwrap_err();
    assert_eq!(error.kind(), LimitReached);
    let error = limits.from_str::<Incoming>("[]").unwrap_err();
    assert_eq!(error.kind(), InvalidMessage);
}

#[test]
fn nothing_behind_the_limit_is_read() {
    fn check<T: FromStr<Err = Error> + DeserializeOwned + Debug>(text: &str) {
        let error = text.parse::<T>().unwrap_err();
        assert_eq!(error.kind(), LimitReached);
        assert!(error.to_string().len() < 100);
        let answer = Response::for_invalid(&error).to_json().unwrap();
        assert!(answer.starts_with(r#"{"jsonrpc":"2.0","id":null,"error":"#));
        let error = serde_json::from_str::<T>(text).unwrap_err().to_string();
        assert!(error.starts_with("limit reached: "), "{error}");
    }
    let million = batch_of(1_000_000, "1");
    for_batches!(check(&million));
    // Broken from the first entry over the limit on.
    let broken = format!("[{}nonsense", "1,".repeat(1000));
    for_batches!(check(&broken));
    // It is the limit that hides it: before the limit it is a parse error.
    let earlier = format!("[{}nonsense", "1,".repeat(999));
    assert_eq!(earlier.parse::<Batch>().unwrap_err().kind(), Parse);
}

#[test]
fn a_depth_holds_inside_a_batch() {
    fn check<T: FromStr<Err = Error> + DeserializeOwned + Debug>(inner: usize, fits: bool) {
        // The batch and the message are two levels around the others.
        let text = nested(inner);
        let ours = text.parse::<T>();
        assert_eq!(ours.is_ok(), fits, "{inner}");
        assert_eq!(serde_json::from_str::<T>(&text).is_ok(), fits, "{inner}");
        if let Err(error) = ours {
            assert_eq!(error.kind(), LimitReached, "{inner}");
        }
    }
    fn nested(inner: usize) -> String {
        let (open, close) = ("[".repeat(inner), "]".repeat(inner));
        format!(r#"[{{"jsonrpc":"2.0","id":1,"method":"a","params":{open}{close}}}]"#)
    }
    for_batches!(check(124, true));
    for_batches!(check(125, false));
    for_batches!(check(100_000, false));

    macro_rules! check_own {
        ($($type:ty),*) => {$(
            let limits = Limits::default().max_depth(4);
            limits.from_str::<$type>(&nested(2)).unwrap();
            let error = limits.from_str::<$type>(&nested(3)).unwrap_err();
            assert_eq!(error.kind(), LimitReached);
            // In a field that no rule asks for, and in an entry that is no message.
            for text in [
                r#"[{"jsonrpc":"2.0","id":1,"method":"a","trace":[[[]]]}]"#,
                "[[[[[]]]]]",
            ] {
                let error = limits.from_str::<$type>(text).unwrap_err();
                assert_eq!(error.kind(), LimitReached, "{text}");
            }
            limits.from_str::<$type>("[[[[]]]]").unwrap();

            // There is no room for an entry inside of the batch.
            let limits = Limits::default().max_depth(1);
            let error = limits.from_str::<$type>(&batch_of(1, REQUEST)).unwrap_err();
            assert_eq!(error.kind(), LimitReached);
        )*};
    }
    check_own!(Batch, Batch<Strict<Request, Trace>>, Incoming, Incoming<Strict<Message>>);
}

#[test]
fn own_limits_can_be_used_for_every_type() {
    macro_rules! check {
        ($text:expr => $($type:ty),*) => {$(
            Limits::default()
                .max_batch_entries(50)
                .max_depth(32)
                .from_str::<$type>($text)
                .unwrap();
        )*};
    }
    check!(REQUEST => Request, Message, Strict<Request>, Strict<Message, Trace>, Incoming);
    check!(r#"{"jsonrpc":"2.0","method":"a"}"# => Notification, Strict<Notification>);
    check!(r#"{"jsonrpc":"2.0","id":1,"result":1}"# => Response, Strict<Response>);
    check!(
        &batch_of(50, REQUEST) =>
        Batch, Batch<Request>, Batch<Notification>, Batch<Response>, Batch<Strict<Request>>, Incoming
    );
}
