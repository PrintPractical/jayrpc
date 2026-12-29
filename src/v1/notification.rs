use serde::de::Deserialize;
use serde::ser::{Serialize, SerializeMap};
use serde_json::Value;

use super::fields::{self, ERROR, Fields, ID, METHOD, PARAMS, RESULT};
use super::impl_message;
use crate::envelope::{RootMessage, WriteMessage};
use crate::error::Error;
use crate::extension::Extra;

/// A call of a method that wants no answer, in JSON-RPC 1.0. Its id is null.
///
/// ```
/// use jayrpc::v1::Notification;
///
/// let notification = Notification::new("update", [1, 2, 3]);
/// let text = notification.to_json()?;
/// assert_eq!(text, r#"{"id":null,"method":"update","params":[1,2,3]}"#);
/// assert_eq!(Notification::from_str(&text)?, notification);
/// # Ok::<(), jayrpc::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    method: String,
    // The error is the one that `new` could not give.
    params: Result<Value, Error>,
    extra: Extra,
}

impl Notification {
    /// A notification with params of any type that serde can write as an array,
    /// such as a tuple or a `Vec`. Params that become null, such as `()`, become
    /// an empty array.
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

    /// The params, read as a type of your own. If there are none, `()` and
    /// `Option` accept them as well.
    pub fn params<'a, T: Deserialize<'a>>(&'a self) -> Result<T, Error> {
        fields::params_as(&self.params)
    }

    pub(super) fn from_fields(fields: Fields) -> Result<Self, Error> {
        fields::refuse(RESULT, &fields.result, "notification")?;
        fields::refuse(ERROR, &fields.error, "notification")?;
        let method = fields::read_method(fields.method)?;
        let id = fields::require(ID, fields.id)?;
        if !id.is_null() {
            return Err(Error::wrong_type(ID, "null", &id));
        }
        Ok(Notification {
            method,
            params: Ok(fields::read_params(fields.params)?),
            extra: fields.extra,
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
        map.serialize_entry(ID, &Value::Null)?;
        map.serialize_entry(METHOD, &self.method)?;
        if let Ok(params) = &self.params {
            map.serialize_entry(PARAMS, params)?;
        }
        Ok(())
    }
}

impl_message!(Notification);
