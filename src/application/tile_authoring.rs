//! Checked editor-only asset authoring. Domain contains no filesystem or UI.
use super::{EditorContext,ports::SceneRevision,Selection};
use crate::domain::{asset::AssetInfo,tile_authoring::{TileSet,TileMap,MAX_TEXT}};
use serde::{Serialize,de::DeserializeOwned};
pub const IMAGE_LIMIT:u64=16*1024*1024;
#[derive(Clone,Debug,PartialEq)]
pub struct Loaded<T>{pub id:String,pub url:String,pub raw:String,pub value:T}
pub fn exact(ctx:&EditorContext,id:&str,kind:&str,editor_only:bool)->Result<AssetInfo,String>{
    let all=ctx.assets_repo().scan()?;
    let mut found=all.iter().filter(|a|a.uuid==id);
    let a=found.next().ok_or("Asset identity missing")?;
    if found.next().is_some()||a.asset_type!=kind||a.is_dir||editor_only&&!a.editor_only{return Err("Ambiguous, invalid or non-editor asset".into())}
    Ok(a.clone())
}
pub fn load<T:DeserializeOwned>(ctx:&EditorContext,id:&str,kind:&str)->Result<Loaded<T>,String>{
    let a=exact(ctx,id,kind,true)?;
    let raw=String::from_utf8(ctx.assets_repo().read_resource_bytes(&a.url,MAX_TEXT)?).map_err(|e|e.to_string())?;
    let value=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    Ok(Loaded{id:a.uuid,url:a.url,raw,value})
}
pub fn checked<T>(ctx:&EditorContext,d:&Loaded<T>,kind:&str)->Result<(),String>{
    if ctx.asset_identity_busy(){return Err("Authoring unavailable during build/runtime".into())}
    let a=exact(ctx,&d.id,kind,true)?;
    if a.url!=d.url||String::from_utf8(ctx.assets_repo().read_resource_bytes(&a.url,MAX_TEXT)?).map_err(|e|e.to_string())?!=d.raw{return Err("Asset changed; reload before editing".into())}
    Ok(())
}
pub fn encode<T:Serialize>(v:&T)->Result<String,String>{
    let raw=serde_json::to_string(v).map_err(|e|e.to_string())?;
    if raw.len() as u64>MAX_TEXT{return Err("Authoring asset too large".into())}Ok(raw)
}
pub fn write<T:Serialize+Clone+PartialEq>(ctx:&mut EditorContext,d:&Loaded<T>,kind:&str,next:&T)->Result<Loaded<T>,String>{
    checked(ctx,d,kind)?;
    if &d.value==next{return Ok(d.clone())}
    let raw=encode(next)?;
    if !ctx.save_tile_authoring_asset(&d.url,&d.raw,raw.clone()){return Err("Checked history write rejected".into())}
    Ok(Loaded{id:d.id.clone(),url:d.url.clone(),raw,value:next.clone()})
}
pub fn create<T:Serialize+DeserializeOwned>(ctx:&mut EditorContext,stem:&str,kind:&str,v:&T)->Result<Loaded<T>,String>{
    if ctx.asset_identity_busy(){return Err("Authoring unavailable during build/runtime".into())}
    if stem.is_empty()||stem.len()>48||!stem.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'-'|'_')){return Err("Use a plain asset name".into())}
    let upper=stem.to_ascii_uppercase();
    if matches!(upper.as_str(),"CON"|"PRN"|"AUX"|"NUL")||["COM","LPT"].iter().any(|p|upper.strip_prefix(*p).is_some_and(|s|matches!(s,"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9"))){return Err("Reserved Windows name".into())}
    if !matches!(kind,"tileset"|"tilemap"|"advancedmesh"){return Err("Invalid authoring asset type".into())}
    let raw=encode(v)?;
    let all=ctx.assets_repo().scan()?;
    let mut folder=all.iter().filter(|a|a.url.eq_ignore_ascii_case("db://assets/Editor"));
    let url=match folder.next(){
        Some(a) if a.is_dir&&a.editor_only&&folder.next().is_none()=>a.url.clone(),
        Some(_)=>return Err("Editor destination is not unique editor-only folder".into()),
        None=>ctx.assets_repo().create_folder("db://assets","Editor")?,
    };
    let filename=format!("{stem}.{kind}");
    if all.iter().any(|a|a.url.eq_ignore_ascii_case(&format!("{url}/{filename}"))){return Err("Destination exists".into())}
    let path=ctx.assets_repo().create_file(&url,&filename,raw.as_bytes())?;
    let id=ctx.assets_repo().identity_for_url(&path)?;
    ctx.refresh_assets();ctx.selection.set(Selection::Asset(path));
    load(ctx,&id,kind)
}
pub fn texture(ctx:&EditorContext,id:&str)->Result<(AssetInfo,Vec<u8>,SceneRevision),String>{
    let a=exact(ctx,id,"texture",false)?;
    let bytes=ctx.assets_repo().read_resource_bytes(&a.url,IMAGE_LIMIT)?;
    let rev=SceneRevision::of_bytes(&bytes);
    Ok((a,bytes,rev))
}
pub fn check_source(ctx:&EditorContext,set:&Loaded<TileSet>,map:Option<&Loaded<TileMap>>,texture_rev:SceneRevision)->Result<(),String>{
    checked(ctx,set,"tileset")?;
    if let Some(d)=map{checked(ctx,d,"tilemap")?;if d.value.tileset_uuid!=set.id{return Err("Map TileSet changed".into())}}
    if texture(ctx,&set.value.texture_uuid)?.2!=texture_rev{return Err("Atlas image changed; reload".into())}Ok(())
}

/// Do not invalidate other saved maps when changing atlas indexing/terrain rules.
pub fn validate_set_dependents(ctx:&EditorContext,id:&str,next:&TileSet)->Result<(),String>{
    let maps:Vec<_>=ctx.assets_repo().scan()?.into_iter().filter(|a|a.asset_type=="tilemap"&&!a.is_dir&&a.editor_only).collect();
    if maps.len()>128{return Err("Too many map dependents for synchronous validation".into())}
    for a in maps{
        let d=load::<TileMap>(ctx,&a.uuid,"tilemap")?;
        if d.value.tileset_uuid==id{d.value.validate(next).map_err(|e|format!("{}: {e}",a.name))?;}
    }
    Ok(())
}
