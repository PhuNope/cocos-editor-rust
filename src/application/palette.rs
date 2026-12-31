//! Search and safe Quick Open dispatch. Entries carry real message + args;
//! arbitrary search text is never interpreted as a command or path.
use serde_json::{Value as Json,json};
use crate::domain::asset::AssetInfo;
use super::{EditorContext,Selection,UiRequest,search::SearchQuery};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PaletteMode { Commands, QuickOpen, CreateNode, AddComponent }

#[derive(Clone,Debug)]
pub struct PaletteEntry {
    pub label: String,
    pub detail: String,
    pub kind: String,
    pub shortcut: Option<String>,
    pub message: String,
    pub args: Json,
    pub disabled: Option<String>,
    pub recent_rank: Option<usize>,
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
    hits.sort_by(|(a,x),(b,y)| {
        let recent=if query.is_empty() {x.recent_rank.unwrap_or(usize::MAX).cmp(&y.recent_rank.unwrap_or(usize::MAX))} else {std::cmp::Ordering::Equal};
        recent.then(a.cmp(b)).then_with(||x.label.to_lowercase().cmp(&y.label.to_lowercase()))
        .then_with(||x.detail.cmp(&y.detail)).then_with(||x.key().cmp(&y.key()))
    });
    hits.into_iter().take(limit).map(|(_,e)|e).collect()
}

/// Opening a new authored document must never silently drop unsaved edits.
pub fn scene_switch_reason(ctx:&EditorContext)->Option<String> {
    ctx.scene_document_switch_reason().map(str::to_owned)
}

fn asset_reason(ctx:&EditorContext,a:&AssetInfo)->Option<String> {
    if ctx.playing || ctx.runtime_reserved() || ctx.build_busy() || ctx.packages_busy() {
        return Some("Stop Play/build/package operation first".into());
    }
    if a.asset_type=="scene" && ctx.scene_url.as_deref()==Some(a.url.as_str()) {
        return Some("Scene is already open".into());
    }
    match a.asset_type.as_str() {
        "scene"=>ctx.scene_document_switch_reason().map(str::to_owned),
        "prefab"=>scene_switch_reason(ctx),
        _=>None,
    }
}

pub fn assets(ctx:&EditorContext)->Vec<PaletteEntry> {
    let migrated=ctx.assets_repo().identity_migrated();
    let recent:std::collections::BTreeMap<_,_>=ctx.recent_assets().iter().enumerate().filter_map(|(i,r)|super::filesystem::resolve_entry(r,&ctx.assets,migrated).map(|a|(&a.url,i))).collect();
    ctx.assets.iter().filter(|a|!a.is_dir).map(|a| PaletteEntry {
        label:a.name.clone(),detail:a.url.clone(),
        kind:match &a.sub_type {Some(t)=>format!("{} {t}",a.asset_type),None=>a.asset_type.clone()},
        shortcut:None,message:"quick-open-asset".into(),args:json!({"url":a.url,"uuid":a.uuid}),
        disabled:asset_reason(ctx,a),recent_rank:recent.get(&a.url).copied()
    }).collect()
}

/// Re-check identity and state at dispatch. No prefab is instantiated by
/// Quick Open; scenes/prefabs open for edit, scripts open in the built-in source workspace,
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
    let opened=match a.asset_type.as_str() {
        "scene"=>ctx.open_scene_document(&a.url),
        "prefab"=>ctx.enter_prefab_edit(&a.url),
        "script"=>ctx.open_in_ide(Some(&a.url)),
        "audio"=>{ctx.selection.set(Selection::Asset(a.url.clone()));ctx.ui_requests.push(UiRequest::OpenPanel("audio-mixer".into()));true},
        "shadergraph"|"particle"=>{ctx.selection.set(Selection::Asset(a.url.clone()));ctx.ui_requests.push(UiRequest::OpenPanel("rendering-authoring".into()));true},
        "uitheme"|"uilocale"=>{ctx.selection.set(Selection::Asset(a.url.clone()));ctx.ui_requests.push(UiRequest::OpenPanel("ui-authoring".into()));true},
        "animation"|"animation-clip"=>{ctx.selection.set(Selection::Asset(a.url.clone()));ctx.ui_requests.push(UiRequest::OpenPanel("animation".into()));true},
        _=>{
            ctx.selection.set(Selection::Asset(a.url.clone()));
            ctx.ui_requests.push(UiRequest::OpenPanel("inspector".into()));
            true
        }
    };
    if !opened {return Err("Asset could not be opened".into());}
    ctx.remember_asset(&a);
    Ok(())
}

fn edit_reason(ctx:&EditorContext)->Option<String> {
    (ctx.playing || ctx.runtime_reserved() || ctx.build_busy() || ctx.packages_busy())
        .then(||"Stop Play/build/package operation first".into())
}
fn stamp(ctx:&EditorContext)->Json {
    json!({"scene":ctx.scene_url,"prefab":ctx.prefab_edit_url(),"version":ctx.history.version(),"activation":ctx.scene_document_epoch(),"editorState":ctx.editor_node_state_revision()})
}
fn confirm_stamp(ctx:&EditorContext,args:&Json)->Result<(),String> {
    if let Some(reason)=edit_reason(ctx){return Err(reason);}
    if args.get("stamp")!=Some(&stamp(ctx)) {return Err("Scene changed; reopen creation palette".into());}
    Ok(())
}

pub fn node_templates(ctx:&EditorContext)->Vec<PaletteEntry> {
    let parent=ctx.insertion_parent();
    ctx.templates.iter().map(|t|PaletteEntry {
        label:t.menu.rsplit('/').next().unwrap_or(&t.menu).into(),
        detail:format!("Node/Create/{} · {}",t.menu,t.id),
        kind:"node".into(),shortcut:None,message:"palette-create-node".into(),
        args:json!({"template":t.id,"parent":parent.0,"stamp":stamp(ctx)}),
        disabled:edit_reason(ctx),recent_rank:None
    }).collect()
}
pub fn create_node(ctx:&mut EditorContext,args:&Json)->Result<(),String> {
    confirm_stamp(ctx,args)?;
    let parent=crate::domain::NodeId(args.get("parent").and_then(Json::as_u64).ok_or("Missing parent")?);
    if parent!=ctx.insertion_parent() || !ctx.scene.contains(parent){return Err("Insertion parent changed".into());}
    let template=args.get("template").and_then(Json::as_str).ok_or("Missing node template")?;
    if ctx.templates.get(template).is_none(){return Err("Node template no longer registered".into());}
    ctx.create_from_template(template,Some(parent)).ok_or("Create Node failed".into()).map(|_|())
}

fn component_reason(ctx:&EditorContext,type_id:&str)->Option<String> {
    if let Some(r)=edit_reason(ctx){return Some(r);}
    let Some(s)=ctx.schemas.get(type_id).filter(|s|!s.scriptable && !s.serializable && s.category!="hidden") else {
        return Some("Component is not available".into());
    };
    let nodes=ctx.selection.nodes();
    if nodes.is_empty(){return Some("Select one or more nodes".into());}
    let unique=nodes.iter().collect::<std::collections::BTreeSet<_>>();
    if unique.len()!=nodes.len(){return Some("Invalid duplicate selection".into());}
    for &id in nodes {
        if !ctx.editor_can_select(id){return Some("Selection is protected or filtered".into());}
        let Some(node)=ctx.scene.node(id).filter(|_|id!=ctx.scene.root || ctx.prefab_edit_url().is_some()) else {
            return Some("Select editable scene nodes, not the scene root".into());
        };
        if type_id==crate::domain::render_objects::TYPE
            && crate::domain::render_objects::features(node).count()>=crate::domain::render_objects::LIMIT {
            return Some(format!("{} has reached the Render Objects feature limit",node.name));
        }
        if s.disallow_multiple && node.component(type_id).is_some(){
            return Some(format!("{} already has {}",node.name,s.label()));
        }
        if s.requires.iter().any(|r|ctx.schemas.get(r).is_none()){
            return Some("Required component schema unavailable".into());
        }
    }
    None
}
pub fn components(ctx:&EditorContext)->Vec<PaletteEntry> {
    let nodes=ctx.selection.nodes().iter().map(|id|id.0).collect::<Vec<_>>();
    ctx.schemas.components().filter(|s|s.category!="hidden").map(|s|PaletteEntry {
        label:s.label(),detail:format!("{} · {}",s.category,s.id),
        kind:"component".into(),shortcut:None,message:"palette-add-component".into(),
        args:json!({"type":s.id,"nodes":nodes,"stamp":stamp(ctx)}),
        disabled:component_reason(ctx,&s.id),recent_rank:None
    }).collect()
}
pub fn add_component(ctx:&mut EditorContext,args:&Json)->Result<(),String> {
    use super::{commands::{AddComponent,Batch,Command},templates::NodeFactory};
    confirm_stamp(ctx,args)?;
    let selected=ctx.selection.nodes().to_vec();
    let expected=selected.iter().map(|id|id.0).collect::<Vec<_>>();
    if args.get("nodes")!=Some(&json!(expected)){return Err("Selection changed".into());}
    let type_id=args.get("type").and_then(Json::as_str).ok_or("Missing component type")?;
    if let Some(reason)=component_reason(ctx,type_id){return Err(reason);}
    let mut edits:Vec<Box<dyn Command>>=Vec::new();
    for id in selected {
        let node=ctx.scene.node(id).cloned().ok_or("Selected node disappeared")?;
        let factory=NodeFactory{schemas:&ctx.schemas};
        for component in factory.with_requirements(&mut ctx.scene,&node,type_id) {
            edits.push(Box::new(AddComponent{node:id,component}));
        }
    }
    if ctx.execute(Box::new(Batch::new(&format!("Add {type_id} to selection"),edits))){Ok(())}
    else {Err("Add Component failed; scene edits rolled back".into())}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(label:&str,detail:&str,kind:&str,message:&str)->PaletteEntry {
        PaletteEntry {label:label.into(),detail:detail.into(),kind:kind.into(),shortcut:None,
            message:message.into(),args:serde_json::Value::Null,disabled:None,recent_rank:None}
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
    fn recent_assets_lead_only_unfiltered_search() {
        let mut entries=vec![entry("Alpha","path","scene","a"),entry("Zeta","path","scene","z")];
        entries[1].recent_rank=Some(0);
        assert_eq!(rank(&entries,"",80)[0].message,"z");
        assert_eq!(rank(&entries,"t:scene",80)[0].message,"a");
        assert_eq!(rank(&entries,"alpha",80)[0].message,"a");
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
