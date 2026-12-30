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
