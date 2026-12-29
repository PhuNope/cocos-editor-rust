//! Project-scoped recent assets. A history entry is not authority to open a
//! resource: migrated history resolves unique UUID, Quick Open still requires the exact current scanned URL + UUID.
use serde::{Deserialize,Serialize};
use serde_json::Value as Json;
use crate::domain::asset::AssetInfo;

pub const LIMIT:usize=20;
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecentAsset {pub uuid:String,pub url:String}

impl RecentAsset {
    pub(crate) fn valid(&self)->bool {
        !self.uuid.is_empty() && self.uuid.len()<=128 && self.url.len()<=2048
            && self.url.strip_prefix("db://assets/").is_some_and(|p|p.split('/').all(|s|
                !s.is_empty() && s!="." && s!=".." && !s.chars().any(|c|matches!(c,':'|'\\'|'\0'))))
    }
    pub fn matches(&self,a:&AssetInfo)->bool {self.uuid==a.uuid && self.url==a.url && !a.is_dir}
}
#[derive(Default)]
pub struct RecentAssets {entries:Vec<RecentAsset>}
impl RecentAssets {
    pub fn from_json(value:&Json)->Self {
        let mut result=Self::default();
        if let Some(items)=value.as_array() {
            for value in items.iter().take(LIMIT) {
                if let Ok(entry)=serde_json::from_value::<RecentAsset>(value.clone())
                    && entry.valid() && !result.entries.iter().any(|e|e.uuid==entry.uuid) {
                    result.entries.push(entry);
                }
            }
        }
        result
    }
    pub fn entries(&self)->&[RecentAsset]{&self.entries}
    pub fn json(&self)->Json{serde_json::to_value(&self.entries).unwrap_or_default()}
    pub fn remember(&mut self,entry:RecentAsset)->bool {
        if !entry.valid() || self.entries.first()==Some(&entry){return false;}
        self.entries.retain(|e|e.uuid!=entry.uuid);
        self.entries.insert(0,entry);
        self.entries.truncate(LIMIT);
        true
    }
    pub fn clear(&mut self){self.entries.clear();}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_is_newest_first_deduplicated_bounded_and_validated() {
        let mut r=RecentAssets::default();
        for i in 0..25 {
            assert!(r.remember(RecentAsset{uuid:i.to_string(),url:format!("db://assets/{i}.scene")}));
        }
        assert_eq!(r.entries().len(),LIMIT);
        let old=r.entries()[10].clone();
        assert!(r.remember(old.clone()));
        assert_eq!(r.entries()[0],old);
        assert!(!r.remember(old));
        assert!(!r.remember(RecentAsset{uuid:"bad".into(),url:"db://assets/../private".into()}));
        assert_eq!(RecentAssets::from_json(&r.json()).entries(),r.entries());
    }
}
