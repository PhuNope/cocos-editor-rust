use super::EditorContext;
use crate::domain::{shader_graph::Graph,particles::Emitter,asset::uuid_for_url};
use serde::{Serialize,de::DeserializeOwned};
const LIMIT:u64=256*1024;
fn idle(ctx:&EditorContext)->Result<(),String>{if ctx.runtime_reserved()||ctx.playing||ctx.build_busy()||ctx.asset_identity_busy()||ctx.prefab_edit_url().is_some(){Err("Stop runtime/build and exit Prefab Stage".into())}else{Ok(())}}
fn stem(s:&str)->Result<&str,String>{if !s.is_empty()&&s.len()<=48&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-'){Ok(s)}else{Err("Use 1–48 letters, digits, underscore or dash".into())}}
pub fn load<T:DeserializeOwned>(ctx:&EditorContext,url:&str,kind:&str)->Result<T,String>{
    let all=ctx.assets_repo().scan()?;let a=all.iter().find(|a|a.url==url&&!a.is_dir&&a.asset_type==kind&&a.size<=LIMIT).ok_or("Missing or oversized asset")?;
    if all.iter().filter(|b|b.uuid==a.uuid).count()!=1{return Err("Ambiguous asset UUID".into())}
    serde_json::from_slice(&ctx.assets_repo().read_resource_bytes(url,LIMIT)?).map_err(|e|e.to_string())
}
fn save<T:Serialize>(ctx:&mut EditorContext,name:&str,ext:&str,value:&T)->Result<String,String>{
    idle(ctx)?;let bytes=serde_json::to_vec_pretty(value).map_err(|e|e.to_string())?;if bytes.len() as u64>LIMIT{return Err("Asset exceeds budget".into())}
    let url=ctx.assets_repo().create_file("db://assets",&format!("{}.{}",stem(name)?,ext),&bytes)?;ctx.refresh_assets();Ok(url)
}
pub fn save_graph(ctx:&mut EditorContext,name:&str,g:&Graph)->Result<String,String>{g.compile()?;save(ctx,name,"shadergraph",g)}
pub fn save_emitter(ctx:&mut EditorContext,name:&str,p:&Emitter)->Result<String,String>{p.validate()?;save(ctx,name,"particle",p)}
/// Publish a new set, not overwrite previous output. Any filesystem failure
/// is reported; a partially created new folder never replaces the last good set.
pub fn export(ctx:&mut EditorContext,name:&str,g:&Graph)->Result<String,String>{
    idle(ctx)?;let code=g.compile()?;let name=stem(name)?;
    let folder_name=format!("{name}_Generated");let folder_url=format!("db://assets/{folder_name}");
    let all=ctx.assets_repo().scan()?;
    if all.iter().any(|a|a.url==folder_url||a.url.starts_with(&(folder_url.clone()+"/"))){return Err("Output folder exists; choose a new version name (previous artifact preserved)".into())}
    let effect_uuid=uuid_for_url(&format!("{folder_url}/graph.effect#native-effect"));
    if all.iter().filter(|a|a.asset_type=="effect").any(|a|ctx.assets_repo().native_effect_id(&a.url).ok().as_deref()==Some(effect_uuid.as_str())){return Err("Native Effect UUID collision".into())}
    let meta=serde_json::json!({"ver":"1.7.1","importer":"effect","imported":true,"uuid":effect_uuid,"files":[],"subMetas":{},"userData":{}});
    let material=serde_json::json!({"__type__":"cc.Material","_name":name,"_effectAsset":{"__uuid__":effect_uuid,"__expectedType__":"cc.EffectAsset"},"_techIdx":0,"_props":[{"mainColor":{"__type__":"cc.Color","r":255,"g":255,"b":255,"a":255}}]});
    let material=serde_json::to_string_pretty(&material).map_err(|e|e.to_string())?;
    crate::domain::material::Material::parse(&material)?.with_effect(&code)?;
    let folder=ctx.assets_repo().create_folder("db://assets",&folder_name)?;
    let result=(||{
        ctx.assets_repo().create_file(&folder,"graph.effect.meta",meta.to_string().as_bytes())?;
        ctx.assets_repo().create_file(&folder,"graph.effect",code.as_bytes())?;
        ctx.assets_repo().create_file(&folder,"graph.mtl",material.as_bytes())
    })();ctx.refresh_assets();result
}
