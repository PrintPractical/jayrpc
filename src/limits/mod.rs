//! The one way on which a text is read, and the limits for it.

mod read;
mod value;

pub use read::{ReadMessage, Reading};
pub(crate) use read::{deserialize, impl_reading};

use crate::error::Error;

/// How much a text may ask for before it is refused.
///
/// The defaults need no setup: `Request::from_str` and the functions of
/// serde_json use them. For limits of your own, read with this type:
///
/// ```
/// use jayrpc::{ErrorKind, Limits, Request};
///
/// let limits = Limits::default().max_depth(3);
/// let text = r#"{"jsonrpc":"2.0","id":1,"method":"add","params":[[1],[2]]}"#;
/// let request: Request = limits.from_str(text)?;
/// assert_eq!(request.method(), "add");
///
/// let error = limits.max_depth(2).from_str::<Request>(text).unwrap_err();
/// assert_eq!(error.kind(), ErrorKind::LimitReached);
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Limits {
    max_depth: usize,
    max_batch_entries: usize,
}

/// serde_json gives up at the 128th level. The first level that is too deep has
/// to be one that it still reads, because the error is ours only then.
const HIGHEST_DEPTH: usize = 126;

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_depth: HIGHEST_DEPTH,
            max_batch_entries: 1000,
        }
    }
}

impl Limits {
    /// Sets how many arrays and objects may stand inside of each other. The
    /// message itself is the first of them, and its params are the second. In a
    /// batch, the batch is the first and each entry the second.
    ///
    /// The default of 126 is also the highest: a higher number means 126. The
    /// lowest is 1, which leaves room for a single message alone, and for no
    /// entry of a batch.
    #[must_use]
    pub fn max_depth(mut self, levels: usize) -> Self {
        self.max_depth = levels.clamp(1, HIGHEST_DEPTH);
        self
    }

    /// Sets how many entries a batch may have, whether they are valid or not.
    ///
    /// The default is 1000. With 0, only single messages are read.
    #[must_use]
    pub fn max_batch_entries(mut self, entries: usize) -> Self {
        self.max_batch_entries = entries;
        self
    }

    /// Reads a text with these limits, as any message type of this library.
    pub fn from_str<T: ReadMessage>(&self, text: &str) -> Result<T, Error> {
        read::from_str(self, text)
    }
}
