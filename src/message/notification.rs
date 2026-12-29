use serde::de::Deserialize;
use serde::ser::{Serialize, SerializeMap};
use serde_json::Value;

use super::fields::{self, ERROR, ID, METHOD, PARAMS, RESULT};
use super::impl_message;
use crate::envelope::{Envelope, RootMessage, WriteMessage};
use crate::error::{Error, from_value};
use crate::extension::Extra;

/// A call of a method that wants no answer, and so has no id.
///
/// ```
/// use jayrpc::Notification;
///
/// let notification = Notification::new("update", [1, 2, 3]);
/// let text = notification.to_json()?;
/// assert_eq!(text, r#"{"jsonrpc":"2.0","method":"update","params":[1,2,3]}"#);
/// assert_eq!(Notification::from_str(&text)?, notification);
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    method: String,
    // The error is the one that `new` could not give.
    params: Result<Option<Value>, Error>,
    extra: Extra,
}

impl Notification {
    /// A notification with params of any type that serde can write as an array
    /// or an object, such as a tuple, a `Vec` or a struct. Params that become
    /// null, such as `()`, are left out.
    ///
    /// Params of any other type are an error, which comes when the notification
    /// is written, or its params are read.
    pub fn new(method: impl Into<String>, params: impl Serialize) -> Self {
        Notification {
            method: method.into(),
            params: fields::new_params(params),
            extra: Extra::default(),
        }
    }

    /// The name of the method.
    pub fn method(&self) -> &str {
        &self.method
    }

    /// The params, read as a type of your own. Missing params are read like
    /// null, so `()` and `Option` accept them.
    pub fn params<'a, T: Deserialize<'a>>(&'a self) -> Result<T, Error> {
        let params = self.params.as_ref().map_err(Clone::clone)?;
        from_value(PARAMS, params.as_ref().unwrap_or(&Value::Null))
    }

    pub(super) fn from_envelope(mut envelope: Envelope) -> Result<Self, Error> {
        fields::refuse(&envelope, &[ID, RESULT, ERROR], "notification")?;
        Ok(Notification {
            method: fields::take_method(&mut envelope)?,
            params: Ok(fields::take_params(&mut envelope)?),
            extra: envelope.into_extra(),
        })
    }
}

impl RootMessage for Notification {
    fn extra(&self) -> &Extra {
        &self.extra
    }

    fn extra_mut(&mut self) -> &mut Extra {
        &mut self.extra
    }
}

impl WriteMessage for Notification {
    fn check(&self) -> Result<(), Error> {
        self.params.as_ref().map(drop).map_err(Clone::clone)
    }

    fn write_fields<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        fields::write_version(map)?;
        map.serialize_entry(METHOD, &self.method)?;
        if let Ok(Some(params)) = &self.params {
            map.serialize_entry(PARAMS, params)?;
        }
        Ok(())
    }
}

impl_message!(Notification);
