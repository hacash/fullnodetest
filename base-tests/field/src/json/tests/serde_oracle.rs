//! Independent serde_json implementation for differential tests.

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::Deserializer;
use serde_json::value::RawValue;
use sys::Ret;

pub fn quoted_decoded(s: &str) -> Ret<String> {
    let s = s.trim();
    if !(s.starts_with('"') && s.ends_with('"') && s.len() >= 2) {
        return errf!("json string must be quoted");
    }
    serde_json::from_str::<String>(s)
        .map_err(|e| sys::errc(sys::codes::INVALID_FORMAT, e.to_string()))
}

/// Collect raw slices of the top-level array elements in document order
/// (including duplicates).
pub fn split_array(s: &str) -> Ret<Vec<&str>> {
    let s = s.trim();
    if !(s.starts_with('[') && s.ends_with(']')) {
        return errf!("json root must be wrapped by '[' and ']'");
    }
    struct ItemsVisitor<'de> {
        items: Vec<&'de str>,
    }
    impl<'de> Visitor<'de> for ItemsVisitor<'de> {
        type Value = Vec<&'de str>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a json array")
        }
        fn visit_seq<A: SeqAccess<'de>>(mut self, mut access: A) -> Result<Self::Value, A::Error> {
            while let Some(raw) = access.next_element::<&RawValue>()? {
                self.items.push(raw.get());
            }
            Ok(self.items)
        }
    }
    let mut de = serde_json::Deserializer::from_str(s);
    let items = Deserializer::deserialize_seq(&mut de, ItemsVisitor { items: Vec::new() })
        .map_err(|e| sys::errc(sys::codes::INVALID_FORMAT, e.to_string()))?;
    de.end()
        .map_err(|e| sys::errc(sys::codes::INVALID_FORMAT, e.to_string()))?;
    Ok(items)
}

/// Collect top-level (key, raw value slice) pairs in document order,
/// keeping duplicate keys one by one (wire field names are unescaped ASCII).
pub fn split_object(s: &str) -> Ret<Vec<(&str, &str)>> {
    let s = s.trim();
    if !(s.starts_with('{') && s.ends_with('}')) {
        return errf!("json root must be wrapped by '{}' and '{}'", '{', '}');
    }
    struct PairsVisitor<'de> {
        pairs: Vec<(&'de str, &'de str)>,
    }
    impl<'de> Visitor<'de> for PairsVisitor<'de> {
        type Value = Vec<(&'de str, &'de str)>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a json object")
        }
        fn visit_map<A: MapAccess<'de>>(mut self, mut access: A) -> Result<Self::Value, A::Error> {
            while let Some(key) = access.next_key::<&str>()? {
                let raw: &RawValue = access.next_value()?;
                self.pairs.push((key, raw.get()));
            }
            Ok(self.pairs)
        }
    }
    let mut de = serde_json::Deserializer::from_str(s);
    let pairs = Deserializer::deserialize_map(&mut de, PairsVisitor { pairs: Vec::new() })
        .map_err(|e| sys::errc(sys::codes::INVALID_FORMAT, e.to_string()))?;
    de.end()
        .map_err(|e| sys::errc(sys::codes::INVALID_FORMAT, e.to_string()))?;
    Ok(pairs)
}
