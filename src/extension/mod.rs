//! The root fields of a message that the specification does not know.

mod allowed;
mod extra;

pub use allowed::AllowedExtensions;
pub use extra::Extra;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// An own field in the root message, next to `id` and `method`: any serde type
/// that has a name.
///
/// ```
/// use jayrpc::{Extension, Request};
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Debug, PartialEq, Serialize, Deserialize)]
/// struct Trace {
///     span: u32,
/// }
///
/// impl Extension for Trace {
///     const NAME: &'static str = "trace";
/// }
///
/// let request = Request::new(1, "add", (2, 3)).with_extension(Trace { span: 7 })?;
/// let text = request.to_json()?;
/// assert_eq!(
///     text,
///     r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[2,3],"trace":{"span":7}}"#,
/// );
///
/// let request = Request::from_str(&text)?;
/// assert_eq!(request.extension::<Trace>()?, Some(Trace { span: 7 }));
/// # Ok::<(), jayrpc::Error>(())
/// ```
pub trait Extension: Serialize + DeserializeOwned {
    /// The name of the root field. The names of the specification, which are
    /// `jsonrpc`, `id`, `method`, `params`, `result` and `error`, cannot be used.
    const NAME: &'static str;
}

/// Whether the name belongs to the specification, in any version and any kind
/// of message.
fn is_reserved(name: &str) -> bool {
    matches!(
        name,
        "jsonrpc" | "id" | "method" | "params" | "result" | "error"
    )
}
