//! JSON objects whose entries keep their order

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{MapAccess, Visitor},
};
use std::{fmt, marker::PhantomData};

/// Named values that keep the order in which they were added or received
///
/// `serde_json` sorts object keys by default, and the order of a decision model's questions and
/// options is part of the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderedMap<V> {
    entries: Vec<(String, V)>,
}

impl<V> OrderedMap<V> {
    /// Create an empty map
    pub const fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Add a value, or replace the value of an existing name in its place
    pub fn insert<K: Into<String>>(&mut self, name: K, value: V) {
        let name = name.into();
        match self.entries.iter_mut().find(|(existing, _)| *existing == name) {
            Some((_, existing)) => *existing = value,
            None => self.entries.push((name, value)),
        }
    }

    /// Get the value of a name
    pub fn get(&self, name: &str) -> Option<&V> {
        self.iter().find_map(|(existing, value)| (existing == name).then_some(value))
    }

    /// Go through the names and values in order
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.entries.iter().map(|(name, value)| (name.as_str(), value))
    }

    /// Number of values
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map has no values
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Into<String>, V> FromIterator<(K, V)> for OrderedMap<V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        let mut map = Self::new();
        for (name, value) in entries {
            map.insert(name, value);
        }
        map
    }
}

impl<V> IntoIterator for OrderedMap<V> {
    type Item = (String, V);
    type IntoIter = std::vec::IntoIter<(String, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<V: Serialize> Serialize for OrderedMap<V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.iter())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for OrderedMap<V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<V>(PhantomData<V>);

        impl<'de, V: Deserialize<'de>> Visitor<'de> for Entries<V> {
            type Value = OrderedMap<V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut map = OrderedMap::new();
                while let Some((name, value)) = access.next_entry::<String, V>()? {
                    map.insert(name, value);
                }
                Ok(map)
            }
        }

        deserializer.deserialize_map(Entries(PhantomData))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_keep_their_order_through_json() {
        let json = r#"{"zebra":1,"apple":2,"mango":3}"#;
        let mut map: OrderedMap<u32> = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&map).unwrap(), json);

        map.insert("apple", 5);
        map.insert("berry", 4);
        assert_eq!(
            serde_json::to_string(&map).unwrap(),
            r#"{"zebra":1,"apple":5,"mango":3,"berry":4}"#
        );
        assert_eq!(map.get("berry"), Some(&4));
        assert_eq!(map.get("cherry"), None);
        assert_eq!(map.len(), 4);
        assert_eq!(map.into_iter().next(), Some(("zebra".to_string(), 1)));
    }
}
