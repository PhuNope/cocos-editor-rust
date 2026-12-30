//! A detached animation draft is admitted through one scene command.
use crate::domain::{animation::Animation,Scene,NodeId};
use super::{commands::{Command,CmdResult},EditorContext};
use std::any::Any;

pub struct EditAnimation {pub before:Animation,pub after:Animation}
impl Command for EditAnimation {
    fn label(&self)->String{"Edit Animation".into()}
    fn apply(&mut self,scene:&mut Scene)->CmdResult{
        if scene.animation!=self.before{return Err("Animation changed; reopen draft".into())}
        self.after.validate_targets(scene)?;
        scene.animation=self.after.clone();Ok(())
    }
    fn revert(&mut self,scene:&mut Scene){scene.animation=self.before.clone();}
    fn preflight_revert(&self,scene:&Scene)->CmdResult{if scene.animation==self.after{Ok(())}else{Err("Animation changed since command".into())}}
    fn check_editor_lock(&self,_:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        for t in self.before.clips.iter().chain(&self.after.clips).flat_map(|c|&c.tracks){if locked(t.target){return Err("Unlock animation target before editing".into());}}
        Ok(())
    }
    fn as_any(&self)->&dyn Any{self}
}
pub fn apply(ctx:&mut EditorContext,epoch:u64,base:&Animation,after:Animation)->Result<(),String>{
    if ctx.scene_document_epoch()!=epoch||ctx.prefab_edit_url().is_some()||ctx.asset_identity_busy()||&ctx.scene.animation!=base{return Err("Scene changed, prefab stage or runtime busy".into())}
    if &after==base{return Ok(())}
    after.validate_targets(&ctx.scene)?;
    if ctx.execute(Box::new(EditAnimation{before:base.clone(),after})){Ok(())}else{Err("Animation edit rejected".into())}
}

/// An explicit snapshot of one resource; retained only until a detached copy is admitted.
#[derive(Clone)]
pub struct ClipImport {
    pub source:crate::domain::animation_asset::ClipAsset,
    pub url:String,
    pub uuid:String,
    pub bytes:String,
    pub epoch:u64,
}
fn exact_clip(ctx:&EditorContext,url:&str,uuid:&str)->Result<crate::domain::asset::AssetInfo,String>{
    let rows=ctx.assets_repo().scan()?;
    let mut found=rows.into_iter().filter(|a|a.uuid==uuid);
    let a=found.next().filter(|a|a.url==url&&!a.is_dir&&!a.editor_only&&matches!(a.asset_type.as_str(),"animation"|"animation-clip")).ok_or("Clip asset missing, moved or not supported")?;
    if found.next().is_some(){return Err("Duplicate clip asset UUID".into())}
    if a.size>crate::domain::animation_asset::LIMIT{return Err("Clip source exceeds byte budget".into())}Ok(a)
}
pub fn load_clip(ctx:&EditorContext,url:&str,uuid:&str)->Result<ClipImport,String>{
    use crate::domain::animation_asset::{ClipAsset,LIMIT,parse_native};
    if ctx.prefab_edit_url().is_some()||ctx.asset_identity_busy(){return Err("Clip import requires idle scene stage".into())}
    let a=exact_clip(ctx,url,uuid)?;
    let bytes=ctx.assets_repo().read_dependency_text(url,LIMIT)?;
    let source=if a.asset_type=="animation-clip"{ClipAsset::parse(&bytes)?}else{parse_native(&bytes)?};
    Ok(ClipImport{source,url:url.into(),uuid:uuid.into(),bytes,epoch:ctx.scene_document_epoch()})
}
pub fn bind_clip(ctx:&EditorContext,review:&ClipImport,mapping:&std::collections::BTreeMap<NodeId,NodeId>,name:&str,draft:&Animation)->Result<Animation,String>{
    if review.epoch!=ctx.scene_document_epoch()||ctx.prefab_edit_url().is_some()||ctx.asset_identity_busy(){return Err("Scene stage changed or busy".into())}
    exact_clip(ctx,&review.url,&review.uuid)?;
    if ctx.assets_repo().read_dependency_text(&review.url,crate::domain::animation_asset::LIMIT)?!=review.bytes{return Err("Clip source changed; reload source preview".into())}
    if mapping.values().any(|&id|ctx.editor_node_locked(id)){return Err("Unlock selected clip target".into())}
    let clip=review.source.bind(&ctx.scene,mapping,name)?;
    let mut next=draft.clone();
    if next.clips.iter().any(|c|c.name==clip.name){return Err("Choose a distinct clip name".into())}
    if next.start.is_empty(){next.start=clip.name.clone();}
    next.clips.push(clip);next.validate_targets(&ctx.scene)?;Ok(next)
}
pub fn save_clip(ctx:&mut EditorContext,clip:&crate::domain::animation::Clip,stem:&str)->Result<String,String>{
    if ctx.asset_identity_busy()||ctx.prefab_edit_url().is_some(){return Err("Clip save unavailable while busy".into())}
    if stem.is_empty()||stem.len()>64||!stem.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'-')){return Err("Clip filename: use 1–64 ASCII letters, numbers, _ or -".into())}
    let asset=crate::domain::animation_asset::ClipAsset::capture(clip,&ctx.scene)?;
    if clip.tracks.iter().any(|t|ctx.editor_node_locked(t.target)){return Err("Unlock clip targets first".into())}
    let url=ctx.assets_repo().create_file("db://assets",&format!("{stem}.animclip"),asset.json()?.as_bytes())?;
    ctx.refresh_assets();Ok(url)
}
