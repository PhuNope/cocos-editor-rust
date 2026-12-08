//! Editor-only labels for stable 2D collision category bits. Not Node
//! Layers, collision masks, or a runtime group registry.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BTreeMap<u8, String>", into = "BTreeMap<u8, String>")]
pub struct CollisionGroupNames {
    names: BTreeMap<u8, String>,
}
impl From<CollisionGroupNames> for BTreeMap<u8, String> {
    fn from(value: CollisionGroupNames) -> Self { value.names }
}
impl TryFrom<BTreeMap<u8, String>> for CollisionGroupNames {
    type Error = String;
    fn try_from(names: BTreeMap<u8, String>) -> Result<Self, String> {
        let mut result = Self::default();
        for (bit, name) in names {
            result.rename(usize::from(bit), Some(&name))?;
        }
        Ok(result)
    }
}

impl CollisionGroupNames {
    pub fn is_empty(&self) -> bool { self.names.is_empty() }

    pub fn custom_name(&self, bit: usize) -> Option<&str> {
        if bit >= 32 { return None; }
        self.names.get(&(bit as u8)).map(String::as_str)
    }

    pub fn label(&self, bit: usize) -> String {
        if bit >= 32 { return format!("Invalid bit {bit}"); }
        self.custom_name(bit).map(str::to_owned).unwrap_or_else(|| {
            if bit == 0 { "Default".into() } else { format!("Group {bit}") }
        })
    }

    /// None removes the custom label only. No category allocation or
    /// remapping is implied. Names are trimmed, bounded and unique among
    /// custom names (case-insensitive); UI always retains the bit ID.
    pub fn rename(&mut self, bit: usize, name: Option<&str>) -> Result<(), String> {
        if bit >= 32 { return Err("Invalid collision group bit".into()); }
        let bit = bit as u8;
        let Some(name) = name else {
            self.names.remove(&bit);
            return Ok(());
        };
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 48 || name.chars().any(char::is_control) {
            return Err("Collision group name must contain 1..48 characters without control characters".into());
        }
        let folded = name.to_lowercase();
        if self.names.iter().any(|(&other, existing)| other != bit && existing.to_lowercase() == folded) {
            return Err("A collision group already uses this custom name".into());
        }
        self.names.insert(bit, name.to_owned());
        Ok(())
    }
}

/// Signed and unsigned 32-bit representations identify the same category.
/// Reject arbitrary masks, zero and out-of-range values without coercion.
pub fn collision_group_bit(value: i64) -> Option<usize> {
    if !(-2147483648..=4294967295).contains(&value) { return None; }
    let category = value as u32;
    category.is_power_of_two().then(|| category.trailing_zeros() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rename_and_clear_preserve_bit_identity_and_sparse_metadata() {
        let mut names = CollisionGroupNames::default();
        assert_eq!(names.label(0), "Default");
        assert_eq!(names.label(31), "Group 31");
        names.rename(31, Some("  Enemy  ")).unwrap();
        names.rename(1, Some("Player")).unwrap();
        assert_eq!(names.label(31), "Enemy");
        assert_eq!(serde_json::to_value(&names).unwrap(), json!({"1":"Player","31":"Enemy"}));
        let decoded: CollisionGroupNames = serde_json::from_value(json!({"1":"Player","31":"Enemy"})).unwrap();
        assert_eq!(decoded, names);
        names.rename(31, None).unwrap();
        assert_eq!(names.label(31), "Group 31");
        assert_eq!(names.label(1), "Player");
    }

    #[test]
    fn invalid_edits_and_imports_do_not_publish_ambiguous_custom_names() {
        let mut names = CollisionGroupNames::default();
        names.rename(1, Some("Player")).unwrap();
        let original = names.clone();
        for bad in ["", "  ", "pLaYeR", "bad\nname"] {
            assert!(names.rename(2, Some(bad)).is_err(), "{bad:?}");
        }
        assert!(names.rename(2, Some(&"x".repeat(49))).is_err());
        assert!(names.rename(32, None).is_err());
        assert_eq!(names, original);
        for bad in [json!({"32":"Invalid"}), json!({"1":"A","2":"a"}), json!({"1":""})] {
            assert!(serde_json::from_value::<CollisionGroupNames>(bad).is_err());
        }
        names.rename(1, Some("PLAYER")).unwrap();
        assert_eq!(names.label(1), "PLAYER");
    }

    #[test]
    fn signed_high_bit_and_unsigned_category_are_same_group() {
        assert_eq!(collision_group_bit(1), Some(0));
        assert_eq!(collision_group_bit(-2147483648), Some(31));
        assert_eq!(collision_group_bit(2147483648), Some(31));
        for value in [0, 3, -1, 4294967296, -2147483649] {
            assert_eq!(collision_group_bit(value), None);
        }
    }
}
