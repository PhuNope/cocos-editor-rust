//! Search and safe Quick Open dispatch. Entries carry real message + args;
//! arbitrary search text is never interpreted as a command or path.
use serde_json::{Value as Json,json};
use crate::domain::asset::AssetInfo;
use super::{EditorContext,Selection,UiRequest,search::SearchQuery};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PaletteMode { Commands, QuickOpen }

#[derive(Clone,Debug)]
pub struct PaletteEntry {
    pub label: String,
    pub detail: String,
    pub kind: String,
    pub shortcut: Option<String>,
    pub message: String,
    pub args: Json,
    pub disabled: Option<String>,
}

impl PaletteEntry {
    // Identity includes the actual command and arguments, not row position.
    pub fn key(&self) -> String { json!([self.message,self.args]).to_string() }
}

/// Exact label, prefix, label contains, then context/path/type matches.
/// Ties are deterministic; type filters use the same syntax as Assets.
pub fn rank<'a>(entries:&'a [PaletteEntry],text:&str,limit:usize)->Vec<&'a PaletteEntry> {
    let query=SearchQuery::parse(text);
    let phrase=query.words.join(" ");
    let mut hits=entries.iter().filter_map(|e| {
        let label=e.label.to_lowercase();
        let kind=e.kind.to_lowercase();
        let haystack=format!("{label} {} {kind} {} {}",e.detail.to_lowercase(),
            e.message.to_lowercase(),e.shortcut.as_deref().unwrap_or("").to_lowercase());
        if !query.types.iter().all(|t|kind.contains(t.as_str())) ||
            !query.words.iter().all(|w|haystack.contains(w.as_str())) {return None;}
        let score=if phrase.is_empty() || label==phrase {0}
            else if label.starts_with(phrase.as_str()) {1}
            else if label.contains(phrase.as_str()) {2} else {3};
        Some((score,e))
    }).collect::<Vec<_>>();
    hits.sort_by(|(a,x),(b,y)|a.cmp(b).then_with(||x.label.to_lowercase().cmp(&y.label.to_lowercase()))
        .then_with(||x.detail.cmp(&y.detail)).then_with(||x.key().cmp(&y.key())));
    hits.into_iter().take(limit).map(|(_,e)|e).collect()
}

/// Opening a new authored document must never silently drop unsaved edits.
pub fn scene_switch_reason(ctx:&EditorContext)->Option<String> {
    if ctx.playing || ctx.runtime_reserved() || ctx.build_busy() || ctx.packages_busy() {
        Some("Stop Play/build/package operation first".into())
    } else if ctx.prefab_edit_url().is_some() {
        Some("Save and exit Prefab Edit first".into())
    } else if ctx.history.is_dirty() {
        Some("Save the current scene first".into())
    } else {None}
}

fn asset_reason(ctx:&EditorContext,a:&AssetInfo)->Option<String> {
    if ctx.playing || ctx.runtime_reserved() || ctx.build_busy() || ctx.packages_busy() {
        return Some("Stop Play/build/package operation first".into());
    }
    if a.asset_type=="scene" && ctx.scene_url.as_deref()==Some(a.url.as_str()) {
        return Some("Scene is already open".into());
    }
    if matches!(a.asset_type.as_str(),"scene"|"prefab") {scene_switch_reason(ctx)} else {None}
}

pub fn assets(ctx:&EditorContext)->Vec<PaletteEntry> {
    ctx.assets.iter().filter(|a|!a.is_dir).map(|a| PaletteEntry {
        label:a.name.clone(),detail:a.url.clone(),
        kind:match &a.sub_type {Some(t)=>format!("{} {t}",a.asset_type),None=>a.asset_type.clone()},
        shortcut:None,message:"quick-open-asset".into(),args:json!({"url":a.url,"uuid":a.uuid}),
        disabled:asset_reason(ctx,a)
    }).collect()
}

/// Re-check identity and state at dispatch. No prefab is instantiated by
/// Quick Open; scenes/prefabs open for edit, scripts open in the IDE,
/// other resources are selected in the existing Inspector.
pub fn open_asset(ctx:&mut EditorContext,args:&Json)->Result<(),String> {
    let url=args.get("url").and_then(Json::as_str).ok_or("Missing asset URL")?;
    let uuid=args.get("uuid").and_then(Json::as_str).ok_or("Missing asset UUID")?;
    // Explicit confirmation can afford a fresh bounded repository scan;
    // an item removed/renamed after rendering may no longer be in the cache.
    let current=ctx.assets_repo().scan().map_err(|e|format!("Cannot verify asset: {e}"))?;
    let mut matches=current.iter().filter(|a|a.uuid==uuid);
    let a=matches.next().filter(|a|a.url==url && !a.is_dir).cloned().ok_or("Asset moved or no longer exists")?;
    if matches.next().is_some() {return Err("Duplicate asset identity".into());}
    if let Some(reason)=asset_reason(ctx,&a) {return Err(reason);}
    match a.asset_type.as_str() {
        "scene"=>ctx.open_scene(&a.url),
        "prefab"=>ctx.enter_prefab_edit(&a.url),
        "script"=>ctx.open_in_ide(Some(&a.url)),
        _=>{
            ctx.selection.set(Selection::Asset(a.url));
            ctx.ui_requests.push(UiRequest::OpenPanel("inspector".into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(label:&str,detail:&str,kind:&str,message:&str)->PaletteEntry {
        PaletteEntry {label:label.into(),detail:detail.into(),kind:kind.into(),shortcut:None,
            message:message.into(),args:serde_json::Value::Null,disabled:None}
    }

    #[test]
    fn search_ranks_exact_prefix_then_contains_and_has_deterministic_ties() {
        let entries=vec![
            entry("Save Scene As","File","command","save-as"),
            entry("Autosave","Project","command","auto"),
            entry("Save","File","command","save"),
            entry("Save Scene","File","command","save-scene"),
        ];
        let result=rank(&entries,"save",100);
        assert_eq!(result.iter().map(|e|e.message.as_str()).collect::<Vec<_>>(),["save","save-scene","save-as","auto"]);
        let shuffled=entries.into_iter().rev().collect::<Vec<_>>();
        assert_eq!(rank(&shuffled,"save",100).iter().map(|e|e.message.as_str()).collect::<Vec<_>>(),["save","save-scene","save-as","auto"]);
    }

    #[test]
    fn quick_open_filters_by_type_and_path_and_never_invents_actions() {
        let entries=vec![
            entry("Hero.scene","db://assets/maps/Hero.scene","scene","a"),
            entry("Hero.prefab","db://assets/characters/Hero.prefab","prefab","b"),
            entry("Hero.scene","db://assets/characters/Hero.scene","scene","c"),
        ];
        assert_eq!(rank(&entries,"hero t:scene",100).len(),2);
        assert_eq!(rank(&entries,"hero characters t:scene",100)[0].message,"c");
        assert_eq!(rank(&entries,"t:prefab",100)[0].message,"b");
        assert!(rank(&entries,"hero t:unknown",100).is_empty());
        assert_eq!(rank(&entries,"hero",1).len(),1);
    }
}
