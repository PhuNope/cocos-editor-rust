//! S6 native managed carrier export. The graph string is consumed by the
//! versioned native runtime adapter. External targets are actual Cocos
//! object-table or deferred asset references, not scene paths/guesswork.
use std::collections::BTreeMap;
use serde_json::{Value as Json,json};
use crate::domain::{Value,NodeId,ComponentId,Scene,scriptable::ScriptableAsset,
    semantic::{managed_authoring::{SLOT,class_assignable},managed_prefab,managed_document::{OwnerScope,ExternalRefKind}}};
use super::{Diagnostic,error,reference,graph::Graph,registry::ExportResolver,SceneExport};
pub const DOCUMENT_FIELD:&str="_managedGraphDocument";
pub const REFERENCES_FIELD:&str="_managedGraphReferences";
pub const SCRIPTABLE_CARRIER:&str="cc.ManagedScriptableAsset";
fn scoped_id(id:&str,prefix:&str,path:&str)->Result<u64,Diagnostic>{
    let n=id.strip_prefix(prefix).and_then(|s|s.parse::<u64>().ok()).filter(|n|*n>0).ok_or_else(||error(path,format!("Invalid scoped reference {id}")))?;
    if format!("{prefix}{n}")!=id{return Err(error(path,"Noncanonical scoped identity"))}Ok(n)
}
/// Full, canonical native UUID (+ optional Cocos subasset suffix). Compressed
/// aliases would resolve to a different AssetManager identity after decoding.
pub(crate) fn native_uuid_valid(value:&str)->bool{
    let (id,sub)=value.split_once('@').map_or((value,None),|(id,s)|(id,Some(s)));
    id.len()==36&&id.bytes().enumerate().all(|(i,c)|if matches!(i,8|13|18|23){c==b'-'}else{c.is_ascii_digit()||(b'a'..=b'f').contains(&c)})
        &&sub.is_none_or(|s|!s.is_empty()&&s.len()<=64&&s.bytes().all(|c|c.is_ascii_alphanumeric()))
}
pub(super) fn runtime_class(resolver:&dyn ExportResolver,host:&str)->String{
    if crate::domain::signals::event_authoring::builtin_host(host){return host.into()}
    resolver.class(host).map(|c|c.class_id.clone()).unwrap_or_else(||host.into())
}
pub(super) fn fields(props:&BTreeMap<String,Value>,host:&str,scope:OwnerScope,owner:Option<ComponentId>,owner_asset:Option<&str>,scene:Option<(&Scene,&Graph)>,
    resolver:&dyn ExportResolver,path:&str)->Result<BTreeMap<String,Json>,Diagnostic>{
    let index=resolver.semantic().ok_or_else(||error(path,"Managed native export requires fresh semantic preflight and generated registry"))?;
    let draft=managed_prefab::read(props).map_err(|e|error(path,e))?.ok_or_else(||error(path,"Managed owner envelope missing"))?;
    if draft.host!=host{return Err(error(path,"Managed owner class identity mismatch"))}
    let (_,checked)=draft.checked(index,scope).map_err(|e|error(path,e))?;
    if scope==OwnerScope::Scene&&checked.document.props.keys().any(|k|matches!(k.as_str(),"node"|"_id"|"_name"|"_objFlags"|"_enabled"|"__prefab"|"enabled"|"uuid"|"internalOnLoad"|"internalPreload"|"internalOnDestroy"|"onLoad"|"onEnable"|"onDisable"|"onDestroy")){return Err(error(path,"Managed owner schema overwrites a reserved native Component field"))}
    let class=runtime_class(resolver,host);
    if class.trim().is_empty()||(host.starts_with("cc.")&&!crate::domain::signals::event_authoring::builtin_host(host)){return Err(error(path,"Invalid managed host class"))}
    let mut refs=BTreeMap::<(ExternalRefKind,String),(Json,Json)>::new();
    let mut native_identities=BTreeMap::<String,(ExternalRefKind,String)>::new();
    for req in checked.report.external_requirements{
        let kind=req.kind;
        let (value,row)=match kind{
            ExternalRefKind::Node=>{
                let (s,g)=scene.ok_or_else(||error(path,"Asset scope cannot reference a node"))?;
                let id=NodeId(scoped_id(&req.id,"node:",path)?);
                if req.class_id!="cc.Node"||s.node(id).is_none(){return Err(error(path,format!("Missing/incompatible managed Node {}",req.id)))}
                (reference(*g.nodes.get(&id).ok_or_else(||error(path,"Unallocated Node"))?),json!({"kind":kind,"id":req.id}))
            },
            ExternalRefKind::Component=>{
                let (s,g)=scene.ok_or_else(||error(path,"Asset scope cannot reference a component"))?;
                let id=ComponentId(scoped_id(&req.id,"component:",path)?);
                if owner==Some(id){return Err(error(path,"External reference overlaps managed host"))}
                let c=s.nodes().find_map(|n|n.component_by_id(id)).ok_or_else(||error(path,format!("Missing managed Component {}",req.id)))?;
                if req.class_id!="cc.Component"&&!class_assignable(index,&c.type_id,&req.class_id){return Err(error(path,format!("Incompatible managed Component {}",req.id)))}
                (reference(*g.components.get(&id).ok_or_else(||error(path,"Unallocated Component"))?),json!({"kind":kind,"id":req.id}))
            },
            ExternalRefKind::Asset|ExternalRefKind::Scriptable=>{
                let expected=if kind==ExternalRefKind::Scriptable{
                    if owner_asset==Some(req.id.as_str()){return Err(error(path,"External reference overlaps ScriptableObject host"))}
                    let actual=resolver.scriptable_class(&req.id).ok_or_else(||error(path,format!("Unresolved managed ScriptableObject {}",req.id)))?;
                    if !matches!(req.class_id.as_str(),"cc.ScriptableObject"|"ScriptableObject")&&!class_assignable(index,actual,&req.class_id){return Err(error(path,"Incompatible ScriptableObject class"))}
                    SCRIPTABLE_CARRIER
                }else{req.class_id.as_str()};
                let (uuid,actual)=resolver.managed_asset(&req.id,expected).ok_or_else(||error(path,format!("Unresolved managed {expected} asset {}",req.id)))?;
                if !native_uuid_valid(&uuid){return Err(error(path,format!("Managed asset requires canonical native UUID: {uuid}")))}
                if kind==ExternalRefKind::Asset&&actual==SCRIPTABLE_CARRIER{return Err(error(path,"ScriptableObject requires explicit Scriptable reference schema"))}
                (json!({"__uuid__":uuid,"__expectedType__":actual}),json!({"kind":kind,"id":req.id,"runtimeUuid":uuid}))
            }
        };
        let key=(kind,req.id);
        let identity=if let Some(uuid)=value.get("__uuid__").and_then(Json::as_str){format!("asset:{uuid}")}else{format!("table:{}",value["__id__"])};
        if native_identities.get(&identity).is_some_and(|other|other!=&key){return Err(error(path,"Different authored identities resolve to the same native object"))}
        native_identities.insert(identity,key.clone());
        if refs.get(&key).is_some_and(|r|r!=&(value.clone(),row.clone())){return Err(error(path,"Conflicting native external reference"))}
        refs.insert(key,(value,row));
    }
    if refs.len()>4096{return Err(error(path,"Native managed reference budget exceeded"))}
    let (values,rows):(Vec<_>,Vec<_>)=refs.into_values().unzip();
    let env=json!({"version":1,"host":host,"runtimeClass":class,"scope":if scope==OwnerScope::Scene{"scene"}else{"asset"},"document":checked.document,"references":rows});
    let text=serde_json::to_string(&env).map_err(|e|error(path,e.to_string()))?;
    if text.len()>512*1024{return Err(error(path,"Native managed envelope exceeds byte budget"))}
    Ok(BTreeMap::from([(DOCUMENT_FIELD.into(),Json::String(text)),(REFERENCES_FIELD.into(),Json::Array(values))]))
}
/// Native ScriptableObject asset carrier. AssetManager loads this object and
/// its real deferred UUID dependencies; value returns one hydrated instance.
pub fn export_scriptable(asset:&ScriptableAsset,name:&str,editor_uuid:&str,resolver:&dyn ExportResolver)->Result<SceneExport,Diagnostic>{
    crate::domain::signals::retired_admission::reject_props(&asset.type_id,&asset.props).map_err(|e|error(name,e))?;
    if !asset.props.contains_key(SLOT){return Err(error(name,"Managed ScriptableObject owner required"))}
    let mut record=json!({"__type__":SCRIPTABLE_CARRIER,"_name":name,"_objFlags":0,"_native":""});
    for (k,v) in fields(&asset.props,&asset.type_id,OwnerScope::Asset,None,Some(editor_uuid),None,resolver,name)?{record[k]=v;}
    Ok(SceneExport{table:vec![record],warnings:vec![]})
}
