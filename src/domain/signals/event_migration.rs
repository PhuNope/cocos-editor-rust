//! EV7 detached legacy callback conversion. Resolve exact component identity,
//! never first-match by name, never execute user code, never infer custom data.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use crate::domain::{Value,Scene,NodeId,semantic::{SemanticIndex,SemanticSchema,managed_authoring::{GraphDraft,SLOT},managed_document::{OwnerScope,WireValue},managed_prefab}};
use super::{serializable_event as ev,callable_catalog::{CallableCatalog,Member,Access}};
pub const LEGACY_MAP:&str=include_str!("../../../cocos-shared/engine-features/ev7-legacy-events.json");
#[derive(Clone,Debug,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Field {pub event:String,#[serde(default)] pub first_scalar:Option<String>}
fn inventory()->&'static BTreeMap<String,BTreeMap<String,Field>>{
    static MAP:std::sync::OnceLock<BTreeMap<String,BTreeMap<String,Field>>>=std::sync::OnceLock::new();
    MAP.get_or_init(||serde_json::from_str(LEGACY_MAP).expect("audited EV7 map"))
}
pub fn fields(host:&str)->BTreeMap<String,Field>{inventory().get(host).cloned().unwrap_or_default()}
pub(crate) fn is_legacy_field(host:&str,name:&str)->bool{inventory().get(host).is_some_and(|fields|fields.contains_key(name))}
#[derive(Clone,Debug,Default,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Repairs{
    #[serde(default)] pub fields:Vec<CustomField>,
    #[serde(default)] pub rows:Vec<Repair>,
    #[serde(default)] pub reviewed_sources:BTreeMap<String,String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct CustomField{pub host:String,pub legacy_field:String,pub event_field:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Repair{
    pub asset:String,pub owner:u64,pub field:String,pub row:usize,pub legacy_sha256:String,
    pub target:ev::Target,pub method_id:String,pub arguments:Vec<ev::Argument>,
}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(rename_all="camelCase")]
pub struct Finding{pub asset:String,pub owner:u64,pub field:String,pub row:Option<usize>,pub legacy_sha256:Option<String>,pub status:String,pub detail:String,pub candidates:Vec<String>}
#[derive(Clone,Debug,Default)]
pub struct Migration{pub changed:bool,pub findings:Vec<Finding>,pub used:BTreeSet<usize>}
pub fn sha(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
pub fn value_hash(v:&Value)->Result<String,String>{Ok(sha(&serde_json::to_vec(v).map_err(|e|e.to_string())?))}
pub fn legacy_value(v:&Value)->bool{match v{Value::Object{type_id,fields}=>super::retired_admission::retired_type(type_id)||fields.values().any(legacy_value),Value::Array(a)=>a.iter().any(legacy_value),_=>false}}
pub fn looks_legacy(props:&BTreeMap<String,Value>,host:&str)->bool{
    super::retired_admission::reject_props(host,props).is_err()
}
pub fn finding(asset:&str,owner:u64,field:&str,row:Option<usize>,legacy_sha256:Option<String>,status:&str,detail:impl Into<String>,candidates:Vec<String>)->Finding{
    Finding{asset:asset.into(),owner,field:field.into(),row,legacy_sha256,status:status.into(),detail:detail.into(),candidates}
}
#[derive(Clone,Debug)]
pub struct ComponentIdentity{pub id:u64,pub class:String}
#[derive(Clone,Debug,Default)]
pub struct Topology{pub nodes:BTreeMap<u64,Vec<ComponentIdentity>>,pub components:BTreeMap<u64,String>}
impl Topology{
    pub fn scene(scene:&Scene)->Self{
        let nodes=scene.nodes().map(|n|(n.id.0,n.components.iter().map(|c|ComponentIdentity{id:c.id.0,class:c.type_id.clone()}).collect())).collect::<BTreeMap<_,Vec<_>>>();
        let components=nodes.values().flatten().map(|c|(c.id,c.class.clone())).collect();Self{nodes,components}
    }
    fn actual(&self,id:&str)->Option<&str>{id.strip_prefix("component:").and_then(|x|x.parse::<u64>().ok()).and_then(|n|self.components.get(&n)).map(String::as_str)}
}
fn scalar(v:&Value)->Result<ev::Scalar,String>{match v{Value::Bool(b)=>Ok(ev::Scalar::Boolean(*b)),Value::String(s)=>Ok(ev::Scalar::String(s.clone())),Value::Int(n) if n.unsigned_abs()<=9_007_199_254_740_991=>Ok(ev::Scalar::Number(*n as f64)),Value::Float(n) if n.is_finite()=>Ok(ev::Scalar::Number(*n)),_=>Err("Unsupported legacy scalar".into())}}
fn declaration(index:&SemanticIndex,host:&str,name:&str)->Result<ev::Declaration,String>{
    let c=index.class(host).ok_or("Missing host semantic metadata; declare typed SerializableEvent before migrating custom field")?;
    match c.fields.iter().find(|f|f.name==name).map(|f|&f.schema){Some(SemanticSchema::Event{declaration,..})=>Ok(declaration.clone()),_=>Err(format!("Missing typed event {host}.{name}"))}
}
fn matches_class(index:&SemanticIndex,actual:&str,id:&str,name:&str)->bool{
    if !id.is_empty(){return actual==id||index.event_catalog().is_some_and(|c|c.wire().types.iter().any(|t|t.id==actual&&t.base_ids.iter().any(|b|b==id)))}
    !name.is_empty()&&(actual==name||index.event_catalog().is_some_and(|c|c.wire().types.iter().any(|t|t.id==actual&&t.name==name)))
}
fn row_fields(v:&Value)->Result<&BTreeMap<String,Value>,String>{
    let Value::Object{type_id,fields}=v else{return Err("Expected legacy cc.ClickEvent object".into())};
    if !matches!(type_id.as_str(),"cc.ClickEvent"|"cc.EventHandler"|"Component.EventHandler"|"EventHandler"){return Err("Unexpected callback class".into())}
    if fields.keys().any(|k|!matches!(k.as_str(),"target"|"component"|"_componentId"|"_componentName"|"handler"|"customEventData")){return Err("Unknown legacy fields require explicit repair; preserve original".into())}
    Ok(fields)
}
fn text(f:&BTreeMap<String,Value>,k:&str)->Result<String,String>{match f.get(k){None|Some(Value::Null)=>Ok(String::new()),Some(Value::String(x))=>Ok(x.clone()),_=>Err(format!("Invalid legacy {k}"))}}
pub(crate) fn binding_id(owner:u64,field:&str,i:usize,hash:&str)->String{format!("ev7:{}",sha(format!("{owner}:{field}:{i}:{hash}").as_bytes()))}
fn resolved_target(owner:u64,id:u64)->ev::Target{ev::Target{kind:ev::TargetKind::Component,id:if owner==id{"self".into()}else{format!("component:{id}")}}}
fn validate_repair(catalog:&CallableCatalog,topology:&Topology,host:&str,scope:OwnerScope,owner:u64,r:&Repair,doc:&ev::Document,listener:String,enabled:bool)->Result<ev::Binding,String>{
    let method=catalog.method(&r.method_id).ok_or("Unknown exact repair method ID")?;
    if method.kind!=r.target.kind{return Err("Repair target kind mismatch".into())}
    let class=match r.target.kind{
        ev::TargetKind::Static=>r.target.id.as_str(),
        ev::TargetKind::Component if scope==OwnerScope::Scene=>if r.target.id=="self"{topology.components.get(&owner).map(String::as_str).unwrap_or(host)}else{topology.actual(&r.target.id).ok_or("Repair component is not in this exact owner graph")?},
        ev::TargetKind::Scriptable if scope==OwnerScope::Asset&&r.target.id=="self"=>host,
        _=>return Err("Repair target outside supported exact scope".into())
    };
    if !catalog.candidates(class,r.target.kind).iter().any(|c|c.method==method.method){return Err("Repair method incompatible with selected target".into())}
    let row=ev::Binding{listener_id:listener,enabled,target:r.target.clone(),method:method.method.clone(),arguments:r.arguments.clone()};
    catalog.validate_document(&ev::Document{declaration:doc.declaration.clone(),bindings:vec![row.clone()]})?;Ok(row)
}
fn auto_click(index:&SemanticIndex,topology:&Topology,owner:u64,scope:OwnerScope,v:&Value,field:&Field,doc:&ev::Document,listener:String)->Result<ev::Binding,(String,Vec<String>)>{
    let err=|e:String|(e,vec![]);
    let f=row_fields(v).map_err(err)?;
    if scope==OwnerScope::Asset{return Err(("Legacy scene Node target cannot enter ScriptableObject scope; explicit typed repair required".into(),vec![]))}
    let target=match f.get("target"){Some(Value::Node(Some(id)))=>id.0,_=>return Err(("Missing legacy target node".into(),vec![]))};
    let id=text(f,"_componentId").map_err(err)?;let mut name=text(f,"component").map_err(err)?;let alias=text(f,"_componentName").map_err(err)?;if name.is_empty(){name=alias;}
    let handler=text(f,"handler").map_err(err)?;let custom=text(f,"customEventData").map_err(err)?;
    let cat=index.event_catalog().ok_or_else(||err("Fresh callable catalogue required".into()))?;
    let matches=topology.nodes.get(&target).into_iter().flatten().filter(|c|matches_class(index,&c.class,&id,&name)).collect::<Vec<_>>();
    let candidates=matches.iter().flat_map(|c|cat.candidates(&c.class,ev::TargetKind::Component).into_iter().filter(|m|m.name==handler).map(move|m|format!("component:{} {}",c.id,m.method.id))).collect::<Vec<_>>();
    if matches.len()!=1{return Err(("Missing or ambiguous legacy component identity; select exact target in repair".into(),candidates))}
    let target=matches[0];let methods=cat.candidates(&target.class,ev::TargetKind::Component).into_iter().filter(|m|m.name==handler&&m.member==Member::Method&&m.access==Access::Public).collect::<Vec<_>>();
    if methods.len()!=1{return Err(("Missing or ambiguous public callback; select exact stable method ID in repair".into(),candidates))}
    let method=methods[0];
    if !custom.is_empty(){return Err(("Non-empty customEventData is appended after legacy runtime arguments; explicitly map typed constants/dynamics".into(),candidates))}
    let args=if method.method.parameters.is_empty(){vec![]}else if method.method.parameters.len()==1{
        let p=&method.method.parameters[0];let e=field.first_scalar.as_ref().and_then(|id|doc.declaration.parameters.iter().find(|e|&e.id==id&&e.scalar_type==p.scalar_type));
        if let Some(e)=e{vec![ev::Argument::Event{parameter_id:p.id.clone(),event_parameter_id:e.id.clone()}]}else{return Err(("Legacy object/enum payload differs from typed ABI; explicit argument mapping required".into(),candidates))}
    }else{return Err(("Legacy positional arguments require an explicit typed mapping".into(),candidates))};
    Ok(ev::Binding{listener_id:listener,enabled:true,target:resolved_target(owner,target.id),method:method.method.clone(),arguments:args})
}
fn gd3(index:&SemanticIndex,topology:&Topology,owner:u64,v:&Value,listener:String)->Result<ev::Binding,String>{
    let rows=super::legacy_offline::decode(Some(&Value::Array(vec![v.clone()])))?;let b=&rows[0];
    let target=b.target.ok_or("Legacy signal target missing")?.0;let matches=topology.nodes.get(&target).into_iter().flatten().filter(|c|c.class==b.action.class()).collect::<Vec<_>>();
    if matches.len()!=1{return Err("Legacy GD3d target missing or ambiguous; explicit repair".into())}
    let name=match b.action{super::legacy_offline::Action::LabelText=>"SetText",super::legacy_offline::Action::LabelFontSize=>"SetFontSize",super::legacy_offline::Action::SpriteGrayscale=>"SetGrayscale",super::legacy_offline::Action::SpriteEnabled=>"SetEnabled",super::legacy_offline::Action::ButtonInteractable=>"SetInteractable"};
    let id=format!("ev4:{}.{}",b.action.class(),name);let m=index.event_catalog().and_then(|c|c.method(&id)).ok_or("Missing audited native callable")?;
    Ok(ev::Binding{listener_id:listener,enabled:b.enabled,target:resolved_target(owner,matches[0].id),method:m.method.clone(),arguments:vec![ev::Argument::Constant{parameter_id:m.method.parameters[0].id.clone(),value:scalar(&b.arg)?}]})
}
/// Whole owner transaction. All legacy rows are retained if one is unresolved.
/// Findings are deterministic and include exact repair candidates/digests.
pub fn migrate_owner(index:&SemanticIndex,topology:&Topology,asset:&str,owner:u64,host:&str,scope:OwnerScope,props:&mut BTreeMap<String,Value>,repairs:&Repairs)->Migration{
    let mut result=Migration::default();let mut mapping=fields(host);
    for f in repairs.fields.iter().filter(|f|f.host==host){if mapping.insert(f.legacy_field.clone(),Field{event:f.event_field.clone(),first_scalar:None}).is_some(){result.findings.push(finding(asset,owner,&f.legacy_field,None,None,"blocked","Duplicate or built-in field mapping",vec![]));}}
    if matches!(host,"cc.Button"|"cc.Toggle"){mapping.insert(super::legacy_offline::PROPERTY.into(),Field{event:"clickEvent".into(),first_scalar:None});}
    for (name,v) in props.iter(){if legacy_value(v)&&!mapping.contains_key(name){result.findings.push(finding(asset,owner,name,None,None,"blocked","Unmapped/nested legacy callback; declare typed event and provide reviewed custom field mapping",vec![]));}}
    let selected=mapping.iter().filter_map(|(name,f)|props.get(name).map(|v|(name,f,v))).collect::<Vec<_>>();
    if let Some(Value::String(raw))=props.get(SLOT){
        fn nested(v:&serde_json::Value,depth:usize)->bool{
            if depth>64{return true}
            if ["cc.ClickEvent","cc.EventHandler","Component.EventHandler","EventHandler","cocos.SerializedSignalBinding.v1"].iter().any(|t|v["type_id"]==*t||v["__type__"]==*t){return true}
            match v{serde_json::Value::Object(o)=>o.values().any(|x|nested(x,depth+1)),serde_json::Value::Array(a)=>a.iter().any(|x|nested(x,depth+1)),_=>false}
        }
        if serde_json::from_str::<serde_json::Value>(raw).is_ok_and(|v|nested(&v,0)){
            result.findings.push(finding(asset,owner,SLOT,None,None,"blocked","Legacy callback inside existing managed graph requires explicit graph repair",vec![]));
        }
    }
    if selected.is_empty(){return result}
    if selected.iter().all(|(_,_,v)|matches!(v,Value::Array(a) if a.is_empty())){
        if !result.findings.iter().any(|f|f.status=="blocked"){
            let names=selected.iter().map(|(name,_,_)|(*name).clone()).collect::<Vec<_>>();
            for name in names{props.remove(&name);result.findings.push(finding(asset,owner,&name,None,None,"converted","Removed empty retired callback field",vec![]));}
            result.changed=true;
        }
        return result
    }
    let mut destinations=BTreeMap::<String,Vec<&str>>::new();
    for (name,field,v) in &selected{if !matches!(v,Value::Array(a) if a.is_empty()){destinations.entry(field.event.clone()).or_default().push(name);}}
    for (event,names) in destinations{if names.len()>1&&!(matches!(host,"cc.Button"|"cc.Toggle")&&event=="clickEvent"&&names==["clickEvents",super::legacy_offline::PROPERTY]){
        result.findings.push(finding(asset,owner,&event,None,None,"blocked","Multiple legacy fields map to one event; dispatch ordering requires explicit source repair",vec![]));
    }}
    let run=(||->Result<BTreeMap<String,Value>,String>{
        if result.findings.iter().any(|r|r.status=="blocked"){return Err("Owner contains unmapped callback data".into())}
        let cat=index.event_catalog().ok_or("Fresh callable catalogue required")?;
        let source=&index.class(host).ok_or("No checked host class; migrate source first")?.file;
        let mut clean=props.clone();for (name,_,_) in &selected{clean.remove(*name);}
        if !super::event_authoring::builtin_host(host){
            let fields=&index.class(host).unwrap().fields;
            if clean.keys().any(|k|k!=SLOT&&!fields.iter().any(|f|&f.name==k)){return Err("Custom host contains fields not in current semantic schema; no loss permitted".into())}
        }
        let mut draft=match managed_prefab::read(&clean)?{Some(d) if d.host==host=>d,Some(_)=>return Err("Stored owner identity mismatch".into()),None=>GraphDraft::initialize(index,host,source,scope,&clean)?};
        let mut grouped=BTreeMap::<String,ev::Document>::new();
        for (name,field,value) in selected{
            let declaration=declaration(index,host,&field.event)?;
            let doc=grouped.entry(field.event.clone()).or_insert_with(||ev::Document{declaration,bindings:vec![]});
            if matches!(draft.document.props.get(&field.event),Some(WireValue::Event(d)) if !d.bindings.is_empty()){return Err(format!("Existing typed event {} already contains listeners; reconcile explicitly",field.event))}
            let Value::Array(rows)=value else{return Err(format!("Expected array at legacy {name}"))};
            if rows.len()>ev::MAX_BINDINGS{return Err("Legacy listener quota".into())}
            if name==super::legacy_offline::PROPERTY{super::legacy_offline::decode(Some(value))?;}
            for (i,v) in rows.iter().enumerate(){
                let h=value_hash(v)?;let listener=binding_id(owner,name,i,&h);
                let requested=repairs.rows.iter().enumerate().filter(|(_,r)|r.asset==asset&&r.owner==owner&&r.field==*name&&r.row==i).collect::<Vec<_>>();
                let enabled=if name==super::legacy_offline::PROPERTY{super::legacy_offline::decode(Some(&Value::Array(vec![v.clone()])))?[0].enabled}else{true};
                let converted=if requested.len()>1{Err(("Duplicate row repair".into(),vec![]))}
                    else if let Some((ri,r))=requested.first(){if r.legacy_sha256!=h{Err(("Stale row repair digest".into(),vec![]))}else{result.used.insert(*ri);validate_repair(cat,topology,host,scope,owner,r,doc,listener,enabled).map_err(|e|(e,vec![]))}}
                    else if name==super::legacy_offline::PROPERTY{gd3(index,topology,owner,v,listener).map_err(|e|(e,vec![]))}
                    else{auto_click(index,topology,owner,scope,v,field,doc,listener)};
                match converted{
                    Ok(row)=>{result.findings.push(finding(asset,owner,name,Some(i),Some(h),"converted",format!("{} → {} ({})",name,field.event,row.method.id),vec![]));doc.bindings.push(row);},
                    Err((e,c))=>result.findings.push(finding(asset,owner,name,Some(i),Some(h),"blocked",e,c))
                }
            }
        }
        if result.findings.iter().any(|r|r.status=="blocked"){return Err("Resolve every blocked row before Apply".into())}
        for (k,d) in grouped{let checked=cat.validate_document(&d)?;draft.document.props.insert(k,WireValue::Event(checked));}
        draft.checked(index,scope)?;
        managed_prefab::write(&mut clean,&draft)?;
        Ok(clean)
    })();
    match run{Ok(next)=>{*props=next;result.changed=true},Err(e)=>{if !result.findings.iter().any(|f|f.status=="blocked"){result.findings.push(finding(asset,owner,"",None,None,"blocked",e,vec![]))}for f in &mut result.findings{if f.status=="converted"{f.status="planned-only".into();}}}}
    result
}
pub fn migrate_scene(index:&SemanticIndex,asset:&str,scene:&mut Scene,repairs:&Repairs)->Migration{
    let topology=Topology::scene(scene);let ids=scene.nodes().map(|n|n.id).collect::<Vec<NodeId>>();let mut all=Migration::default();
    for id in ids{let node=scene.node_mut(id).unwrap();for c in &mut node.components{
        let Migration{changed,findings,used}=migrate_owner(index,&topology,asset,c.id.0,&c.type_id,OwnerScope::Scene,&mut c.props,repairs);
        all.changed|=changed;all.findings.extend(findings);all.used.extend(used);
    }}
    all
}
