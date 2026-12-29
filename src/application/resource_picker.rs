//! Detached typed reference picker. Source creation is explicit and exclusive;
//! undo rebinds the reference without deleting the newly-created asset.
use crate::domain::{NodeId,ComponentId,PropertySchema,Value,ValueKind,asset::AssetInfo,scriptable::ScriptableAsset,renderer_asset::RendererAsset};
use super::{EditorContext,Selection,inspector_properties::{PropertySnapshot,component_snapshot,apply_component,EditMode},render_features::AssignRendererAsset};
use serde_json::json;

#[derive(Clone,Debug,PartialEq)]
pub enum ResourceRequest{
    Component{nodes:Vec<NodeId>,type_id:String,nth:usize,property:String},
    Scriptable{url:String,property:String},
    CameraRenderer{owner:NodeId,camera:ComponentId}
}
#[derive(Clone,Debug,PartialEq)]
enum Binding{
    Component{snapshot:PropertySnapshot,prop:PropertySchema},
    Scriptable{uuid:String,url:String,raw:String,prop:PropertySchema},
    Renderer{owner:NodeId,camera:ComponentId,current:Option<Value>}
}
#[derive(Clone,Debug,PartialEq)]
pub struct ResourceSlot{
    pub request:ResourceRequest,pub wanted:Option<String>,pub first:Option<String>,pub mixed:bool,
    binding:Binding,epoch:u64,version:u64,selection:Selection
}
#[derive(Clone,Debug)]
pub enum ResourceAction{
    Assign{uuid:String,url:String},Clear,
    CreateScriptable{folder:String,stem:String,class:String},
    CreateMaterial{folder:String,stem:String,effect_uuid:String,effect_url:String},
    CreateRenderer{folder:String,stem:String},
    Duplicate{uuid:String,url:String,folder:String,stem:String},
    MakeUnique{folder:String,stem:String}
}
#[derive(Debug)]
pub struct ResourceResult{pub changed:bool,pub created:Option<String>}
fn asset_value(v:&Value)->Result<Option<String>,String>{if let Value::Asset(id)=v{Ok(id.clone())}else{Err("Reference is not a typed Asset value".into())}}
fn valid_asset(a:&AssetInfo,wanted:Option<&str>)->bool{!a.is_dir&&!a.editor_only&&a.matches(wanted)}
fn exact<'a>(assets:&'a [AssetInfo],uuid:&str,url:&str,wanted:Option<&str>)->Result<&'a AssetInfo,String>{
    let mut m=assets.iter().filter(|a|a.uuid==uuid);let a=m.next().filter(|a|a.url==url&&valid_asset(a,wanted)).ok_or("Asset missing, moved, editor-only or wrong type")?;
    if m.next().is_some(){return Err("Ambiguous asset UUID".into())}Ok(a)
}
/// Validate ordinary drawer assignment against its scanned URL and a fresh
/// inventory. An external move requires reopening/refreshing the picker.
pub fn check_asset_assignment(ctx:&EditorContext,id:&str,wanted:Option<&str>)->Result<(),String>{
    if ctx.asset_identity_busy(){return Err("Resource edit unavailable while busy".into())}
    let expected=ctx.assets.iter().find(|a|a.uuid==id).ok_or("Asset not in current inventory")?;
    exact(&ctx.assets,id,&expected.url,wanted)?;
    exact(&ctx.assets_repo().scan()?,id,&expected.url,wanted)?;
    Ok(())
}
pub fn candidates(assets:&[AssetInfo],wanted:Option<&str>,query:&str)->Vec<AssetInfo>{
    let q=super::search::SearchQuery::parse(query);
    let mut counts=std::collections::BTreeMap::<&str,usize>::new();for a in assets{*counts.entry(a.uuid.as_str()).or_default()+=1;}
    let mut out:Vec<_>=assets.iter().filter(|a|valid_asset(a,wanted)&&counts.get(a.uuid.as_str())==Some(&1)&&q.matches_asset(a)).cloned().collect();
    out.sort_by(|a,b|a.url.cmp(&b.url));out
}
fn check_prop(p:&PropertySchema)->Result<(),String>{if p.kind!=ValueKind::Asset||p.hidden||p.readonly{Err("Resource field unavailable or read-only".into())}else{Ok(())}}
impl ResourceSlot{
    pub fn capture(ctx:&EditorContext,request:ResourceRequest)->Result<Self,String>{
        if ctx.asset_identity_busy(){return Err("Resource edit unavailable while busy".into())}
        let (binding,wanted,first,mixed)=match &request{
            ResourceRequest::Component{nodes,type_id,nth,property}=>{
                let s=ctx.schemas.get(type_id).ok_or("Missing component schema")?;
                let p=s.property(property).ok_or("Missing property")?.clone();check_prop(&p)?;
                let snapshot=component_snapshot(ctx,nodes,s,*nth,&p)?;
                let first=asset_value(&snapshot.first)?;let mixed=snapshot.mixed;
                (Binding::Component{snapshot,prop:p.clone()},p.asset_type,first,mixed)
            }
            ResourceRequest::Scriptable{url,property}=>{
                let assets=ctx.assets_repo().scan()?;
                let a=assets.iter().find(|a|a.url==*url&&a.asset_type=="scriptable"&&!a.is_dir).ok_or("Data asset missing")?;
                let raw=ctx.assets_repo().read_dependency_text(url,512*1024)?;
                let doc=ScriptableAsset::from_json(&raw)?;
                let s=ctx.schemas.get(&doc.type_id).filter(|s|s.scriptable).ok_or("Missing ScriptableObject schema")?;
                let p=s.property(property).ok_or("Missing property")?.clone();check_prop(&p)?;
                if p.visible_if.as_ref().is_some_and(|c|!c.holds(doc.get(Some(s),&c.property).as_ref())){return Err("Property is not visible".into())}
                let first=asset_value(&doc.get(Some(s),property).ok_or("Missing resource value")?)?;
                (Binding::Scriptable{uuid:a.uuid.clone(),url:url.clone(),raw,prop:p.clone()},p.asset_type,first,false)
            }
            ResourceRequest::CameraRenderer{owner,camera}=>{
                let c=ctx.scene.node(*owner).filter(|_|ctx.editor_can_select(*owner)).and_then(|n|n.component_by_id(*camera)).filter(|c|c.type_id=="cc.Camera").ok_or("Camera unavailable")?;
                let current=c.get(crate::domain::renderer_asset::PROPERTY).cloned();
                let first=match &current{Some(v)=>asset_value(v)?,None=>None};
                (Binding::Renderer{owner:*owner,camera:*camera,current},Some("renderer".into()),first,false)
            }
        };
        Ok(Self{request,wanted,first,mixed,binding,epoch:ctx.scene_document_epoch(),version:ctx.history.version(),selection:ctx.selection.current().clone()})
    }
    fn confirm(&self,ctx:&EditorContext)->Result<(),String>{
        if ctx.asset_identity_busy()||ctx.scene_document_epoch()!=self.epoch||ctx.history.version()!=self.version||*ctx.selection.current()!=self.selection||Self::capture(ctx,self.request.clone())?!=*self{return Err("Resource slot changed; reopen picker".into())}Ok(())
    }
    fn assign(&self,ctx:&mut EditorContext,selected:Option<String>)->Result<bool,String>{
        if !self.mixed&&self.first==selected{return Ok(false)}
        match &self.binding{
            Binding::Component{snapshot,prop}=>apply_component(ctx,snapshot,prop,Value::Asset(selected),EditMode::Replace,None),
            Binding::Scriptable{url,raw,prop,..}=>{
                let mut doc=ScriptableAsset::from_json(raw)?;doc.props.insert(prop.name.clone(),Value::Asset(selected));
                if ctx.save_renderer_asset(url,raw,doc.to_json()){Ok(true)}else{Err("Data asset changed; reference was not written".into())}
            },
            Binding::Renderer{owner,camera,..}=>{
                if ctx.execute(Box::new(AssignRendererAsset::new(*owner,*camera,selected))){Ok(true)}else{Err("Renderer reference rejected".into())}
            }
        }
    }
    pub fn apply(&self,ctx:&mut EditorContext,action:ResourceAction)->Result<ResourceResult,String>{
        self.confirm(ctx)?;
        let all=ctx.assets_repo().scan()?;
        let mut created=None;
        let mut expected_url=None;
        let selected=match action{
            ResourceAction::Clear=>None,
            ResourceAction::Assign{uuid,url}=>{exact(&all,&uuid,&url,self.wanted.as_deref())?;expected_url=Some(url);Some(uuid)}
            ResourceAction::CreateScriptable{folder,stem,class}=>{
                let schema=ctx.schemas.get(&class).filter(|s|s.scriptable).ok_or("Unknown ScriptableObject class")?;
                let type_key=format!("so:{class}");
                if self.wanted.as_ref().is_some_and(|s|s!="scriptable"&&s!=&type_key){return Err("Wrong ScriptableObject type".into())}
                let bytes=ScriptableAsset::new(schema).to_json().into_bytes();
                Some(create(ctx,&all,&folder,&stem,"asset",&bytes,&mut created)?)
            }
            ResourceAction::CreateMaterial{folder,stem,effect_uuid,effect_url}=>{
                if self.wanted.as_deref().is_some_and(|w|w!="material"){return Err("Wrong resource type".into())}
                let effect=exact(&all,&effect_uuid,&effect_url,Some("effect"))?;
                let native=ctx.assets_repo().native_effect_id(&effect.url)?;
                if all.iter().filter(|a|a.asset_type=="effect"&&ctx.assets_repo().native_effect_id(&a.url).ok().as_deref()==Some(native.as_str())).count()!=1{return Err("Ambiguous native Effect UUID".into())}
                let raw=json!({"__type__":"cc.Material","_effectAsset":{"__uuid__":native},"_techIdx":0,"_props":[{"mainColor":{"__type__":"cc.Color","r":255,"g":255,"b":255,"a":255}}]});
                let text=serde_json::to_string_pretty(&raw).map_err(|e|e.to_string())?;
                crate::domain::material::Material::parse(&text)?;
                Some(create(ctx,&all,&folder,&stem,"mtl",text.as_bytes(),&mut created)?)
            }
            ResourceAction::CreateRenderer{folder,stem}=>{
                let Binding::Renderer{owner,..}=&self.binding else{return Err("Renderer creation requires Camera inline stack".into())};
                let text=RendererAsset::from_camera(ctx.scene.node(*owner).ok_or("Camera missing")?).encode()?;
                Some(create(ctx,&all,&folder,&stem,"renderer",text.as_bytes(),&mut created)?)
            }
            ResourceAction::Duplicate{uuid,url,folder,stem}=>{
                let a=exact(&all,&uuid,&url,self.wanted.as_deref())?;
                let (ext,bytes)=copy_resource(ctx,a)?;
                Some(create(ctx,&all,&folder,&stem,&ext,&bytes,&mut created)?)
            }
            ResourceAction::MakeUnique{folder,stem}=>{
                if self.mixed||matches!(&self.request,ResourceRequest::Component{nodes,..} if nodes.len()!=1){return Err("Make Unique requires one non-mixed target".into())}
                let id=self.first.as_deref().ok_or("No current resource to copy")?;
                let a=all.iter().find(|a|a.uuid==id).ok_or("Current resource missing")?;
                let a=exact(&all,id,&a.url,self.wanted.as_deref())?;
                let (ext,bytes)=copy_resource(ctx,a)?;
                Some(create(ctx,&all,&folder,&stem,&ext,&bytes,&mut created)?)
            }
        };
        // Asset creation is independent of scene history. Keep it if the
        // reference has become stale, and explain the orphan file explicitly.
        let outcome=(||{
            ctx.refresh_assets();self.confirm(ctx)?;
            if let Some(id)=&selected{
                let current=ctx.assets_repo().scan()?;
                let a=current.iter().find(|a|a.uuid==*id).ok_or("Created/selected asset missing")?;
                exact(&current,id,&a.url,self.wanted.as_deref())?;
                if created.as_ref().or(expected_url.as_ref()).is_some_and(|u|u!=&a.url){return Err("Selected resource path changed".into())}
            }
            self.assign(ctx,selected)
        })();
        match outcome{Ok(changed)=>Ok(ResourceResult{changed,created}),Err(e)=>Err(if let Some(path)=created{format!("{e}; created file retained: {path}")}else{e})}
    }
}
fn copy_resource(ctx:&EditorContext,a:&AssetInfo)->Result<(String,Vec<u8>),String>{
    let ext=a.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !matches!((a.asset_type.as_str(),ext.as_str()),("scriptable","asset")|("material","mtl")|("renderer","renderer")|("model","mesh")|("texture","png"|"jpg"|"jpeg")|("audio","wav")){
        return Err("Only self-contained supported resources can be copied; no prefab/glTF/native metadata duplication".into())
    }
    let bytes=ctx.assets_repo().read_resource_bytes(&a.url,16*1024*1024)?;
    match ext.as_str(){
        "asset"=>{ScriptableAsset::from_json(std::str::from_utf8(&bytes).map_err(|e|e.to_string())?)?;},
        "mtl"=>{crate::domain::material::Material::parse(std::str::from_utf8(&bytes).map_err(|e|e.to_string())?)?;},
        "renderer"=>{RendererAsset::parse(&bytes)?;},
        "mesh"=>{crate::domain::static_mesh::StaticMesh::parse(&bytes)?;},
        _=>{}
    }
    let fresh=ctx.assets_repo().scan()?;exact(&fresh,&a.uuid,&a.url,Some(a.asset_type.as_str()))?;
    if ctx.assets_repo().read_resource_bytes(&a.url,16*1024*1024)?!=bytes{return Err("Source changed during copy".into())}
    Ok((ext,bytes))
}
fn create(ctx:&EditorContext,assets:&[AssetInfo],folder:&str,stem:&str,ext:&str,bytes:&[u8],created:&mut Option<String>)->Result<String,String>{
    if stem.is_empty()||stem.trim()!=stem||stem.len()>80||!stem.chars().all(|c|c.is_alphanumeric()||matches!(c,'-'|'_'|' ')){
        return Err("Use a plain resource name without extension or path".into())
    }
    let upper=stem.to_ascii_uppercase();if matches!(upper.as_str(),"CON"|"PRN"|"AUX"|"NUL")||["COM","LPT"].iter().any(|p|upper.strip_prefix(*p).is_some_and(|s|matches!(s,"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9"))){return Err("Reserved Windows resource name".into())}
    if !assets.iter().any(|a|a.url==folder&&a.is_dir&&!a.editor_only){return Err("Destination must be a project runtime folder".into())}
    let name=format!("{stem}.{ext}");
    let url=format!("{folder}/{name}");
    if assets.iter().any(|a|a.url.eq_ignore_ascii_case(&url)){return Err("Destination already exists".into())}
    let result=ctx.assets_repo().create_file(folder,&name,bytes)?;
    *created=Some(result.clone());
    ctx.assets_repo().identity_for_url(&result).map_err(|e|format!("File created, identity unavailable: {result}: {e}"))
}
