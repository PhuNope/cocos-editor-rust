//! Explicit read-only project audit. Uses existing typed dependency and scene
//! recovery inventory; does not auto-repair or change authored files.
use super::{EditorContext,filesystem::{source_references,SourceRef},console::LogLevel};
use cocos_shared::project_health::{Health,Finding};
use serde::Serialize;
#[derive(Clone,Debug,Serialize)]
pub struct Item{pub level:String,pub area:String,pub message:String,pub url:Option<String>,pub panel:Option<String>}
#[derive(Clone,Debug,Serialize)]
pub struct Report{pub version:u32,pub structural:Health,pub assets:usize,pub dependency_sources:usize,pub items:Vec<Item>,pub omitted:usize}
impl Report{
    fn add(&mut self,level:&str,area:&str,message:impl Into<String>,url:Option<String>,panel:Option<&str>){
        if self.items.len()>=512{self.omitted+=1;return}
        self.items.push(Item{level:level.into(),area:area.into(),message:message.into().chars().take(2048).collect(),url,panel:panel.map(str::to_owned)});
    }
}
pub fn audit(ctx:&EditorContext)->Result<Report,String>{
    let root=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
    let structural=cocos_shared::project_health::inspect(&root,ctx.engine_info.path.as_deref());
    let mut r=Report{version:1,structural,assets:0,dependency_sources:0,items:vec![],omitted:0};
    for Finding{level,area,message} in r.structural.findings.clone(){r.add(&level,&area,message,None,Some("project-settings"));}
    let entries=ctx.assets_repo().scan()?;
    r.assets=entries.iter().filter(|a|!a.is_dir).count();
    match ctx.assets_repo().identity_report(){
        Ok(info)=>{
            use crate::domain::asset_identity::IdentityStatus;
            if !info.migrated{r.add("info","Asset Identity","Legacy URL-derived IDs: migrate explicitly before relying on moves",None,Some("asset-identity"));}
            for row in info.rows.into_iter().filter(|row|matches!(row.status,IdentityStatus::Missing|IdentityStatus::Collision)){
                r.add("error","Asset Identity",format!("{:?}: {}",row.status,row.uuid),Some(row.url),Some("asset-identity"));
            }
        }
        Err(e)=>r.add("warning","Asset Identity",e,None,Some("asset-identity"))
    }
    match ctx.export_bundle_config().and_then(|cfg|super::asset_bundles::build_report(ctx.assets_repo(),&cfg)){
        Ok(a)=>{r.dependency_sources=a.parsed_sources;for issue in a.issues{let url=issue.owner.starts_with("db://assets/").then_some(issue.owner.clone());r.add(if matches!(issue.kind.as_str(),"missing-reference"|"runtime-to-editor"|"ambiguous-reference"|"truncated-reference"){"error"}else{"warning"},"Dependencies",format!("{}: {}",issue.kind,issue.detail),url,Some("asset-bundles"));}}
        Err(e)=>r.add("error","Dependency audit",e,None,Some("asset-bundles"))
    }
    if let Some(id)=&ctx.profile.project.game_start_scene{
        if entries.iter().filter(|a|a.uuid==*id&&a.asset_type=="scene"&&!a.editor_only&&!a.is_dir).count()!=1{r.add("error","Startup Scene","Missing or ambiguous saved F5 scene UUID",None,Some("project-settings"));}
    }else{r.add("warning","Startup Scene","F5 startup scene not configured",None,Some("project-settings"));}
    for d in ctx.scene_document_info(){
        if d.disk_state.conflict(){r.add("error","Scene Safety",format!("External change: {} ({:?})",d.name,d.disk_state),d.url.clone(),Some("scene-safety"));}
        if d.dirty{r.add("warning","Scene Safety",format!("Unsaved document: {}",d.name),d.url.clone(),Some("scene-documents"));}
    }
    match ctx.list_scene_recovery(){
        Ok(list)=>{for e in list.records{r.add("warning","Recovery",format!("Recovery snapshot available: {} ({})",e.scene_name,e.captured_ms),e.source_url,Some("scene-safety"))}for w in list.warnings{r.add("warning","Recovery",w,None,Some("scene-safety"));}},
        Err(e)=>r.add("warning","Recovery",e,None,Some("scene-safety"))
    }
    // Active unsaved graph is inspected separately from the saved-file audit.
    if let Err(e)=crate::domain::semantic::managed_authoring::reject_scene(&ctx.scene){r.add("error","Runtime hydration",e,ctx.scene_url.clone(),Some("inspector"));}
    for node in ctx.scene.nodes(){for c in &node.components{if ctx.schemas.get(&c.type_id).is_none(){r.add("warning","Schema",format!("{}: missing component schema {}",node.name,c.type_id),ctx.scene_url.clone(),Some("inspector"));}}}
    if let Ok(refs)=serde_json::to_string(&ctx.scene).map_err(|e|e.to_string()).and_then(|s|source_references("scene",&s)){
        let set:std::collections::BTreeSet<_>=refs.into_iter().collect();
        for reference in set{if let SourceRef::Asset(id)=reference&&entries.iter().filter(|a|a.uuid==id&&!a.editor_only).count()!=1{r.add("error","Active graph",format!("Missing/ambiguous asset UUID {id}"),ctx.scene_url.clone(),Some("assets"));}}
    }
    if let Some(result)=&ctx.package_status{match result{
        Ok(p) if p.manifest&&!p.installed_directory=>r.add("warning","Packages","Manifest present; installed dependencies unavailable",None,Some("build")),
        Err(e)=>r.add("warning","Packages",e.clone(),None,Some("build")),
        _=>{}
    }}
    if let Some(build)=&ctx.last_build{match build{Ok(b)=>{r.add("info","Build",format!("Last build: {} ms, {}",b.millis,b.out_dir.display()),None,Some("build"));for w in &b.warnings{r.add("warning","Build",w.clone(),None,Some("build"));}},Err(e)=>r.add("error","Build",e.clone(),None,Some("build"))}}
    for e in ctx.console.entries().iter().rev().filter(|e|matches!(e.level,LogLevel::Warn|LogLevel::Error)).take(32){r.add(e.level.as_str(),"Recent console",format!("{} · {}",e.source,e.text),None,Some("console"));}
    Ok(r)
}
