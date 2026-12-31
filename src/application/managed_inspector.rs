//! S4 detached owner capture and one-history transaction. Semantic I/O is
//! behind an explicit host port, never triggered by ordinary Inspector draws.
use std::{collections::{BTreeMap,BTreeSet},path::{Path,PathBuf},sync::Arc};
use crate::{domain::{NodeId,ComponentId,Value,semantic::{SemanticIndex,ExternalKind,managed_authoring::{self as model,GraphDraft,SLOT},managed_document::{OwnerScope,ExternalRef,ExternalRefKind}}},application::{EditorContext,commands::{Batch,SetOptionalProperty,Command},build::BuildControl,semantic_generation::GeneratedSemanticSnapshot}};
pub trait SemanticHost:Send+Sync{
    fn generate(&self,root:&Path,control:&BuildControl)->Result<GeneratedSemanticSnapshot,String>;
    fn verify(&self,root:&Path,fingerprint:&str,control:&BuildControl)->Result<bool,String>;
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Request{Components(Vec<(NodeId,ComponentId)>),Scriptable(String)}
#[derive(Clone,Debug,PartialEq)]
enum Basis{Components(Vec<(NodeId,ComponentId,BTreeMap<String,Value>)>),Asset{url:String,uuid:String,raw:String,props:BTreeMap<String,Value>}}
#[derive(Clone,Debug,PartialEq)]
pub struct Capture{pub request:Request,pub root:PathBuf,pub host:String,pub source:String,pub scope:OwnerScope,epoch:u64,stage:crate::application::context::AuthoringStageId,history:u64,basis:Basis}
fn owner_source(ctx:&EditorContext,host:&str,scope:OwnerScope,props:&BTreeMap<String,Value>)->Result<String,String>{
    use crate::domain::signals::event_authoring as ev4;
    if scope==OwnerScope::Scene&&ev4::builtin_host(host){
        if crate::domain::signals::event_migration::looks_legacy(props,host){
            return Err("Existing EventHandler/ClickEvent data must be migrated explicitly (EV7 project dry-run and repair)".into())
        }
        return Ok(ev4::BUILTIN_SOURCE.into())
    }
    if let Some(schema)=ctx.schemas.get(host){
        if schema.scriptable!=(scope==OwnerScope::Asset)||schema.serializable&&scope==OwnerScope::Scene{return Err("Script schema does not match owner scope".into())}
        return schema.source.strip_prefix("script:db://").filter(|s|s.starts_with("assets/")&&s.ends_with(".ts")).map(str::to_owned).ok_or("Managed Inspector requires a project TypeScript owner".into())
    }
    // Missing script can be previewed/copied, never applied until fresh schema.
    let raw=props.get(SLOT).and_then(Value::as_str).ok_or("Owner script schema missing")?;
    if raw.len()>model::MAX_OWNER_BYTES{return Err("Managed owner recovery exceeds byte budget".into())}
    let v:serde_json::Value=serde_json::from_str(raw).map_err(|_|"Invalid raw owner; copy raw from Inspector")?;
    v.get("source").and_then(|s|s.as_str()).filter(|s|s.starts_with("assets/")).map(str::to_owned).ok_or("Missing script source identity".into())
}
impl Capture{
    pub fn begin(ctx:&EditorContext,request:Request)->Result<Self,String>{
        if ctx.asset_identity_busy(){return Err("Stop runtime/build before managed authoring".into())}
        let root=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
        let (host,scope,basis)=match &request{
            Request::Components(targets)=>{
                if targets.is_empty()||targets.len()>64||targets.iter().collect::<BTreeSet<_>>().len()!=targets.len(){return Err("Select distinct compatible owner components (max 64)".into())}
                let mut out=Vec::new();let mut host=None::<String>;
                for &(node,component) in targets{
                    let n=ctx.scene.node(node).ok_or("Stale node owner")?;
                    if (node==ctx.scene.root&&ctx.prefab_edit_url().is_none())||ctx.editor_node_locked(node){return Err("Locked or scene shell owner cannot be edited".into())}
                    let c=n.component_by_id(component).ok_or("Stale component owner")?;
                    if host.as_ref().is_some_and(|h|h!=&c.type_id){return Err("Multi-edit requires identical host type".into())}
                    host=Some(c.type_id.clone());
                    out.push((node,component,c.props.clone()));
                }
                if out.iter().any(|(_,_,p)|p!=&out[0].2){return Err("Mixed owner graphs are read-only in S4; select one owner or identical data".into())}
                (host.unwrap(),OwnerScope::Scene,Basis::Components(out))
            },
            Request::Scriptable(url)=>{
                if ctx.prefab_edit_url().is_some(){return Err("Edit shared ScriptableObject from the scene stage so asset Undo is retained".into())}
                let entries=ctx.assets_repo().scan()?;
                let mut found=entries.iter().filter(|a|a.url==*url);
                let a=found.next().ok_or("Missing ScriptableObject asset")?;
                if found.next().is_some()||a.is_dir||a.asset_type!="scriptable"||entries.iter().filter(|b|b.uuid==a.uuid).count()!=1{return Err("Ambiguous ScriptableObject identity".into())}
                let raw=ctx.assets_repo().read_dependency_text(url,512*1024)?;
                let item=crate::domain::scriptable::ScriptableAsset::from_json(&raw)?;
                (item.type_id,OwnerScope::Asset,Basis::Asset{url:url.clone(),uuid:a.uuid.clone(),raw,props:item.props})
            }
        };
        let props=match &basis{Basis::Components(c)=>&c[0].2,Basis::Asset{props,..}=>props};
        let source=owner_source(ctx,&host,scope,props)?;
        Ok(Self{request,root,host,source,scope,epoch:ctx.scene_document_epoch(),stage:ctx.authoring_stage_id(),history:ctx.history.version(),basis})
    }
    pub fn props(&self)->&BTreeMap<String,Value>{match &self.basis{Basis::Components(c)=>&c[0].2,Basis::Asset{props,..}=>props}}
    pub fn raw(&self)->Option<&str>{self.props().get(SLOT).and_then(Value::as_str)}
    pub fn draft(&self,index:&SemanticIndex)->Result<GraphDraft,String>{
        if let Some(raw)=self.raw(){
            let d=GraphDraft::parse_unbound(raw)?;
            if d.host!=self.host{return Err("Stored host class identity differs; explicit recovery required".into())}
            return Ok(d) // source path mismatch is an explicit S7 review, not automatic migration
        }
        if self.props().contains_key(SLOT){return Err("Unknown managed storage tag; preserve owner data".into())}
        GraphDraft::initialize(index,&self.host,&self.source,self.scope,self.props())
    }
    pub fn current(&self,ctx:&EditorContext)->bool{Self::begin(ctx,self.request.clone()).is_ok_and(|new|new==*self)}
    /// After hot script reload, the source URL alone may have changed. Keep
    /// detached edits only if owner bytes, stage, history and identity remain exact.
    pub fn refresh_source(&self,ctx:&EditorContext)->Result<Self,String>{
        let new=Self::begin(ctx,self.request.clone())?;
        let mut old=self.clone();old.source=new.source.clone();
        if old!=new{return Err("Owner or editor history changed; reopen without overwriting the detached draft".into())}
        Ok(new)
    }
    pub fn apply(&self,ctx:&mut EditorContext,index:&SemanticIndex,draft:&GraphDraft)->Result<bool,String>{
        if !self.current(ctx){return Err("Owner/document/history changed; reload draft before applying".into())}
        if ctx.schemas.get(&self.host).is_none(){return Err("Missing script; restore declaration before applying".into())}
        if draft.host!=self.host||draft.source!=self.source{return Err("Draft host identity changed".into())}
        let (raw,checked)=draft.checked(index,self.scope)?;
        let mut choices=BTreeMap::<(ExternalRefKind,String),BTreeSet<String>>::new();
        for reference in checked.report.external_requirements{
            let kind=match reference.kind{ExternalRefKind::Asset=>ExternalKind::Asset,ExternalRefKind::Scriptable=>ExternalKind::Scriptable,ExternalRefKind::Node=>ExternalKind::Node,ExternalRefKind::Component=>ExternalKind::Component};
            let ids=choices.entry((reference.kind,reference.class_id.clone())).or_insert_with(||external_choices(ctx,index,kind,&reference.class_id,self.scope).into_iter().map(|(r,_)|r.id).collect());
            let overlaps=match &self.basis{
                Basis::Components(c)=>reference.kind==ExternalRefKind::Component&&c.iter().any(|(_,id,_)|reference.id==format!("component:{}",id.0)),
                Basis::Asset{uuid,..}=>reference.kind==ExternalRefKind::Scriptable&&reference.id==*uuid
            };
            if overlaps{return Err("Use explicit Self for an event on its own owner".into())}
            if !ids.contains(&reference.id){
                return Err(format!("Unresolved or incompatible external reference {} ({})",reference.id,reference.class_id))
            }
        }
        if self.raw()==Some(raw.as_str()){return Ok(false)}
        match &self.basis{
            Basis::Components(c)=>{
                let commands=c.iter().map(|(n,id,_)|Box::new(SetOptionalProperty::new(*n,*id,SLOT,Some(Value::String(raw.clone())))) as Box<dyn Command>).collect();
                if !ctx.execute(Box::new(Batch::new("Apply managed owner graph",commands))){return Err("Managed owner history transaction rejected".into())}
            },
            Basis::Asset{url,raw:before,..}=>{
                let mut envelope:serde_json::Value=serde_json::from_str(before).map_err(|e|e.to_string())?;
                let props=envelope.as_object_mut().ok_or("Invalid asset envelope")?.entry("props").or_insert_with(||serde_json::json!({})).as_object_mut().ok_or("Invalid data properties")?;
                props.insert(SLOT.into(),serde_json::to_value(Value::String(raw)).map_err(|e|e.to_string())?);
                let after=serde_json::to_string_pretty(&envelope).map_err(|e|e.to_string())?;
                if after.len()>512*1024{return Err("ScriptableObject exceeds checked 512 KiB text budget".into())}
                if !ctx.save_tile_authoring_asset(url,before,after){return Err("ScriptableObject save rejected; disk or history changed".into())}
            }
        }Ok(true)
    }
}
/// Authoring-only typed identity choices. These do not claim native hydration.
/// Existing unknown IDs are retained in the draft but rejected on Apply.
pub fn external_choices(ctx:&EditorContext,index:&SemanticIndex,kind:ExternalKind,class:&str,scope:OwnerScope)->Vec<(ExternalRef,String)>{
    let mut out=Vec::new();let k=ExternalRefKind::from(kind);
    match kind{
        ExternalKind::Node|ExternalKind::Component if scope==OwnerScope::Scene=>{
            for n in ctx.scene.nodes(){
                if kind==ExternalKind::Node&&class=="cc.Node"{out.push((ExternalRef{kind:k,id:format!("node:{}",n.id.0)},format!("{} · #{}",n.name,n.id.0)));}
                if kind==ExternalKind::Component{for c in &n.components{if class=="cc.Component"||model::class_assignable(index,&c.type_id,class){out.push((ExternalRef{kind:k,id:format!("component:{}",c.id.0)},format!("{} / {} · #{}",n.name,c.type_id,c.id.0)));}}}
            }
        }
        ExternalKind::Asset|ExternalKind::Scriptable=>{
            // Exact project UUID, no guessing unresolved native subasset IDs.
            let Ok(assets)=ctx.assets_repo().scan()else{return vec![]};
            let mut counts=BTreeMap::new();for a in &assets{*counts.entry(&a.uuid).or_insert(0usize)+=1;}
            for a in &assets{
                if a.is_dir||a.editor_only||counts.get(&a.uuid)!=Some(&1){continue}
                let compatible=if kind==ExternalKind::Scriptable{a.asset_type=="scriptable"&&a.sub_type.as_deref().is_some_and(|s|class=="ScriptableObject"||class=="cc.ScriptableObject"||model::class_assignable(index,s,class))}
                    else{match class{"cc.Asset"=>true,"cc.Texture2D"|"cc.SpriteFrame"=>a.asset_type=="texture","cc.Material"=>a.asset_type=="material","cc.EffectAsset"=>a.asset_type=="effect","cc.AudioClip"=>a.asset_type=="audio","cc.Font"=>a.asset_type=="font","cc.Mesh"=>a.asset_type=="model"&&a.url.ends_with(".mesh"),"cc.Prefab"=>a.asset_type=="prefab","cc.SceneAsset"=>a.asset_type=="scene",_=>false}};
                if compatible&&ctx.assets_repo().identity_for_url(&a.url).ok().as_ref()==Some(&a.uuid){out.push((ExternalRef{kind:k,id:a.uuid.clone()},a.url.clone()));}
            }
        }
        _=>{}
    }
    out.sort_by(|a,b|a.1.cmp(&b.1).then(a.0.id.cmp(&b.0.id)));out
}
pub type HostPort=Arc<dyn SemanticHost>;

#[cfg(test)]
pub(crate) mod tests{
    use super::*;
    use crate::{domain::{Component,semantic::{SemanticDocument,managed_document::{WireValue as W,MapEntry},managed_authoring::GraphDraft}},infrastructure::layout_save_fixture::LayoutSaveFixture};
    pub fn index(asset:bool)->SemanticIndex{
        let mut d:serde_json::Value=serde_json::from_slice(include_bytes!("../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap();
        let host=d["classes"].as_array_mut().unwrap().iter_mut().find(|c|c["classId"]=="Host").unwrap();
        host["category"]=serde_json::json!(if asset{"scriptable"}else{"component"});
        host["fields"]=serde_json::json!([
            {"name":"primary","schema":{"kind":"managed-reference","classId":"Attack","nullable":true}},
            {"name":"record","schema":{"kind":"record","key":{"kind":"literal-keys","values":["fire","ice"]},"value":{"kind":"number"},"partial":false}},
            {"name":"map","schema":{"kind":"map","key":{"kind":"managed-reference","classId":"Attack"},"value":{"kind":"number"}}}
        ]);
        SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(d).unwrap()).unwrap()
    }
    pub fn setup(ctx:&mut EditorContext,asset:bool){
        let text=format!("@ccclass('Host') export class Host extends {} {{}}",if asset{"ScriptableObject"}else{"Component"});
        for schema in crate::infrastructure::ts_scripts::parse_ts(&text,"db://assets/host.ts"){ctx.schemas.register(schema);}
    }
    pub fn owner(ctx:&mut EditorContext,node:NodeId)->ComponentId{
        let id=ComponentId(ctx.scene.alloc_id());ctx.scene.node_mut(node).unwrap().components.push(Component{id,type_id:"Host".into(),enabled:true,props:BTreeMap::from([("legacy".into(),Value::Int(9))])});id
    }
    pub fn populated(c:&Capture,i:&SemanticIndex)->GraphDraft{
        let mut d=c.draft(i).unwrap();let rule=i.class("Host").unwrap().fields[0].schema.clone();
        let id=d.create_object(i,&rule,"Attack").unwrap();
        d.document.props.insert("primary".into(),W::ManagedRef(id.clone()));
        d.document.managed_objects.get_mut(&id).unwrap().fields.insert("next".into(),W::ManagedRef(id.clone()));
        d.document.props.insert("map".into(),W::Map(vec![MapEntry{key:W::ManagedRef(id),value:W::Int(7.)}]));
        d
    }
    #[test]fn s4_scene_owner_shared_cycle_save_reopen_one_undo_and_no_runtime(){
        let f=LayoutSaveFixture::new();let mut ctx=f.open();setup(&mut ctx,false);let i=index(false);
        let node=NodeId(4);let id=owner(&mut ctx,node);let base=f.bytes();let request=Request::Components(vec![(node,id)]);
        let c=Capture::begin(&ctx,request.clone()).unwrap();let d=populated(&c,&i);assert!(d.checked(&i,OwnerScope::Scene).is_ok());
        assert_eq!(d.ref_counts()["r1"],3);assert!(d.unreachable().is_empty());
        assert!(c.apply(&mut ctx,&i,&d).unwrap());assert_eq!(ctx.history.len(),1);
        assert_eq!(f.bytes(),base);assert!(model::reject_scene(&ctx.scene).is_err());
        assert!(c.apply(&mut ctx,&i,&d).is_err()); // exact stale history
        ctx.undo();assert!(ctx.scene.node(node).unwrap().component_by_id(id).unwrap().get(SLOT).is_none());
        ctx.redo();let new=Capture::begin(&ctx,request.clone()).unwrap();assert_eq!(new.draft(&i).unwrap(),d);
        assert_eq!(new.props()["legacy"],Value::Int(9));ctx.save_scene();assert_ne!(f.bytes(),base);
        let mut reopen=f.open();setup(&mut reopen,false);assert_eq!(Capture::begin(&reopen,request).unwrap().draft(&i).unwrap(),d);
    }
    #[test]fn s4_multi_owner_identical_only_and_monotonic_cleanup(){
        let f=LayoutSaveFixture::new();let mut ctx=f.open();setup(&mut ctx,false);let i=index(false);
        let a=owner(&mut ctx,NodeId(4));let b=owner(&mut ctx,NodeId(6));let request=Request::Components(vec![(NodeId(4),a),(NodeId(6),b)]);
        let c=Capture::begin(&ctx,request.clone()).unwrap();let mut d=populated(&c,&i);
        let rule=i.class("Host").unwrap().fields[0].schema.clone();let orphan=d.create_object(&i,&rule,"Attack").unwrap();assert_eq!(orphan,"r2");
        assert!(d.checked(&i,OwnerScope::Scene).is_err());assert_eq!(d.unreachable(),vec!["r2"]);d.prune_unreachable();
        assert_eq!(d.create_object(&i,&rule,"Attack").unwrap(),"r3");d.prune_unreachable();
        assert!(c.apply(&mut ctx,&i,&d).unwrap());assert_eq!(ctx.history.len(),1);assert!(Capture::begin(&ctx,request.clone()).is_ok());
        ctx.undo();for (n,id) in [(NodeId(4),a),(NodeId(6),b)]{assert!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().get(SLOT).is_none());}
        ctx.redo();ctx.scene.node_mut(NodeId(6)).unwrap().component_by_id_mut(b).unwrap().props.insert("legacy".into(),Value::Int(10));
        assert!(Capture::begin(&ctx,request).is_err());
    }
    #[test]fn s4_asset_exact_history_and_stale_disk_refusal(){
        let f=LayoutSaveFixture::new();let mut ctx=f.open();setup(&mut ctx,true);let i=index(true);
        let url="db://assets/s4.asset";let source=r#"{ "__type__":"Host", "props":{"legacy":{"t":"int","v":9}}, "opaque":{"retain":true} }"#;
        ctx.assets_repo().create_file("db://assets","s4.asset",source.as_bytes()).unwrap();ctx.refresh_assets();
        let request=Request::Scriptable(url.into());let c=Capture::begin(&ctx,request.clone()).unwrap();let d=populated(&c,&i);
        assert!(c.apply(&mut ctx,&i,&d).unwrap());let after=ctx.assets_repo().read_text(url).unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(&after).unwrap()["opaque"]["retain"],true);
        assert!(model::reject_payload(after.as_bytes()).is_err());assert_eq!(ctx.history.len(),1);
        ctx.undo();assert_eq!(ctx.assets_repo().read_text(url).unwrap(),source);ctx.redo();assert_eq!(ctx.assets_repo().read_text(url).unwrap(),after);
        let c2=Capture::begin(&ctx,request).unwrap();assert_eq!(c2.draft(&i).unwrap(),d);
        ctx.assets_repo().write_text(url,&format!("{after}\n")).unwrap();
        assert!(c2.apply(&mut ctx,&i,&d).is_err());assert_eq!(ctx.assets_repo().read_text(url).unwrap(),format!("{after}\n"));
    }
}

#[cfg(test)]
mod s5_tests{
    use super::*;
    use super::tests::{setup,index,owner,populated};
    use crate::{infrastructure::layout_save_fixture::LayoutSaveFixture,domain::semantic::managed_document::WireValue as W};
    #[test]fn s5_create_prefab_edit_variant_clone_and_revert_one_history(){
        let f=LayoutSaveFixture::new();let mut ctx=f.open();setup(&mut ctx,false);let i=index(false);
        let n=NodeId(4);let id=owner(&mut ctx,n);let c=Capture::begin(&ctx,Request::Components(vec![(n,id)])).unwrap();
        assert!(c.apply(&mut ctx,&i,&populated(&c,&i)).unwrap());
        let url=ctx.create_prefab(n,"db://assets").expect("managed prefab created");
        let a=ctx.instantiate_prefab(&url,Some(ctx.scene.root),None).expect("instance a");
        let b=ctx.instantiate_prefab(&url,Some(ctx.scene.root),None).expect("instance b");
        let comp=ctx.scene.node(a).unwrap().components.iter().find(|c|c.type_id=="Host").unwrap().id;
        let c=Capture::begin(&ctx,Request::Components(vec![(a,comp)])).unwrap();let mut d=c.draft(&i).unwrap();
        d.document.managed_objects.get_mut("r1").unwrap().fields.insert("damage".into(),W::Int(37.));
        assert!(c.apply(&mut ctx,&i,&d).unwrap());assert_eq!(ctx.prefab_overrides(a),Some(1));assert_eq!(ctx.prefab_overrides(b),Some(0));
        let variant=ctx.create_variant_from_instance(a,"db://assets").expect("variant saved");
        assert!(ctx.enter_prefab_edit(&variant));
        let root=ctx.scene.root;let comp=ctx.scene.node(root).unwrap().components.iter().find(|c|c.type_id=="Host").unwrap().id;
        assert!(Capture::begin(&ctx,Request::Components(vec![(root,comp)])).is_ok());
        let rows=ctx.stage_override_rows().unwrap();
        let row=rows.iter().find(|r|r.field.contains("damage")).unwrap();
        let history=ctx.history.len();assert!(ctx.revert_stage_override(&row.target));assert_eq!(ctx.history.len(),history+1);
        assert!(ctx.stage_override_rows().unwrap().is_empty());ctx.undo();assert!(!ctx.stage_override_rows().unwrap().is_empty());ctx.redo();
        ctx.save_prefab_edit();assert!(!ctx.history.is_dirty());
    }
}

#[cfg(test)]
mod s7_tests{
    use super::*;
    use super::tests::{index,setup,owner,populated};
    use crate::{infrastructure::layout_save_fixture::LayoutSaveFixture,domain::semantic::{SemanticDocument,managed_migration,managed_document::{Owner,WireValue as W}}};
    #[test]
    fn s7_hot_reload_same_class_script_move_review_undo_save_reopen(){
        let f=LayoutSaveFixture::new();let mut ctx=f.open();setup(&mut ctx,false);
        let node=NodeId(4);let id=owner(&mut ctx,node);let req=Request::Components(vec![(node,id)]);
        let c=Capture::begin(&ctx,req.clone()).unwrap();let d=populated(&c,&index(false));assert!(c.apply(&mut ctx,&index(false),&d).unwrap());
        let original=ctx.scene.node(node).unwrap().component_by_id(id).unwrap().props[SLOT].clone();
        let stale=Capture::begin(&ctx,req.clone()).unwrap();
        let text="@ccclass('Host') export class Host extends Component {}";
        for schema in crate::infrastructure::ts_scripts::parse_ts(text,"db://assets/moved.ts"){ctx.schemas.register(schema);}
        let refreshed=stale.refresh_source(&ctx).unwrap();assert_eq!(refreshed.source,"assets/moved.ts");
        let mut metadata:serde_json::Value=serde_json::from_slice(include_bytes!("../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap();
        let cls=metadata["classes"].as_array_mut().unwrap().iter_mut().find(|c|c["classId"]=="Host").unwrap();
        cls["file"]=serde_json::json!("assets/moved.ts");cls["fields"]=serde_json::json!([
            {"name":"strategy","schema":{"kind":"managed-reference","classId":"Attack","nullable":true}},
            {"name":"record","schema":{"kind":"record","key":{"kind":"literal-keys","values":["fire","ice"]},"value":{"kind":"number"},"partial":false}},
            {"name":"map","schema":{"kind":"map","key":{"kind":"managed-reference","classId":"Attack"},"value":{"kind":"number"}}},
            {"name":"note","schema":{"kind":"string"}}
        ]);
        let i=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(metadata).unwrap()).unwrap();
        let mut draft=refreshed.draft(&i).unwrap();assert_eq!(draft.source,"assets/host.ts");assert!(refreshed.apply(&mut ctx,&i,&draft).is_err());
        draft.rebind_source(&i,&refreshed.source,OwnerScope::Scene).unwrap();
        let row=managed_migration::review(&draft,&i).unwrap().into_iter().find(|r|!r.missing&&r.field=="primary").unwrap();
        assert_eq!(row.at,managed_migration::Location::Owner(Owner::Host));managed_migration::resolve(&mut draft,&i,&row,Some("strategy")).unwrap();
        assert_eq!(managed_migration::add_missing(&mut draft,&i).unwrap(),1);
        assert_eq!(draft.document.props["strategy"],W::ManagedRef("r1".into()));
        assert_eq!(ctx.scene.node(node).unwrap().component_by_id(id).unwrap().props[SLOT],original);
        assert!(refreshed.apply(&mut ctx,&i,&draft).unwrap());assert_eq!(ctx.history.len(),2);ctx.undo();
        assert_eq!(ctx.scene.node(node).unwrap().component_by_id(id).unwrap().props[SLOT],original);
        ctx.redo();ctx.save_scene();let mut reopen=f.open();for schema in crate::infrastructure::ts_scripts::parse_ts(text,"db://assets/moved.ts"){reopen.schemas.register(schema);}
        assert_eq!(Capture::begin(&reopen,req).unwrap().draft(&i).unwrap(),draft);
    }
}
