//! Unity-style search queries: free words match names, `t:<type>` matches a component type
//! (Hierarchy) or an asset type (Assets), e.g. `enemy t:sprite` or `t:EnemyConfig`.

use crate::domain::Node;
use crate::domain::asset::AssetInfo;

#[derive(Debug, Default, PartialEq)]
pub struct SearchQuery {
    pub words: Vec<String>,
    pub types: Vec<String>,
}

impl SearchQuery {
    pub fn parse(q: &str) -> Self {
        let mut s = Self::default();
        for w in q.split_whitespace() {
            match w.strip_prefix("t:") {
                Some(t) if !t.is_empty() => s.types.push(t.to_lowercase()),
                _ => s.words.push(w.to_lowercase()),
            }
        }
        s
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.types.is_empty()
    }

    fn name_ok(&self, name: &str) -> bool {
        let n = name.to_lowercase();
        self.words.iter().all(|w| n.contains(w))
    }

    pub fn matches_node(&self, n: &Node) -> bool {
        self.name_ok(&n.name)
            && (self.types.is_empty()
                || self.types.iter().all(|t| n.components.iter().any(|c| c.type_id.to_lowercase().contains(t.as_str()))))
    }

    pub fn matches_asset(&self, a: &AssetInfo) -> bool {
        let ty = |t: &String| a.asset_type.to_lowercase().contains(t.as_str()) || a.sub_type.as_deref().is_some_and(|s| s.to_lowercase().contains(t.as_str()));
        self.name_ok(&format!("{} {} {}",a.name,a.url,a.uuid)) && self.types.iter().all(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_types_and_words() {
        let q = SearchQuery::parse("Enemy t:Sprite");
        assert_eq!(q.words, vec!["enemy"]);
        assert_eq!(q.types, vec!["sprite"]);
    }
}
