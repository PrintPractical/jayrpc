//! One list of good and bad texts, with which every message type has to do the
//! same in all ways of reading and writing.

mod common;

use common::{Text, check};

/// Valid messages, each with the plain types that accept it alone.
const VALID: &[(&str, &[&str])] = &[
    (r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,-3]}"#, &["Message", "Request"]),
    (
        r#"{"jsonrpc":"2.0","id":"\u00e9\ud83d\ude00\n","method":"add","params":{"a":[{}],"b":"é"}}"#,
        &["Message", "Request"],
    ),
    (r#" { "jsonrpc" : "2.0" , "id" : null , "method" : "" } "#, &["Message", "Request"]),
    (
        r#"{"trace":{"span":1.5},"jsonrpc":"2.0","id":-7,"method":"add"}"#,
        &["Message", "Request"],
    ),
    (
        r#"{"jsonrpc":"2.0","method":"log","trace":[true],"auth":null}"#,
        &["Message", "Notification"],
    ),
    (
        r#"{"jsonrpc":"2.0","method":"log","params":{},"zone":"a","trace":1}"#,
        &["Message", "Notification"],
    ),
    (r#"{"jsonrpc":"2.0","id":1,"result":null}"#, &["Message", "Response"]),
    (
        r#"{"jsonrpc":"2.0","id":1.5,"result":{"a":[false,1e3]},"auth":"b"}"#,
        &["Message", "Response"],
    ),
    (
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32000,"message":"a","data":[1],"more":2}}"#,
        &["Message", "Response"],
    ),
    (
        r#"{"id":1,"method":"add","params":[2,3]}"#,
        &["v1::Message", "v1::Request"],
    ),
    (
        r#"{"id":{"a":[1]},"method":"add","params":[],"trace":1,"auth":2}"#,
        &["v1::Message", "v1::Request"],
    ),
    (
        r#"{"jsonrpc":"1.0","id":false,"method":"add","params":[]}"#,
        &["v1::Message", "v1::Request"],
    ),
    (
        r#"{"id":null,"method":"log","params":[{"a":null}],"zone":[]}"#,
        &["v1::Message", "v1::Notification"],
    ),
    (r#"{"result":5,"error":null,"id":1}"#, &["v1::Message", "v1::Response"]),
    (r#"{"result":null,"error":null,"id":null}"#, &["v1::Message", "v1::Response"]),
    (
        r#"{"result":null,"error":"a","id":[1],"trace":1}"#,
        &["v1::Message", "v1::Response"],
    ),
];

/// Batches, valid ones and with broken entries.
const BATCHES: &[&str] = &[
    r#"[{"jsonrpc":"2.0","id":1,"method":"a"},{"jsonrpc":"2.0","method":"b","trace":1}]"#,
    r#"[{"jsonrpc":"2.0","id":1,"result":1,"trace":1,"auth":2}]"#,
    r#"[1,{"jsonrpc":"2.0","method":"b","method":"b"},[],{"id":1,"method":"a","params":[]}]"#,
];

/// JSON of every kind, but for numbers that not everybody can read.
const VALUES: &[&str] = &[
    "null",
    "true",
    "0",
    "-1",
    "1.5",
    "18446744073709551615",
    r#""""#,
    r#""2.0""#,
    r#""1.0""#,
    r#""\u0000\"""#,
    "[]",
    "[null]",
    "{}",
    r#"{"code":1}"#,
    r#"{"code":1.5,"message":"a"}"#,
    r#"{"code":9223372036854775808,"message":"a"}"#,
    r#"{"code":1,"message":"a"}"#,
];

/// The fields of one message of each form, for changing one at a time.
const FORMS: &[&[(&str, &str)]] = &[
    &[("jsonrpc", r#""2.0""#), ("id", "1"), ("method", r#""a""#), ("params", "[1]")],
    &[("jsonrpc", r#""2.0""#), ("id", "1"), ("result", "1")],
    &[("jsonrpc", r#""2.0""#), ("id", "1"), ("error", r#"{"code":1,"message":"a"}"#)],
    &[("id", "1"), ("method", r#""a""#), ("params", "[1]")],
    &[("result", "1"), ("error", "null"), ("id", "1")],
];

const NAMES: &[&str] =
    &["jsonrpc", "id", "method", "params", "result", "error", "trace", "auth", "zone"];

fn object<'a>(fields: impl IntoIterator<Item = &'a (&'a str, &'a str)>) -> String {
    let fields: Vec<_> =
        fields.into_iter().map(|(name, value)| format!(r#""{name}":{value}"#)).collect();
    format!("{{{}}}", fields.join(","))
}

/// The form with another value in this field, or with one more field.
fn with_field(form: &[(&str, &str)], name: &str, value: &str) -> String {
    let others = form.iter().filter(|(field, _)| *field != name);
    object(others.chain([&(name, value)]))
}

/// The first letter as an escape, which is another way to write the same name.
fn escaped(name: &str) -> String {
    format!(r"\u{:04x}{}", u32::from(name.as_bytes()[0]), &name[1..])
}

/// Checks a text that is JSON, alone and as an entry of a batch, which has room
/// for anything.
fn check_json(text: &str) -> Vec<&'static str> {
    let batch = format!(r#"[{text},{{"jsonrpc":"2.0","method":"a"}}]"#);
    let accepting = check(&batch, Text::Json);
    // Four kinds of messages, in four ways, in both types.
    assert_eq!(accepting.len(), 32, "{batch}");
    check(text, Text::Json)
}

#[test]
fn valid_messages() {
    for (text, expected) in VALID {
        let accepting = check_json(text);
        let plain: Vec<_> = accepting.into_iter().filter(|name| !name.contains('<')).collect();
        assert_eq!(&plain, expected, "{text}");
    }
    for text in BATCHES {
        assert_eq!(check(text, Text::Json).len(), 32, "{text}");
    }
}

#[test]
fn messages_that_are_cut_off() {
    for text in VALID.iter().map(|(text, _)| text).chain(BATCHES) {
        let text = text.trim_end();
        for (end, _) in text.char_indices() {
            check(&text[..end], Text::NotJson);
        }
    }
}

#[test]
fn something_behind_the_message() {
    for text in VALID.iter().map(|(text, _)| text).chain(BATCHES) {
        for more in ["x", "{}", ",", "]", "}", "\0", "\u{feff}", " null", text] {
            check(&format!("{text}{more}"), Text::NotJson);
        }
        check(&format!("{text} \t\r\n"), Text::Json);
    }
}

#[test]
fn fields_of_every_type() {
    for form in FORMS {
        assert!(!check_json(&object(*form)).is_empty());
        for name in NAMES {
            check_json(&object(form.iter().filter(|(field, _)| field != name)));
            for value in VALUES {
                check_json(&with_field(form, name, value));
            }
        }
    }
}

#[test]
fn repeated_fields_are_never_accepted() {
    for form in FORMS {
        for name in NAMES {
            let there = form.iter().find(|(field, _)| field == name);
            let first = there.map_or("1", |(_, value)| value);
            let others: Vec<_> = form.iter().filter(|(field, _)| field != name).collect();
            let escaped = escaped(name);
            for second in [first, "null"] {
                for (one, other) in [(*name, *name), (*name, &*escaped), (&*escaped, *name)] {
                    // Next to each other, and as far apart as can be.
                    let (one, other) = ((one, first), (other, second));
                    let near = object(others.iter().copied().chain([&one, &other]));
                    let far = object([&one].into_iter().chain(others.clone()).chain([&other]));
                    for text in [near, far] {
                        assert!(check_json(&text).is_empty(), "{text}");
                    }
                }
            }
        }
    }
}

#[test]
fn an_escaped_name_is_the_same_name() {
    for form in FORMS {
        let names: Vec<_> = form.iter().map(|(name, _)| escaped(name)).collect();
        let fields: Vec<_> =
            names.iter().zip(*form).map(|(name, (_, value))| (&**name, *value)).collect();
        assert_eq!(check_json(&object(&fields)), check_json(&object(*form)));
    }
}

#[test]
fn roots_that_are_no_message() {
    for text in VALUES {
        if text.starts_with('[') {
            continue;
        }
        assert!(check_json(text).is_empty(), "{text}");
    }
    assert!(check("[]", Text::Json).is_empty());
    // A batch in a batch is only a broken entry.
    assert_eq!(check(r#"[[{"jsonrpc":"2.0","method":"a"}]]"#, Text::Json).len(), 32);
}

/// What is not JSON, as a whole text and in every place of a message.
#[test]
fn broken_json() {
    let broken = [
        "",
        " ",
        "nul",
        "True",
        "NaN",
        "Infinity",
        "'a'",
        "01",
        "+1",
        "1.",
        ".5",
        "1e",
        "-",
        "0x1",
        "[1,]",
        "[1 2]",
        "{1:2}",
        r#"{"a"}"#,
        r#"{"a":}"#,
        r#"{"a":1,}"#,
        "/* a */ 1",
        // Escapes, in texts and in names.
        r#""\x""#,
        r#""\u12""#,
        r#""\u12g4""#,
        r#""\ud800""#,
        r#""\ud800\ud800""#,
        r#""\udc00""#,
        r#"{"\ud800":1}"#,
        "\"a\nb\"",
        "\"a\0b\"",
        "\"a",
        "\u{feff}1",
    ];
    for value in broken {
        check(value, Text::NotJson);
        if !value.trim().is_empty() {
            check(&format!("[{value}]"), Text::NotJson);
        }
        for form in FORMS {
            for name in NAMES {
                let text = with_field(form, name, value);
                check(&text, Text::NotJson);
                check(&format!(r#"[1,{text}]"#), Text::NotJson);
            }
        }
    }
    for text in [r#"{"jsonrpc":"2.0","\ud800":1}"#, r#"{"jsonrpc":"2.0",id:1}"#, "{,}", "[,]"] {
        check(text, Text::NotJson);
    }
}

#[test]
fn more_levels_than_the_default() {
    // The value of a root field is already the second level.
    for (levels, is) in [(125, Text::Json), (126, Text::OverLimit), (127, Text::OverLimit)] {
        let value = "[".repeat(levels) + &"]".repeat(levels);
        for form in FORMS {
            for name in NAMES {
                check(&with_field(form, name, &value), is);
            }
        }
    }
}

// Without arbitrary_precision, serde_json rounds decimals, and for some of them
// the last digit changes with every reading. So the numbers here, which have to
// be read back as they were, are chosen, and are not made at random.
#[test]
fn huge_numbers() {
    let digits = "9".repeat(5000);
    let tiny = format!("0.{}1", "0".repeat(5000));
    for number in [
        "18446744073709551616",
        "-9223372036854775809",
        "1234567890123456789012345678901234567890",
        "0.1234567890123456789012345678901234567890",
        "1e300",
        "1E-400",
        "-0",
        "-0.0",
        &tiny,
    ] {
        for form in FORMS {
            for name in NAMES {
                check_json(&with_field(form, name, number));
            }
        }
    }

    // A known difference that is allowed: without arbitrary_precision,
    // serde_json has no number that is so large, and says that the text is
    // broken. This asks serde_json, because another crate can turn that on.
    let is = match serde_json::from_str::<serde_json::Number>("1e999") {
        Ok(_) => Text::Json,
        Err(_) => Text::NotJson,
    };
    for number in ["1e999", "-1e999", "1e99999999999999999999", &digits] {
        let request = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"a","params":[{number}]}}"#);
        assert_eq!(check(&request, is).is_empty(), is == Text::NotJson);
        check(&format!("[{request}]"), is);
        for name in NAMES {
            check(&with_field(FORMS[4], name, number), is);
        }
        check(number, is);
    }
}
