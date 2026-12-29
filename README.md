# jayrpc

jayrpc, said "J-RPC", is a Rust library of its own for the messages of JSON-RPC
2.0 and 1.0: their structure, and reading and writing them. It opens no
connections and calls no methods.

It is at its very beginning. So far there is only `Id`, the id of a 2.0 message.

It needs Rust 1.85 or newer. The features `arbitrary_precision`,
`preserve_order` and `raw_value` turn on the features of the same name in
`serde_json`. None of them is on by default.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
