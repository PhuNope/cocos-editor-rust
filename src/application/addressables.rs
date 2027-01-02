//! Addressable metadata authoring over the existing BundleReport.
use crate::domain::content_addressables::planner::{Settings,Entry,AddressRule};
use super::asset_bundles::{BundleReport,BundleConfig};
use std::collections::{BTreeMap,BTreeSet};
pub fn names(cfg:&BundleConfig)->BTreeSet<String>{
    std::iter::once("main".to_owned()).chain(cfg.bundles.iter().map(|b|b.id.clone())).collect()
}
pub fn is_script(a:&super::asset_bundles::BundleAsset)->bool{super::export_presets::script_asset(a)}
pub fn validate_settings(cfg:&BundleConfig,doc:&Settings,report:&BundleReport)->Result<(),String>{
    doc.validate(&names(cfg))?;
    let assets:BTreeMap<_,_>=report.assets.iter().filter(|a|a.bundle!="editor-only"&&!is_script(a)).map(|a|(a.uuid.as_str(),a)).collect();
    for e in &doc.entries{
        if assets.get(e.uuid.as_str()).is_none_or(|a|a.kind!=e.kind){return Err(format!("AB1 addressable UUID/type stale: {}",e.uuid))}
    }Ok(())
}
/// Explicit collect returns a detached candidate. It never rewrites the
/// address of a previously collected UUID (including a moved source asset).
pub fn collect(cfg:&BundleConfig,doc:&Settings,report:&BundleReport)->Result<Settings,String>{
    validate_settings(cfg,doc,report)?;
    let mut next=doc.clone();let mut seen:BTreeSet<_>=doc.entries.iter().map(|e|e.uuid.clone()).collect();
    for c in &doc.collectors{
        for a in report.assets.iter().filter(|a|a.bundle==c.bundle_id&&!is_script(a)&&(c.kinds.is_empty()||c.kinds.contains(&a.kind))) {
            if !seen.insert(a.uuid.clone()){continue}
            let address=match c.address_rule{
                AddressRule::None=>None,AddressRule::Uuid=>Some(format!("asset/{}",a.uuid)),
                AddressRule::RelativePath=>Some(a.url.strip_prefix("db://assets/").ok_or("AB1 missing asset-relative path")?.to_owned()),
            };
            next.entries.push(Entry{uuid:a.uuid.clone(),kind:a.kind.clone(),address,labels:c.labels.clone()});
        }
    }
    next.entries.sort_by(|a,b|a.uuid.cmp(&b.uuid));
    validate_settings(cfg,&next,report)?;Ok(next)
}
