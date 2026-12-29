# jayrpc

jayrpc, said "J-RPC", is a complete JSON-RPC message library for Rust, for
JSON-RPC 2.0 and 1.0, with typed extensions. It is a library of its own, and not
an add-on to another one.

It describes, reads and writes the messages: requests, notifications, responses
and batches. Your own serde types are the params, the results and the
extensions.

## Start

```toml
[dependencies]
jayrpc = "0.1"
serde = { version = "1", features = ["derive"] }
```

An extension is a field of your own in the root message, next to `id` and
`method`. It is a normal serde type with a name:

```rust
use jayrpc::{Error, Extension, Request};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Trace {
    span: u32,
}

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

fn main() -> Result<(), Error> {
    // Make a request, add the extension and write it.
    let request = Request::new(1, "add", (2, 3)).with_extension(Trace { span: 7 })?;
    let text = request.to_json()?;
    assert_eq!(
        text,
        r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,3],"trace":{"span":7}}"#,
    );

    // Read it back.
    let request = Request::from_str(&text)?;
    let (a, b): (i32, i32) = request.params()?;
    assert_eq!(a + b, 5);
    assert_eq!(request.extension::<Trace>()?, Some(Trace { span: 7 }));
    Ok(())
}
```

`Notification` and `Response` work in the same way, and `Message` is any of the
three. Extra root fields that you did not ask for are no error. They are kept,
and written again when you pass the message on.

Every type has `from_str` and `to_json`, so you do not need to know serde_json.
`serde_json::from_str` and `serde_json::to_string` work with all of them too,
but `Incoming`, which is shown below, is only for reading.

`Request::new` never fails. Params that cannot become JSON, or that become
something other than an array or an object, are reported when you write the
message:

```rust
use jayrpc::Request;

let error = Request::new(1, "add", 5).to_json().unwrap_err();
assert_eq!(error.field(), Some("params"));
```

## Strict reading

`Strict` refuses extra root fields, or all but the extensions that you name:
`Strict<Request>`, `Strict<Request, Trace>` or `Strict<Request, (Trace, Auth)>`.
The named ones do not have to be there.

```rust
use jayrpc::{Error, Extension, Request, Strict};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Trace(u32);

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

fn main() -> Result<(), Error> {
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"ping","trace":7}"#;

    let error = Strict::<Request>::from_str(text).unwrap_err();
    assert_eq!(error.field(), Some("trace"));

    let request: Strict<Request, Trace> = Strict::from_str(text)?;
    assert_eq!(request.method(), "ping");
    let _request: Request = request.into_inner();
    Ok(())
}
```

For a message that you have read already, there are `deny_extensions()` and
`deny_extensions_except::<Trace>()`.

## Answering invalid text

An `Error` says what was wrong and in which field. That is for you.
`Response::for_invalid` makes the answer for the sender, with the standard code
and without details:

```rust
use jayrpc::{Error, Request, Response};

fn main() -> Result<(), Error> {
    let error = Request::from_str(r#"{"jsonrpc":"2.0","id":1}"#).unwrap_err();
    assert_eq!(error.to_string(), r#"invalid message: "method" is missing"#);
    assert_eq!(
        Response::for_invalid(&error).to_json()?,
        r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid Request"}}"#,
    );
    Ok(())
}
```

## Batches

A `Batch` is a collection in which each entry is a message or an error of its
own, so a broken entry does not spoil the others:

```rust
use jayrpc::{Batch, Error, Message, Response};

fn main() -> Result<(), Error> {
    let text = r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"log"},5]"#;

    let mut answers = Batch::new();
    for entry in Batch::<Message>::from_str(text)? {
        match entry {
            Ok(Message::Request(request)) => {
                answers.push(Response::success(request.id().clone(), "pong"));
            }
            Ok(_) => {} // Only requests are answered.
            Err(error) => answers.push(Response::for_invalid(&error)),
        }
    }
    assert_eq!(answers.len(), 2);

    // There is no text if there is nothing to send.
    if let Some(text) = answers.to_json()? {
        println!("{text}");
    }
    Ok(())
}
```

Where one message or a batch may come, read an `Incoming`.

## Limits of your own

Reading stops at 1000 entries in a batch, and at 126 arrays and objects inside of
each other. Set other limits with `Limits`, which reads every type:

```rust
use jayrpc::{Batch, ErrorKind, Limits, Request};

let limits = Limits::default().max_batch_entries(2).max_depth(32);
let error = limits.from_str::<Batch<Request>>("[1,2,3]").unwrap_err();
assert_eq!(error.kind(), ErrorKind::LimitReached);
```

The depth can only be set lower, because deeper text could crash a program.

## JSON-RPC 1.0

The module `v1` has the same types for programs that talk to older ones.
Extensions, `Strict` and `Limits` work with them too. There are no batches in
1.0.

```rust
use jayrpc::{Error, v1};

fn main() -> Result<(), Error> {
    let request = v1::Request::new(1, "add", (2, 3));
    assert_eq!(request.to_json()?, r#"{"id":1,"method":"add","params":[2,3]}"#);

    let response = v1::Response::from_str(r#"{"result":5,"error":null,"id":1}"#)?;
    assert_eq!(response.result::<i32>()?, 5);
    Ok(())
}
```

## Optional features

Each one turns on the feature of the same name in serde_json. None is on by
default.

```toml
[dependencies]
jayrpc = { version = "0.1", features = ["arbitrary_precision", "preserve_order"] }
```

- `arbitrary_precision` keeps every digit of very large and very precise numbers.
  Without it, they are rounded to an `f64`, and `1e999`, which is too large for
  that, is refused.
- `preserve_order` keeps the order of extra root fields and of the fields inside
  of objects. Without it, they are sorted by name.
- `raw_value` lets you use `Box<serde_json::value::RawValue>` as params, results
  and extensions. It holds the same JSON, but not always the same text: spaces,
  for example, are gone.

## What it does not do

- It opens no connections, calls no methods and does not match answers to calls.
- It does not limit the size of a text, which is in memory already when it gets
  here. Limit that in your program while you receive.

## Examples

In the repository, `cargo run --example without_serde_json` and
`cargo run --example extensions` show more.

## Rust version

jayrpc needs Rust 1.85 or newer.

## License

Licensed under either of the Apache License, Version 2.0 (`LICENSE-APACHE`) or
the MIT license (`LICENSE-MIT`), at your option: `MIT OR Apache-2.0`.
