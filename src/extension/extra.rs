use serde_json::{Map, Value};

use super::allowed::is_allowed;
use super::{AllowedExtensions, Extension, is_reserved};
use crate::error::{Error, from_value, to_value};

/// The extra root fields of one message, each with its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra(Map<String, Value>);

impl Extra {
    pub(crate) fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub(crate) fn insert(&mut self, name: String, value: Value) {
        self.0.insert(name, value);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.0.iter()
    }

    /// Adds an extension, if its name is free.
    pub(crate) fn add<E: Extension>(&mut self, extension: E) -> Result<(), Error> {
        check_name::<E>()?;
        if self.contains(E::NAME) {
            return Err(Error::value(E::NAME, "is already in the message"));
        }
        self.insert(E::NAME.to_owned(), to_value(E::NAME, extension)?);
        Ok(())
    }

    /// Reads an extension as its own type, if it is there.
    pub(crate) fn get<E: Extension>(&self) -> Result<Option<E>, Error> {
        check_name::<E>()?;
        self.0
            .get(E::NAME)
            .map(|value| from_value(E::NAME, value))
            .transpose()
    }

    /// Refuses every field other than the allowed ones.
    pub(crate) fn deny_except<A: AllowedExtensions>(&self) -> Result<(), Error> {
        match self.0.keys().find(|name| !is_allowed::<A>(name)) {
            Some(name) => Err(Error::invalid_field(name, "is not an allowed extension")),
            None => Ok(()),
        }
    }
}

fn check_name<E: Extension>() -> Result<(), Error> {
    if is_reserved(E::NAME) {
        let detail = "belongs to the specification and cannot be an extension";
        return Err(Error::value(E::NAME, detail));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Serialize, serde::Deserialize)]
    struct Claim;

    impl Extension for Claim {
        const NAME: &'static str = "jsonrpc";
    }

    // No message of 2.0 has such an extra field, so this cannot be seen from
    // the outside.
    #[test]
    fn a_name_of_the_spec_is_not_allowed_even_if_claimed() {
        let mut extra = Extra::default();
        extra.insert("jsonrpc".to_owned(), "1.0".into());
        let error = extra.deny_except::<Claim>().unwrap_err();
        assert_eq!(error.field(), Some("jsonrpc"));
    }
}
