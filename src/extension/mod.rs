//! The root fields of a message that the specification does not know.

use serde_json::{Map, Value};

/// The extra root fields of one message, each with its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Extra(Map<String, Value>);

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
}
