//! Reading that refuses extensions, or all but the named ones.

use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;

use serde::de::Deserializer;
use serde::ser::{Serialize, Serializer};

use crate::envelope::RootMessage;
use crate::error::Error;
use crate::extension::AllowedExtensions;
use crate::limits::{ReadMessage, Reading, impl_reading};

/// A message that has no extra root fields other than the allowed extensions.
///
/// `Strict<Request>` allows none, `Strict<Request, Trace>` allows one
/// [`Extension`](crate::Extension), and `Strict<Request, (Trace, Auth)>`
/// several, up to eight. An allowed extension does not have to be there.
///
/// ```
/// use jayrpc::{Extension, Request, Strict};
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Serialize, Deserialize)]
/// struct Trace(u32);
///
/// impl Extension for Trace {
///     const NAME: &'static str = "trace";
/// }
///
/// let text = r#"{"jsonrpc":"2.0","id":1,"method":"add","trace":7}"#;
/// let request: Strict<Request, Trace> = Strict::from_str(text)?;
/// assert_eq!(request.method(), "add");
/// let request: Request = request.into_inner();
///
/// let error = Strict::<Request>::from_str(text).unwrap_err();
/// assert_eq!(error.field(), Some("trace"));
/// # Ok::<(), jayrpc::Error>(())
/// ```
///
/// It can be used like a reference to the message. To change the message, take
/// it out with [`into_inner`](Strict::into_inner).
pub struct Strict<M, A = ()> {
    message: M,
    allowed: PhantomData<fn() -> A>,
}

impl<M, A> Strict<M, A> {
    /// Gives back the normal message.
    pub fn into_inner(self) -> M {
        self.message
    }
}

impl<M, A> Deref for Strict<M, A> {
    type Target = M;

    fn deref(&self) -> &M {
        &self.message
    }
}

impl<M: ReadMessage + RootMessage, A: AllowedExtensions> ReadMessage for Strict<M, A> {
    type Version = M::Version;

    fn read<'de, D: Deserializer<'de>>(
        deserializer: D,
        reading: &Reading<'_>,
    ) -> Result<Result<Self, Error>, D::Error> {
        Ok(M::read(deserializer, reading)?.and_then(|message| {
            message.extra().deny_except::<A>()?;
            Ok(Strict {
                message,
                allowed: PhantomData,
            })
        }))
    }
}

impl_reading!([M: ReadMessage + RootMessage, A: AllowedExtensions] Strict<M, A>);

impl<M: Serialize, A> Serialize for Strict<M, A> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.message.serialize(serializer)
    }
}

// Derived, these would ask the same of the extensions as of the message.

impl<M: Clone, A> Clone for Strict<M, A> {
    fn clone(&self) -> Self {
        Strict {
            message: self.message.clone(),
            allowed: PhantomData,
        }
    }
}

impl<M: fmt::Debug, A> fmt::Debug for Strict<M, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Strict").field(&self.message).finish()
    }
}

impl<M: PartialEq, A> PartialEq for Strict<M, A> {
    fn eq(&self, other: &Self) -> bool {
        self.message == other.message
    }
}
