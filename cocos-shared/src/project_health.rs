//! Shared structural project/engine health inspection. No launch, writes, Git,
//! dependency install or use of the engine's own code.
use std::{fs,io::Read,path::Path};
use serde::{Deserialize,Serialize};
#[derive(Clone,Debug,Eq,PartialEq,Serialize,Deserialize)]
pub struct Finding{pub level:String,pub area:String,pub message:String}
#[derive(Clone,Debug,Default,Serialize,Deserialize)]
pub struct Health{pub findings:Vec<Finding>,pub engine_version:Option<String>,pub managed_stage:bool}
impl Health{
    pub fn add(&mut self,level:&str,area:&str,message:impl Into<String>){self.findings.push(Finding{level:level.into(),area:area.into(),message:message.into()});}
    pub fn blocked(&self)->bool{self.findings.iter().any(|f|f.level=="error")}
}
fn regular(path:&Path,dir:bool)->bool{
    fs::symlink_metadata(path).ok().is_some_and(|m|{
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
        !m.file_type().is_symlink()&&(if dir{m.is_dir()}else{m.is_file()})
    })
}
fn bounded_json(path:&Path)->Result<serde_json::Value,String>{
    if !regular(path,false){return Err("not a regular file".into())}
    let mut bytes=vec![];fs::File::open(path).and_then(|f|f.take(1024*1024+1).read_to_end(&mut bytes)).map_err(|e|e.to_string())?;
    if bytes.len()>1024*1024{return Err("JSON exceeds 1 MiB".into())}
    serde_json::from_slice(&bytes).map_err(|e|e.to_string())
}
pub fn inspect(project:&Path,engine:Option<&Path>)->Health{
    let mut h=Health::default();
    if !regular(project,true)||!regular(&project.join("assets"),true){h.add("error","Project","Project or assets directory missing / linked");}
    let settings=project.join("settings");
    if settings.exists()&&!regular(&settings,true){h.add("error","Project","Settings directory is not plain");}
    let config=settings.join("project.json");
    if config.exists()&&regular(&settings,true){
        match bounded_json(&config){
            Ok(v) if v.is_object()=>{},
            Ok(_)=>h.add("error","Project","Project settings must be a JSON object"),
            Err(e)=>h.add("error","Project",format!("Invalid settings/project.json: {e}"))
        }
    }else if !config.exists(){h.add("warning","Project","No project settings file (defaults only)");}
    let Some(e)=engine else{h.add("error","Engine","Choose an explicit installed engine");return h;};
    if !regular(e,true){h.add("error","Engine","Assigned engine directory missing or linked");return h;}
    match bounded_json(&e.join("package.json")){
        Ok(v)=>{h.engine_version=v["version"].as_str().map(str::to_owned);if !h.engine_version.as_ref().is_some_and(|v|v.starts_with("3.8.")){h.add("warning","Engine","Engine version is not the qualified Cocos 3.8.x family; review compatibility");}},
        Err(err)=>h.add("warning","Engine",format!("Engine metadata unavailable: {err}"))
    }
    if !e.join("cocos").is_dir()&&!e.join("bin/.declarations/cc.d.ts").is_file(){h.add("error","Engine","No Cocos source tree or Creator declaration entry");}
    h.managed_stage=regular(&e.join("scripts/managed-game/stage.mjs"),false)&&regular(&e.join("docs/contracts/managed-game-stage-v1.md"),false);
    if !h.managed_stage{h.add("warning","Engine","Managed V2 producer/contract not present; ordinary Creator authoring only");}
    else if !e.join("node_modules").is_dir(){h.add("warning","Engine","Managed producer present but dependencies not detected (install explicitly on trusted engine)");}
    h
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn missing_project_and_engine_fail_closed(){
        let p=std::env::temp_dir().join(format!("gd17-missing-{}",std::process::id()));
        let h=inspect(&p,None);assert!(h.blocked());assert!(!h.managed_stage);assert!(h.findings.iter().any(|f|f.area=="Engine"));
    }
}
