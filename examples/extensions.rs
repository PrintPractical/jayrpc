// A client, a gateway and a server that put fields of their own into the root
// message.
//
// cargo run --example extensions

use jayrpc::{Error, Extension, Request, Strict};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Trace {
    span: u32,
}

impl Extension for Trace {
    const NAME: &'static str = "trace";
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Auth(String);

impl Extension for Auth {
    const NAME: &'static str = "auth";
}

fn main() -> Result<(), Error> {
    let sent = Request::new(1, "add", (2, 3))
        .with_extension(Trace { span: 7 })?
        .to_json()?;
    println!("client:  {sent}");
    serve(&gateway(&sent)?)?;

    // This client sends a field that the gateway has never heard of.
    let sent = r#"{"jsonrpc":"2.0","id":2,"method":"add","params":[2,3],"tenant":"north"}"#;
    println!("client:  {sent}");
    let passed_on = gateway(sent)?;
    assert!(passed_on.contains(r#""tenant":"north""#));

    // The server accepts only what it knows.
    let error = serve(&passed_on).unwrap_err();
    println!("server:  {error}");
    assert_eq!(error.field(), Some("tenant"));
    Ok(())
}

/// Adds who is asking, and passes everything else on as it came.
fn gateway(text: &str) -> Result<String, Error> {
    let request = Request::from_str(text)?.with_extension(Auth("gateway".to_owned()))?;
    let text = request.to_json()?;
    println!("gateway: {text}");
    Ok(text)
}

/// Accepts a trace and an auth, and no other extra field.
fn serve(text: &str) -> Result<(), Error> {
    let request: Strict<Request, (Trace, Auth)> = Strict::from_str(text)?;
    // An allowed extension does not have to be there.
    let trace: Option<Trace> = request.extension()?;
    let auth: Option<Auth> = request.extension()?;
    println!("server:  {} with {trace:?} and {auth:?}", request.method());

    assert_eq!(trace, Some(Trace { span: 7 }));
    assert_eq!(auth, Some(Auth("gateway".to_owned())));
    Ok(())
}
