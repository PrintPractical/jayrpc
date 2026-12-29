// Reads and writes messages of 2.0 and 1.0 with nothing but jayrpc.

use jayrpc::{Batch, Error, ErrorCode, ErrorObject, Message, Request, Response, Strict, v1};

fn main() -> Result<(), Error> {
    version_2()?;
    version_1()?;
    strict()?;
    batch()
}

/// Carries out a request, which is up to your program.
fn answer(request: &Request) -> Response {
    let id = request.id().clone();
    if request.method() != "add" {
        let error = ErrorObject::new(ErrorCode::METHOD_NOT_FOUND, "Method not found");
        return Response::failure(id, error);
    }
    match request.params::<(i32, i32)>() {
        Ok((a, b)) => Response::success(id, a + b),
        Err(_) => {
            let error = ErrorObject::new(ErrorCode::INVALID_PARAMS, "Two numbers, please");
            Response::failure(id, error)
        }
    }
}

fn version_2() -> Result<(), Error> {
    let question = Request::new(1, "add", (2, 3)).to_json()?;
    println!("2.0 request:  {question}");

    let reply = answer(&Request::from_str(&question)?).to_json()?;
    println!("2.0 response: {reply}");

    let response = Response::from_str(&reply)?;
    assert_eq!(response.result::<i32>()?, 5);

    let response = answer(&Request::new(2, "divide", (6, 3)));
    let error = response.error().expect("there is no such method");
    assert_eq!(error.code(), ErrorCode::METHOD_NOT_FOUND);
    Ok(())
}

fn version_1() -> Result<(), Error> {
    let question = v1::Request::new(1, "add", (2, 3)).to_json()?;
    println!("1.0 request:  {question}");

    let request = v1::Request::from_str(&question)?;
    let (a, b): (i32, i32) = request.params()?;
    let reply = v1::Response::success(request.id().clone(), a + b).to_json()?;
    println!("1.0 response: {reply}");

    let response = v1::Response::from_str(&reply)?;
    assert_eq!(response.result::<i32>()?, 5);
    Ok(())
}

fn strict() -> Result<(), Error> {
    let text = r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,3]}"#;
    let request: Strict<Request> = Strict::from_str(text)?;
    assert_eq!(request.method(), "add");

    let text = r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,3],"debug":true}"#;
    let error = Strict::<Request>::from_str(text).unwrap_err();
    println!("refused:      {error}");
    assert_eq!(error.field(), Some("debug"));
    Ok(())
}

fn batch() -> Result<(), Error> {
    // A request, an entry that is no message, and a notification.
    let text = r#"[
        {"jsonrpc":"2.0","id":1,"method":"add","params":[2,3]},
        {"hello":"world"},
        {"jsonrpc":"2.0","method":"log","params":["started"]}
    ]"#;

    let mut answers = Batch::new();
    for entry in Batch::<Message>::from_str(text)? {
        match entry {
            Ok(Message::Request(request)) => answers.push(answer(&request)),
            // Nobody waits for an answer to these.
            Ok(Message::Notification(_) | Message::Response(_)) => {}
            Err(error) => answers.push(Response::for_invalid(&error)),
        }
    }
    assert_eq!(answers.len(), 2);

    // It is `None` if there is nothing to send.
    if let Some(reply) = answers.to_json()? {
        println!("batch:        {reply}");
    }
    Ok(())
}
