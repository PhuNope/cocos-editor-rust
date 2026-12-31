//! EV7 project-wide offline migration + durable before/after journal.
//! No writes during planning. Apply requires exact reviewed report fingerprint
//! and fresh checked semantic metadata. Close Editor before Apply/Undo.
use std::{collections::{BTreeMap,BTreeSet},fs,io::{Read,Write},path::{Path,PathBuf}};
use serde::{Serialize,Deserialize,de::{self,Visitor,MapAccess,SeqAccess}};
use serde_json::{Value as J,json};
use crate::{domain::{Scene,Value,prefab::{PrefabAsset,PrefabFile,PrefabVariant,apply_overrides_checked,diff_prefabs_checked},scriptable::ScriptableAsset,semantic::{SemanticIndex,managed_document::OwnerScope,managed_prefab},signals::{event_migration as m,native_event_migration as native}},
infrastructure::{atomic_scene_file,asset_identity::{Index,plain_asset},host_process::ProjectLock}};
use crate::application::semantic_generation::SemanticGenerator;
const MAX_FILE:usize=16*1024*1024;const MAX_TOTAL:usize=128*1024*1024;const MAX_FILES:usize=4096;
const JOURNAL:&str=".cocos-event-migration";
type Bytes=BTreeMap<String,Vec<u8>>;
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Change{pub asset:String,pub before_sha256:String,pub after_sha256:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Report{
    pub version:u32,pub fingerprint:String,pub semantic_fingerprint:String,pub source_files:usize,pub files:usize,
    pub changes:Vec<Change>,pub findings:Vec<m::Finding>,pub blocked:usize,
}
struct Plan{report:Report,before:Bytes,after:Bytes,inventory:BTreeMap<String,String>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
struct Journal{version:u32,transaction:String,review_fingerprint:String,state:String,changes:Vec<Change>}
fn sha(b:&[u8])->String{m::sha(b)}
fn valid_sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
fn read(p:&Path,max:usize)->Result<Vec<u8>,String>{
    let meta=fs::symlink_metadata(p).map_err(|e|format!("{}: {e}",p.display()))?;
    if !meta.is_file()||!plain_asset(&meta)||meta.len()>max as u64{return Err(format!("Invalid/oversized migration input {}",p.display()))}
    let mut out=Vec::new();fs::File::open(p).and_then(|f|f.take(max as u64+1).read_to_end(&mut out)).map_err(|e|e.to_string())?;
    if out.len()>max{return Err("Migration input byte quota".into())}Ok(out)
}
fn plain_dir(p:&Path)->Result<(),String>{
    let m=fs::symlink_metadata(p).map_err(|e|e.to_string())?;
    if !m.is_dir()||!plain_asset(&m){return Err(format!("Not a plain directory: {}",p.display()))}Ok(())
}
fn safe_rel(s:&str)->bool{s.starts_with("assets/")&&s.len()<=2048&&!s.contains(['\\',':','\0'])&&s.split('/').all(|p|!p.is_empty()&&!matches!(p,"."|"..")&&!p.ends_with(['.',' '])&&!p.chars().any(char::is_control))}
fn asset_path(root:&Path,rel:&str)->Result<PathBuf,String>{
    if !safe_rel(rel){return Err("Unsafe migration asset path".into())}let mut p=root.to_path_buf();
    let parts=rel.split('/').collect::<Vec<_>>();
    for (i,n) in parts.iter().enumerate(){p.push(n);if i+1<parts.len(){plain_dir(&p)?}}
    let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
    if !m.is_file()||!plain_asset(&m){return Err("Migration asset must be plain file".into())}Ok(p)
}
fn discover(root:&Path)->Result<Bytes,String>{
    let assets=root.join("assets");plain_dir(&assets)?;
    let mut pending=vec![(assets,0usize)];let mut out=Bytes::new();let mut seen=BTreeSet::new();let mut total=0usize;let mut entries=0usize;
    while let Some((dir,depth))=pending.pop(){if depth>64{return Err("Migration path depth".into())}
        let mut rows=fs::read_dir(&dir).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;rows.sort_by_key(|e|e.file_name());
        for e in rows{
            entries+=1;if entries>100000{return Err("Migration directory entry quota".into())}
            let p=e.path();let meta=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;
            if !plain_asset(&meta){return Err(format!("Migration rejects symlink/reparse point {}",p.display()))}
            let name=e.file_name().to_str().ok_or("Non-Unicode project asset")?.to_owned();
            if name.starts_with('.')||matches!(name.as_str(),"editor"|"node_modules"){continue}
            if meta.is_dir(){pending.push((p,depth+1));continue}
            let ext=p.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(),"scene"|"fire"|"prefab"|"asset"|"json"|"ts"|"js"|"tsx"|"jsx")||name.ends_with(".d.ts"){continue}
            let rel=p.strip_prefix(root).map_err(|_|"Asset escapes project")?.to_str().ok_or("Non-Unicode project path")?.replace('\\',"/");
            if !safe_rel(&rel)||!seen.insert(rel.to_ascii_lowercase()){return Err("Unsafe or case-colliding project migration path".into())}
            let bytes=read(&p,MAX_FILE)?;total=total.checked_add(bytes.len()).ok_or("Migration size overflow")?;
            if total>MAX_TOTAL||out.len()>=MAX_FILES{return Err("Migration project byte/file quota".into())}out.insert(rel,bytes);
        }
    }Ok(out)
}
// Reject duplicate keys before any typed conversion (serde_json::Value alone
// would silently replace the earlier field). Unknown ordinary JSON retained.
struct Unique(J);
impl<'de> Deserialize<'de> for Unique{
    fn deserialize<D:serde::Deserializer<'de>>(d:D)->Result<Self,D::Error>{struct V;impl<'de> Visitor<'de> for V{
        type Value=Unique;
        fn expecting(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"unique bounded JSON")}
        fn visit_bool<E:de::Error>(self,v:bool)->Result<Unique,E>{Ok(Unique(J::Bool(v)))}
        fn visit_i64<E:de::Error>(self,v:i64)->Result<Unique,E>{Ok(Unique(json!(v)))}
        fn visit_u64<E:de::Error>(self,v:u64)->Result<Unique,E>{Ok(Unique(json!(v)))}
        fn visit_f64<E:de::Error>(self,v:f64)->Result<Unique,E>{Ok(Unique(json!(v)))}
        fn visit_str<E:de::Error>(self,v:&str)->Result<Unique,E>{Ok(Unique(J::String(v.into())))}
        fn visit_string<E:de::Error>(self,v:String)->Result<Unique,E>{Ok(Unique(J::String(v)))}
        fn visit_unit<E:de::Error>(self)->Result<Unique,E>{Ok(Unique(J::Null))}
        fn visit_none<E:de::Error>(self)->Result<Unique,E>{Ok(Unique(J::Null))}
        fn visit_seq<A:SeqAccess<'de>>(self,mut a:A)->Result<Unique,A::Error>{let mut out=vec![];while let Some(x)=a.next_element::<Unique>()?{out.push(x.0)}Ok(Unique(J::Array(out)))}
        fn visit_map<A:MapAccess<'de>>(self,mut a:A)->Result<Unique,A::Error>{let mut out=serde_json::Map::new();while let Some((k,v))=a.next_entry::<String,Unique>()?{if out.insert(k,v.0).is_some(){return Err(de::Error::custom("Duplicate migration JSON key"))}}Ok(Unique(J::Object(out)))}
    }d.deserialize_any(V)}
}
fn parse(b:&[u8])->Result<J,String>{serde_json::from_slice::<Unique>(b).map(|x|x.0).map_err(|e|e.to_string())}
fn encode(v:&J)->Result<Vec<u8>,String>{let mut b=serde_json::to_vec_pretty(v).map_err(|e|e.to_string())?;b.push(b'\n');Ok(b)}
fn lossless(original:&J,typed:&J)->bool{
    match(original,typed){
        (J::Object(a),J::Object(b))=>a.iter().all(|(k,v)|b.get(k).map_or(matches!(v,J::Null)||v.as_array().is_some_and(Vec::is_empty)||v.as_object().is_some_and(|o|o.is_empty()),|x|lossless(v,x))),
        (J::Array(a),J::Array(b))=>a.len()==b.len()&&a.iter().zip(b).all(|(x,y)|lossless(x,y)),
        (J::Number(a),J::Number(b))=>a==b||a.as_f64()==b.as_f64(),_=>original==typed
    }
}
fn patch_props(raw:&mut J,old:&BTreeMap<String,Value>,new:&BTreeMap<String,Value>)->Result<(),String>{
    if old==new{return Ok(())}
    let before=serde_json::to_value(old).map_err(|e|e.to_string())?;
    let after=serde_json::to_value(new).map_err(|e|e.to_string())?;
    if !lossless(raw,&before){return Err("Unknown typed property data would be lost; repair explicitly".into())}
    let obj=raw.as_object_mut().ok_or("Component property object missing")?;
    for k in old.keys(){if !new.contains_key(k){obj.remove(k);}}
    for(k,v)in new{if old.get(k)!=Some(v){obj.insert(k.clone(),after[k].clone());}}Ok(())
}
fn patch_nodes(raw:&mut J,old:&Scene,new:&Scene)->Result<(),String>{
    let visit=|row:&mut J|->Result<(),String>{
        let id=row["id"].as_u64().ok_or("Invalid authored Node ID")?;let id=crate::domain::NodeId(id);
        let a=old.node(id).ok_or("Missing old node")?;let b=new.node(id).ok_or("Missing new node")?;
        let comps=row["components"].as_array_mut().ok_or("Missing component array")?;
        if comps.len()!=a.components.len()||a.components.len()!=b.components.len(){return Err("Migration changed topology".into())}
        for(c,(before,after))in comps.iter_mut().zip(a.components.iter().zip(&b.components)){if before.id!=after.id||c["id"]!=before.id.0{return Err("Component identity changed".into())}patch_props(&mut c["props"],&before.props,&after.props)?;}Ok(())
    };
    match raw{J::Object(o)=>for n in o.values_mut(){visit(n)?},J::Array(a)=>for n in a{visit(n)?},_=>return Err("Unknown authored node table".into())}Ok(())
}
fn merge(all:&mut Vec<m::Finding>,used:&mut BTreeSet<usize>,x:m::Migration){all.extend(x.findings);used.extend(x.used)}
fn source_sites(s:&str)->Vec<(usize,String)>{
    // Bounded conservative token inventory; no execution, comments/string
    // text are not method references. Review exact hash for unrelated types.
    let b=s.as_bytes();let mut i=0;let mut line=1;let mut hits=vec![];
    while i<b.len()&&hits.len()<256{
        if b[i]==b'\n'{line+=1;i+=1;continue}
        if b.get(i..i+2)==Some(b"//"){while i<b.len()&&b[i]!=b'\n'{i+=1}continue}
        if b.get(i..i+2)==Some(b"/*"){i+=2;while i<b.len()&&b.get(i..i+2)!=Some(b"*/"){if b[i]==b'\n'{line+=1}i+=1}i=(i+2).min(b.len());continue}
        if matches!(b[i],b'\''|b'"'|b'`'){let q=b[i];i+=1;let start=i;let at=line;while i<b.len()&&b[i]!=q{if b[i]==b'\\'{i=(i+2).min(b.len());continue}if b[i]==b'\n'{line+=1}i+=1}
            if s.get(start..i).is_some_and(|x|matches!(x,"cc.ClickEvent"|"cc.EventHandler")){hits.push((at,"native callback type string".into()))}
            if q==b'`'&&s.get(start..i).is_some_and(|x|x.contains("${")&&["EventHandler","ClickEvent","emitEvents"].iter().any(|k|x.contains(k))){hits.push((at,"template expression callback".into()))}
            i=(i+1).min(b.len());continue
        }
        if b[i].is_ascii_alphabetic()||matches!(b[i],b'_'|b'$'){let start=i;i+=1;while i<b.len()&&(b[i].is_ascii_alphanumeric()||matches!(b[i],b'_'|b'$')){i+=1}
            let token=&s[start..i];if matches!(token,"EventHandler"|"ClickEvent"|"emitEvents"|"serializedClickSignals"|"emitSerializedButtonSignals"){hits.push((line,token.into()))}
        }else{i+=1}
    }hits
}
pub(crate) fn reject_retired_source_copy(asset:&str,source:&str)->Result<(),String>{
    let tokens=source_sites(source);
    let has=|name:&str|tokens.iter().any(|(_,t)|t==name);
    let engine_import=source.contains("'cc'")||source.contains("\"cc\"")||source.contains("Component.EventHandler")||source.contains("cc.EventHandler");
    if has("native callback type string")||has("serializedClickSignals")||has("emitSerializedButtonSignals")
        ||(has("EventHandler")||has("ClickEvent"))&&(engine_import||has("emitEvents")){
        return Err(format!("{asset}: EV8 retired Cocos callback source; migrate to SerializableEvent before Build"));
    }Ok(())
}
fn source_report(asset:&str,b:&[u8],repairs:&m::Repairs,findings:&mut Vec<m::Finding>,reviewed:&mut BTreeSet<String>)->Result<(),String>{
    let s=std::str::from_utf8(b).map_err(|_|"Invalid source UTF-8")?;let sites=source_sites(s);if sites.is_empty(){return Ok(())}
    let digest=sha(b);let approved=repairs.reviewed_sources.get(asset)==Some(&digest);
    if approved{reviewed.insert(asset.into());}
    for (line,token) in sites{findings.push(m::finding(asset,0,&format!("line {line}"),None,Some(digest.clone()),if approved{"reviewed-source"}else{"blocked"},format!("{token}: migrate typed declaration and invoke call site in IDE, or review unrelated use by exact file hash"),vec![]))}
    Ok(())
}
fn legacy_marker(v:&J,depth:usize)->bool{
    if depth>64{return true}
    match v{J::Object(o)=>v["__type__"].as_str().is_some_and(|x|matches!(x,"cc.ClickEvent"|"cc.EventHandler"|"cc.SerializedSignalBinding"))||
        (v["t"]=="object"&&v["v"]["type_id"].as_str().is_some_and(|x|matches!(x,"cc.ClickEvent"|"cc.EventHandler"|"Component.EventHandler"|"EventHandler"|"cocos.SerializedSignalBinding.v1")))||
        o.values().any(|x|legacy_marker(x,depth+1)),J::Array(a)=>a.iter().any(|x|legacy_marker(x,depth+1)),_=>false}
}
fn scene_from(raw:&J)->Result<Scene,String>{let s:Scene=serde_json::from_value(raw.clone()).map_err(|e|e.to_string())?;s.validate_loaded_graph()?;Ok(s)}
fn prefab_scene(p:&PrefabAsset)->Result<Scene,String>{let s=Scene::from_prefab("EV7 prefab",p.root,p.nodes.clone())?;s.validate_loaded_graph()?;Ok(s)}
fn restored_links(mut a:PrefabAsset,v:&PrefabVariant)->PrefabAsset{
    for added in &v.overrides.added{for old in &added.nodes{if let Some(n)=a.nodes.iter_mut().find(|n|n.id==old.id){n.prefab=old.prefab.clone();}}}a
}
struct Prefabs<'a>{index:&'a SemanticIndex,repairs:&'a m::Repairs,files:BTreeMap<String,(PrefabFile,J)>,uuids:BTreeMap<String,String>,original:BTreeMap<String,PrefabAsset>,migrated:BTreeMap<String,PrefabAsset>,out:Bytes,findings:Vec<m::Finding>,used:BTreeSet<usize>}
impl Prefabs<'_>{
    fn resolve(&mut self,asset:&str,visiting:&mut BTreeSet<String>)->Result<(),String>{
        if self.migrated.contains_key(asset){return Ok(())}
        if visiting.len()>=64||!visiting.insert(asset.into()){return Err("Prefab variant dependency cycle/depth".into())}
        let (file,mut raw)=self.files.get(asset).ok_or("Missing prefab source")?.clone();
        let (old,base)=match &file{
            PrefabFile::Prefab(p)=>(p.clone(),None),
            PrefabFile::Variant(v)=>{let path=self.uuids.get(&v.base).ok_or("Missing exact variant base UUID")?.clone();self.resolve(&path,visiting)?;
                let old=restored_links(apply_overrides_checked(&self.original[&path],&v.overrides)?,v);(old,Some(path))},
        };
        let mut new=prefab_scene(&old)?;let prev=new.clone();
        // Reuse an explicitly reviewed inherited row repair only when the
        // same exact old row digest/owner/field is unchanged. Variant-specific
        // repair wins; inherited failures still block the transaction.
        let mut local=self.repairs.clone();if let Some(base_path)=&base{
            for (i,r) in self.repairs.rows.iter().enumerate(){if &r.asset==base_path&&!local.rows.iter().any(|q|q.asset==asset&&q.owner==r.owner&&q.field==r.field&&q.row==r.row){
                let old_value=prev.nodes().flat_map(|n|&n.components).find(|c|c.id.0==r.owner).and_then(|c|c.props.get(&r.field)).and_then(|v|if let Value::Array(a)=v{a.get(r.row)}else{None});
                if old_value.and_then(|v|m::value_hash(v).ok()).as_deref()==Some(&r.legacy_sha256){let mut q=r.clone();q.asset=asset.into();local.rows.push(q);self.used.insert(i);}
            }}
        }
        let mut x=m::migrate_scene(self.index,asset,&mut new,&local);x.used.retain(|i|*i<self.repairs.rows.len());
        let changed=x.changed;merge(&mut self.findings,&mut self.used,x);
        let (_,nodes)=new.prefab_parts();let next=PrefabAsset{kind:old.kind.clone(),root:new.root,nodes};
        if changed||base.as_ref().is_some_and(|b|self.original[b]!=self.migrated[b]){
            managed_prefab::validate_scope(&next.nodes)?;
            match file{
                PrefabFile::Prefab(_)=>patch_nodes(&mut raw["nodes"],&prev,&new)?,
                PrefabFile::Variant(mut v)=>{
                    let base=&self.migrated[base.as_ref().unwrap()];let before=serde_json::to_value(&v.overrides).map_err(|e|e.to_string())?;
                    if raw.get("overrides").is_some()&&!lossless(&raw["overrides"],&before){return Err("Unknown variant override fields; no loss permitted".into())}
                    v.overrides=diff_prefabs_checked(base,&next)?;
                    let round=restored_links(apply_overrides_checked(base,&v.overrides)?,&v);
                    let mut a=round.nodes.clone();let mut b=next.nodes.clone();a.sort_by_key(|n|n.id);b.sort_by_key(|n|n.id);
                    if a!=b||round.root!=next.root{return Err("Variant roundtrip differs; explicit repair required".into())}
                    raw["overrides"]=serde_json::to_value(&v.overrides).map_err(|e|e.to_string())?;
                }
            }
            self.out.insert(asset.into(),encode(&raw)?);
        }
        self.original.insert(asset.into(),old);self.migrated.insert(asset.into(),next);visiting.remove(asset);Ok(())
    }
}
fn argument_order_equal(a:&[crate::domain::signals::serializable_event::Argument],b:&[crate::domain::signals::serializable_event::Argument])->bool{
    let normalize=|v:&[crate::domain::signals::serializable_event::Argument]|{
        let mut values=v.iter().map(|x|serde_json::to_value(x).unwrap_or(J::Null)).collect::<Vec<_>>();
        values.sort_by(|a,b|a["parameterId"].as_str().cmp(&b["parameterId"].as_str()));values
    };normalize(a)==normalize(b)
}
fn already_migrated(raw:&[u8],r:&m::Repair)->bool{
    let Ok(v)=parse(raw)else{return false};let id=m::binding_id(r.owner,&r.field,r.row,&r.legacy_sha256);
    fn visit(v:&J,id:&str,r:&m::Repair,depth:usize,count:&mut usize){
        if depth>64||*count>1{return}
        if v["t"]=="event"{if let Ok(doc)=serde_json::from_value::<crate::domain::signals::serializable_event::Document>(v["v"].clone()){
            for b in doc.bindings{if b.listener_id==id&&b.target==r.target&&b.method.id==r.method_id&&argument_order_equal(&b.arguments,&r.arguments){*count+=1}}
        }return}
        match v{J::Object(o)=>for(k,x)in o{
            if k==crate::domain::semantic::managed_authoring::SLOT||k=="_managedGraphDocument"{
                let text=if k=="_managedGraphDocument"{x.as_str()}else{x["v"].as_str()};
                if let Some(text)=text{if let Ok(y)=parse(text.as_bytes()){visit(&y,id,r,depth+1,count)}}
            }else{visit(x,id,r,depth+1,count)}
        },J::Array(a)=>for x in a{visit(x,id,r,depth+1,count)},_=>()}
    }
    let mut count=0;visit(&v,&id,r,0,&mut count);count==1
}
fn plan(root:&Path,index:&SemanticIndex,semantic_fingerprint:&str,repairs:&m::Repairs)->Result<Plan,String>{
    if !valid_sha(semantic_fingerprint)||!index.binding_ready()||index.event_catalog().is_none(){return Err("Fresh checked EV2/EV3 catalogue required".into())}
    if repairs.rows.len()>10000||repairs.fields.len()>1024||repairs.reviewed_sources.len()>MAX_FILES{return Err("Repair quota".into())}
    let files=discover(root)?;let identity=Index::load(root)?;
    let mut prefabs=Prefabs{index,repairs,files:BTreeMap::new(),uuids:BTreeMap::new(),original:BTreeMap::new(),migrated:BTreeMap::new(),out:Bytes::new(),findings:vec![],used:BTreeSet::new()};
    let mut findings=vec![];let mut used=BTreeSet::new();let mut reviewed=BTreeSet::new();let mut after=Bytes::new();let mut source_files=0;
    for (asset,b) in &files{
        let ext=asset.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        if matches!(ext.as_str(),"ts"|"js"|"tsx"|"jsx"){source_files+=1;source_report(asset,b,repairs,&mut findings,&mut reviewed)?;continue}
        let result=(||->Result<(),String>{
            let mut raw=match parse(b){Ok(x)=>x,Err(e)=>{if matches!(ext.as_str(),"scene"|"fire"|"prefab")||b.windows(13).any(|w|w==b"cc.ClickEvent"){return Err(e)}else{return Ok(())}}};
            if raw.is_array(){
                if raw[0]["__type__"]=="cc.SceneAsset"||raw[0]["__type__"]=="cc.Prefab"{
                    if !legacy_marker(&raw,0)&&crate::domain::signals::retired_admission::reject_json(&raw).is_ok(){return Ok(())}
                    let (next,x)=native::migrate(index,asset,raw.as_array().unwrap(),repairs)?;let changed=x.changed;merge(&mut findings,&mut used,x);if changed{after.insert(asset.clone(),encode(&J::Array(next))?);}
                }else if legacy_marker(&raw,0){return Err("Unsupported legacy native asset root".into())}return Ok(())
            }
            if ext=="prefab"{
                let text=std::str::from_utf8(b).map_err(|_|"Invalid prefab UTF-8")?;
                let f=PrefabFile::from_json(text)?;let uuid=identity.resolve(&format!("db://{asset}"))?;
                if prefabs.uuids.insert(uuid,asset.clone()).is_some(){return Err("Ambiguous prefab UUID".into())}
                prefabs.files.insert(asset.clone(),(f,raw));return Ok(())
            }
            if matches!(ext.as_str(),"scene"|"fire"){
                let old=scene_from(&raw)?;let mut new=old.clone();let x=m::migrate_scene(index,asset,&mut new,repairs);let changed=x.changed;
                merge(&mut findings,&mut used,x);if changed{managed_prefab::validate_scope(&new.prefab_parts().1)?;patch_nodes(&mut raw["nodes"],&old,&new)?;after.insert(asset.clone(),encode(&raw)?);}return Ok(())
            }
            if ext=="asset"&&raw.get("__type__").is_some()&&raw.get("props").is_some(){
                let old:ScriptableAsset=serde_json::from_value(raw.clone()).map_err(|e|e.to_string())?;let mut props=old.props.clone();
                let x=m::migrate_owner(index,&m::Topology::default(),asset,0,&old.type_id,OwnerScope::Asset,&mut props,repairs);let changed=x.changed;merge(&mut findings,&mut used,x);
                if changed{patch_props(&mut raw["props"],&old.props,&props)?;after.insert(asset.clone(),encode(&raw)?);}return Ok(())
            }
            if legacy_marker(&raw,0){return Err("Legacy callbacks in unsupported/nested asset format; explicit source repair".into())}
            Ok(())
        })();if let Err(e)=result{findings.push(m::finding(asset,0,"asset",None,None,"blocked",e,vec![]))}
    }
    let paths=prefabs.files.keys().cloned().collect::<Vec<_>>();for asset in paths{if let Err(e)=prefabs.resolve(&asset,&mut BTreeSet::new()){findings.push(m::finding(&asset,0,"variant",None,None,"blocked",e,vec![]));}}
    after.extend(prefabs.out);findings.extend(prefabs.findings);used.extend(prefabs.used);
    for(i,r)in repairs.rows.iter().enumerate(){if !used.contains(&i)&&!files.get(&r.asset).is_some_and(|b|already_migrated(b,r))&&!prefabs.original.get(&r.asset).and_then(|p|serde_json::to_vec(p).ok()).is_some_and(|b|already_migrated(&b,r)){findings.push(m::finding(&r.asset,r.owner,&r.field,Some(r.row),Some(r.legacy_sha256.clone()),"blocked","Unused/stale repair row; regenerate reviewed plan",vec![]));}}
    for (path,digest) in &repairs.reviewed_sources{if !reviewed.contains(path){findings.push(m::finding(path,0,"source",None,Some(digest.clone()),"blocked","Unused/stale source review hash",vec![]));}}
    let mut before=Bytes::new();let mut changes=vec![];
    after.retain(|k,b|files.get(k).is_some_and(|v|v!=b));
    for(p,b)in &after{let a=&files[p];before.insert(p.clone(),a.clone());changes.push(Change{asset:p.clone(),before_sha256:sha(a),after_sha256:sha(b)});}
    let mut inventory=files.iter().map(|(p,b)|(p.clone(),sha(b))).collect::<BTreeMap<_,_>>();
    let id_file=root.join("settings/asset-identities.json");if id_file.exists(){inventory.insert("settings/asset-identities.json".into(),sha(&read(&id_file,4*1024*1024)?));}
    let blocked=findings.iter().filter(|f|f.status=="blocked").count();
    let fingerprint=sha(&serde_json::to_vec(&(semantic_fingerprint,repairs,&inventory,&changes,&findings)).map_err(|e|e.to_string())?);
    Ok(Plan{report:Report{version:1,fingerprint,semantic_fingerprint:semantic_fingerprint.into(),source_files,files:files.len(),changes,findings,blocked},before,after,inventory})
}
fn recheck(root:&Path,p:&Plan)->Result<(),String>{
    let files=discover(root)?;let mut inventory=files.iter().map(|(k,b)|(k.clone(),sha(b))).collect::<BTreeMap<_,_>>();
    let id=root.join("settings/asset-identities.json");if id.exists(){inventory.insert("settings/asset-identities.json".into(),sha(&read(&id,4*1024*1024)?));}
    if inventory!=p.inventory{return Err("Project input changed since review; dry-run again".into())}Ok(())
}
fn journal_root(root:&Path)->Result<PathBuf,String>{
    let p=root.join(JOURNAL);if !p.exists(){fs::create_dir(&p).map_err(|e|e.to_string())?;}plain_dir(&p)?;Ok(p)
}
fn save_manifest(dir:&Path,j:&Journal,exclusive:bool)->Result<(),String>{atomic_scene_file::publish(&dir.join("journal.json"),&serde_json::to_vec_pretty(j).map_err(|e|e.to_string())?,exclusive,||Ok(()))}
fn backup_path(dir:&Path,side:&str,rel:&str,create:bool)->Result<PathBuf,String>{
    if !safe_rel(rel){return Err("Unsafe backup path".into())}let mut p=dir.join(side);if create&&!p.exists(){fs::create_dir(&p).map_err(|e|e.to_string())?;}plain_dir(&p)?;
    let parts=rel.split('/').collect::<Vec<_>>();for(i,n)in parts.iter().enumerate(){p.push(n);if i+1<parts.len(){if create&&!p.exists(){fs::create_dir(&p).map_err(|e|e.to_string())?;}plain_dir(&p)?}}
    Ok(p)
}
fn write_backup(path:&Path,b:&[u8])->Result<(),String>{let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())}
fn replace(root:&Path,rel:&str,expected:&[u8],next:&[u8])->Result<(),String>{
    let p=asset_path(root,rel)?;atomic_scene_file::publish(&p,next,false,||{if read(&asset_path(root,rel)?,MAX_FILE)?!=expected{return Err(format!("Stale migration asset {rel}"))}Ok(())})
}
fn commit_plan(root:&Path,p:Plan,expected:&str,check:impl FnOnce()->Result<(),String>)->Result<String,String>{
    commit_plan_with(root,p,expected,check,replace)
}
fn commit_plan_with(root:&Path,p:Plan,expected:&str,check:impl FnOnce()->Result<(),String>,mut write:impl FnMut(&Path,&str,&[u8],&[u8])->Result<(),String>)->Result<String,String>{
    if expected!=p.report.fingerprint||p.report.blocked!=0{return Err("Review fingerprint differs or unresolved findings; no assets changed".into())}
    if p.after.is_empty(){return Ok("no-changes".into())}
    let jroot=journal_root(root)?;let _lock=ProjectLock::acquire(jroot.join(".lock"))?;
    recheck(root,&p)?;check()?;
    let mut transaction=p.report.fingerprint.clone();
    if jroot.join(&transaction).exists(){let mut nonce=[0u8;16];getrandom::fill(&mut nonce).map_err(|_|"Migration journal entropy unavailable")?;
        let mut seed=transaction.as_bytes().to_vec();seed.extend(nonce);transaction=sha(&seed);}
    let dir=jroot.join(&transaction);fs::create_dir(&dir).map_err(|e|format!("Cannot create exclusive migration journal: {e}"))?;
    let mut j=Journal{version:1,transaction:transaction.clone(),review_fingerprint:p.report.fingerprint.clone(),state:"prepared".into(),changes:p.report.changes.clone()};
    for c in &j.changes{write_backup(&backup_path(&dir,"before",&c.asset,true)?,&p.before[&c.asset])?;write_backup(&backup_path(&dir,"after",&c.asset,true)?,&p.after[&c.asset])?;}
    save_manifest(&dir,&j,true)?;
    recheck(root,&p)?;
    let mut done=vec![];
    for c in &j.changes{
        if let Err(e)=write(root,&c.asset,&p.before[&c.asset],&p.after[&c.asset]){
            let mut errors=vec![];for rel in done.iter().rev(){let rel:&String=rel;if let Err(e)=replace(root,rel,&p.after[rel],&p.before[rel]){errors.push(e)}}
            if errors.is_empty(){j.state="rolled-back".into();save_manifest(&dir,&j,false)?;return Err(format!("EV7 rolled back: {e}"))}
            return Err(format!("EV7 recovery required in transaction {transaction}: {e}; {}",errors.join("; ")))
        }done.push(c.asset.clone());
    }
    j.state="committed".into();save_manifest(&dir,&j,false)?;Ok(transaction)
}
/// Undo or recover only exact before/after bytes in an existing journal.
/// Refuse conflicts, never overwrite a user's later save. Keeps backups.
pub fn undo(root:&Path,tx:&str)->Result<usize,String>{
    if !valid_sha(tx){return Err("Invalid EV7 transaction ID".into())}
    let jroot=journal_root(root)?;let _lock=ProjectLock::acquire(jroot.join(".lock"))?;let dir=jroot.join(tx);plain_dir(&dir)?;
    let mut j:Journal=serde_json::from_value(parse(&read(&dir.join("journal.json"),MAX_FILE)?)?).map_err(|e|e.to_string())?;
    if j.version!=1||j.transaction!=tx||!valid_sha(&j.review_fingerprint)||!matches!(j.state.as_str(),"prepared"|"committed"|"rolled-back")||j.changes.len()>MAX_FILES{return Err("Invalid migration journal".into())}
    let mut rows=vec![];let mut seen=BTreeSet::new();let mut total=0usize;
    for c in &j.changes{
        if !seen.insert(c.asset.clone()){return Err("Duplicate journal asset".into())}
        let b=read(&backup_path(&dir,"before",&c.asset,false)?,MAX_FILE)?;let a=read(&backup_path(&dir,"after",&c.asset,false)?,MAX_FILE)?;
        total+=a.len()+b.len();if total>MAX_TOTAL*2||sha(&b)!=c.before_sha256||sha(&a)!=c.after_sha256{return Err("Journal backup integrity check failed".into())}
        let current=read(&asset_path(root,&c.asset)?,MAX_FILE)?;
        if current!=a&&current!=b{return Err(format!("Undo conflict: {} changed after migration",c.asset))}
        if current==a{if j.state=="rolled-back"{return Err("Journal was already rolled back; do not undo a newer transaction".into())}rows.push((c.asset.clone(),a,b));}
    }
    let mut done=vec![];
    for (rel,a,b) in &rows{if let Err(e)=replace(root,rel,a,b){
        let mut errors=vec![];for i in done.iter().rev(){let (r,a,b):&(String,Vec<u8>,Vec<u8>)=&rows[*i];if let Err(e)=replace(root,r,b,a){errors.push(e)}}return Err(format!("Undo interrupted: {e}; original journal retained; {}",errors.join("; ")))
    }done.push(done.len());}
    j.state="rolled-back".into();save_manifest(&dir,&j,false)?;Ok(rows.len())
}
pub fn dry_run(root:&Path,g:&dyn SemanticGenerator,repairs:&m::Repairs)->Result<Report,String>{
    let snap=g.generate(root)?;let p=plan(root,&snap.index,&snap.fingerprint,repairs)?;
    if !g.is_current(root,&snap.fingerprint)?{return Err("Semantic source changed during migration review".into())}Ok(p.report)
}
pub fn apply(root:&Path,g:&dyn SemanticGenerator,repairs:&m::Repairs,fingerprint:&str)->Result<String,String>{
    let snap=g.generate(root)?;let p=plan(root,&snap.index,&snap.fingerprint,repairs)?;
    commit_plan(root,p,fingerprint,||if g.is_current(root,&snap.fingerprint)?{Ok(())}else{Err("Semantic snapshot changed before Apply".into())})
}
pub fn cli(args:&[String])->Result<String,String>{
    let command=args.get(2).map(String::as_str).ok_or("Usage: --event-migration plan <project> [repairs.json] | apply <project> <reviewFingerprint> [repairs.json] | undo <project> <transaction>")?;
    let root=fs::canonicalize(args.get(3).ok_or("Project directory required")?).map_err(|e|e.to_string())?;plain_dir(&root)?;
    if command=="undo"&&args.len()==5{return serde_json::to_string(&json!({"restored":undo(&root,&args[4])?})).map_err(|e|e.to_string())}
    let repair_file=match command{"plan" if (4..=5).contains(&args.len())=>args.get(4),"apply" if (5..=6).contains(&args.len())=>args.get(5),_=>return Err("Invalid EV7 migration command".into())};
    let repairs:m::Repairs=if let Some(p)=repair_file{serde_json::from_value(parse(&read(Path::new(p),MAX_FILE)?)?).map_err(|e|e.to_string())?}else{Default::default()};
    let g=crate::infrastructure::semantic_generator::NodeSemanticGenerator::from_host_environment()?.preview_only();
    if command=="plan"{serde_json::to_string_pretty(&dry_run(&root,&g,&repairs)?).map_err(|e|e.to_string())}
    else{serde_json::to_string(&json!({"transaction":apply(&root,&g,&repairs,&args[4])?})).map_err(|e|e.to_string())}
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::domain::{Component,ComponentId,NodeId,signals::serializable_event as ev,semantic::{SemanticDocument,managed_authoring::SLOT}};
    use crate::infrastructure::host_process::RunDirectory;
    fn component(s:&mut Scene,n:NodeId,class:&str,props:BTreeMap<String,Value>)->u64{let id=s.alloc_id();s.node_mut(n).unwrap().components.push(Component{id:ComponentId(id),type_id:class.into(),enabled:true,props});id}
    fn click(target:NodeId,handler:&str,custom:&str)->Value{Value::Object{type_id:"cc.ClickEvent".into(),fields:BTreeMap::from([("target".into(),Value::Node(Some(target))),("_componentId".into(),Value::String("EV3.Receiver".into())),("handler".into(),Value::String(handler.into())),("customEventData".into(),Value::String(custom.into()))])}}
    fn scene(custom:bool)->(Scene,u64,u64){
        let mut s=Scene::new("Legacy");let r=s.root;
        let src=s.create_node(r,"Button",None).unwrap();let target=s.create_node(r,"Receiver",None).unwrap();
        let t=component(&mut s,target,"EV3.Receiver",BTreeMap::new());let c=component(&mut s,src,"cc.Button",BTreeMap::from([("clickEvents".into(),Value::Array(vec![click(target,if custom{"Text"}else{"Ping"},if custom{"original"}else{""})])),("interactable".into(),Value::Bool(true))]));
        (s,c,t)
    }
    fn snapshot()->SemanticIndex{
        let fixture=PathBuf::from(std::env::var_os("COCOS_EV7_FIXTURE").unwrap());
        SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(&fs::read(fixture.join("ev3-semantic.json")).unwrap()).unwrap()).unwrap()
    }
    struct Fresh{index:SemanticIndex}
    impl SemanticGenerator for Fresh{
        fn generate(&self,_:&Path)->Result<crate::application::semantic_generation::GeneratedSemanticSnapshot,String>{Ok(crate::application::semantic_generation::GeneratedSemanticSnapshot{index:self.index.clone(),bindings_source:String::new(),fingerprint:"1".repeat(64)})}
        fn is_current(&self,_:&Path,_:&str)->Result<bool,String>{Ok(true)}
    }
    fn fixture(root:&Path,name:&str,raw:&[u8]){let p=root.join(name);fs::create_dir_all(p.parent().unwrap()).unwrap();fs::write(p,raw).unwrap();}
    #[test]fn ev7_project_migration_source_inventory_duplicate_json_and_stale_repairs(){
        assert!(parse(br#"{"a":1,"a":2}"#).is_err());
        assert_eq!(source_sites("// EventHandler\nconst s='emitEvents';\nComponent.EventHandler.emitEvents(this.a);").len(),2);
        assert_eq!(source_sites("const s='cc.ClickEvent';").len(),1);
        assert!(reject_retired_source_copy("a.ts","import { EventHandler } from 'cc';").is_err());
        assert!(reject_retired_source_copy("a.ts","// Component.EventHandler.emitEvents()").is_ok());
        assert!(safe_rel("assets/game.scene"));assert!(!safe_rel("assets/../game.scene"));
        let raw=br#"{"a":3,"unknown":{"q":2}}"#;assert_eq!(parse(raw).unwrap()["unknown"]["q"],2);
    }
    #[test]
    #[ignore="requires actual checked EV3/EV7 TypeScript semantic fixture"]
    fn ev7_project_migration_full_transaction(){
        let index=snapshot();let g=Fresh{index:index.clone()};let run=RunDirectory::create().unwrap();let root=&run.0;
        let (old,c,t)=scene(true);let mut orig=serde_json::to_value(&old).unwrap();orig["unrelated"]=json!({"noLoss":[3,"x"]});
        let bytes=encode(&orig).unwrap();fixture(root,"assets/main.scene",&bytes);
        let (other,_,_)=scene(false);fixture(root,"assets/other.scene",&serde_json::to_vec(&other).unwrap());
        let mut empty=other.clone();let owner=empty.nodes().find(|n|n.name=="Button").unwrap().id;
        empty.node_mut(owner).unwrap().components[0].props.insert("clickEvents".into(),Value::Array(vec![]));
        let empty_bytes=serde_json::to_vec(&empty).unwrap();fixture(root,"assets/empty.scene",&empty_bytes);

        let mut p=PrefabAsset{kind:"prefab".into(),root:other.root,nodes:other.prefab_parts().1};p.nodes.iter_mut().find(|n|n.name=="Button").unwrap().name="Base Button".into();
        fixture(root,"assets/base.prefab",&serde_json::to_vec(&p).unwrap());
        let mut variant_target=p.clone();variant_target.nodes.iter_mut().find(|n|n.name=="Base Button").unwrap().name="Variant Button".into();
        let ov=crate::domain::prefab::diff_prefabs(&p,&variant_target);
        let variant=PrefabVariant::new(&crate::domain::asset::uuid_for_url("db://assets/base.prefab"),"db://assets/base.prefab",ov);
        fixture(root,"assets/variant.prefab",&serde_json::to_vec(&variant).unwrap());
        let custom_field=Value::Array(vec![Value::Object{type_id:"cc.ClickEvent".into(),fields:BTreeMap::from([("target".into(),Value::Node(None)),("handler".into(),Value::String("Old".into())),("customEventData".into(),Value::String("asset old".into()))])}]);
        let so=ScriptableAsset{type_id:"EV3.Config".into(),props:BTreeMap::from([("legacyChange".into(),custom_field.clone())])};fixture(root,"assets/config.asset",so.to_json().as_bytes());
        let (mut custom,_,_)=scene(false);let src=custom.nodes().find(|n|n.name=="Button").unwrap().id;
        let target=custom.nodes().find(|n|n.name=="Receiver").unwrap().id;
        let owner=custom.node_mut(src).unwrap().components.first_mut().unwrap();owner.type_id="EV7.Owner".into();
        owner.props=BTreeMap::from([("handlers".into(),Value::Array(vec![click(target,"Ping","")]))]);
        fixture(root,"assets/custom.scene",&serde_json::to_vec(&custom).unwrap());
        let mut rs=m::Repairs{fields:vec![m::CustomField{host:"EV3.Config".into(),legacy_field:"legacyChange".into(),event_field:"changed".into()},m::CustomField{host:"EV7.Owner".into(),legacy_field:"handlers".into(),event_field:"changed".into()}],..Default::default()};
        let report=dry_run(root,&g,&rs).unwrap();assert!(report.blocked>=2);assert_eq!(fs::read(root.join("assets/main.scene")).unwrap(),bytes);assert!(!root.join(JOURNAL).exists());
        let row=report.findings.iter().find(|f|f.asset=="assets/main.scene"&&f.owner==c&&f.row==Some(0)).unwrap();
        let text=index.event_catalog().unwrap().candidates("EV3.Receiver",ev::TargetKind::Component).into_iter().find(|m|m.name=="Text").unwrap();
        rs.rows.push(m::Repair{asset:"assets/main.scene".into(),owner:c,field:"clickEvents".into(),row:0,legacy_sha256:row.legacy_sha256.clone().unwrap(),target:ev::Target{kind:ev::TargetKind::Component,id:format!("component:{t}")},method_id:text.method.id.clone(),arguments:vec![ev::Argument::Constant{parameter_id:text.method.parameters[0].id.clone(),value:ev::Scalar::String("original".into())}]});
        let row=report.findings.iter().find(|f|f.asset=="assets/config.asset"&&f.row==Some(0)).unwrap();
        let method=index.event_catalog().unwrap().candidates("EV3.Service",ev::TargetKind::Static).into_iter().find(|m|m.name=="Show").unwrap();
        rs.rows.push(m::Repair{asset:"assets/config.asset".into(),owner:0,field:"legacyChange".into(),row:0,legacy_sha256:row.legacy_sha256.clone().unwrap(),target:ev::Target{kind:ev::TargetKind::Static,id:"EV3.Service".into()},method_id:method.method.id.clone(),arguments:vec![ev::Argument::Constant{parameter_id:method.method.parameters[0].id.clone(),value:ev::Scalar::String("asset old".into())}]});
        let report=dry_run(root,&g,&rs).unwrap();assert_eq!(report.blocked,0,"{:?}",report.findings);assert!(report.changes.len()>=5);
        let report2=dry_run(root,&g,&rs).unwrap();assert_eq!(report.fingerprint,report2.fingerprint);
        fixture(root,"assets/later.json",b"{}");assert!(apply(root,&g,&rs,&report.fingerprint).is_err());fs::remove_file(root.join("assets/later.json")).unwrap();
        let tx=apply(root,&g,&rs,&report.fingerprint).unwrap();assert_eq!(tx,report.fingerprint);
        let saved=parse(&fs::read(root.join("assets/main.scene")).unwrap()).unwrap();assert_eq!(saved["unrelated"],orig["unrelated"]);
        let s=scene_from(&saved).unwrap();let button=s.nodes().flat_map(|n|&n.components).find(|x|x.id.0==c).unwrap();assert!(button.props.contains_key(SLOT));assert!(!button.props.contains_key("clickEvents"));
        let after=fs::read(root.join("assets/main.scene")).unwrap();
        let empty_new:Scene=serde_json::from_slice(&fs::read(root.join("assets/empty.scene")).unwrap()).unwrap();
        let empty_button=empty_new.nodes().find(|n|n.name=="Button").unwrap().component("cc.Button").unwrap();
        assert!(!empty_button.props.contains_key(SLOT)&&!empty_button.props.contains_key("clickEvents"),"EV8 empty legacy field cleanup should not create a managed carrier");

        let rerun=dry_run(root,&g,&rs).unwrap();assert_eq!(rerun.blocked,0,"{:?}",rerun.findings);assert!(rerun.changes.is_empty());
        fixture(root,"assets/main.scene",b"later edit");assert!(undo(root,&tx).is_err());assert_eq!(fs::read(root.join("assets/main.scene")).unwrap(),b"later edit");
        fixture(root,"assets/main.scene",&after);assert!(undo(root,&tx).unwrap()>=5);assert_eq!(fs::read(root.join("assets/main.scene")).unwrap(),bytes);assert_eq!(undo(root,&tx).unwrap(),0);assert_eq!(fs::read(root.join("assets/empty.scene")).unwrap(),empty_bytes);
        let again=apply(root,&g,&rs,&report.fingerprint).unwrap();assert_ne!(again,tx);assert!(undo(root,&tx).is_err());assert!(undo(root,&again).unwrap()>=5);
        let run=RunDirectory::create().unwrap();let r=&run.0;fixture(r,"assets/a.scene",&serde_json::to_vec(&other).unwrap());fixture(r,"assets/b.scene",&serde_json::to_vec(&other).unwrap());
        let p=plan(r,&index,&"1".repeat(64),&Default::default()).unwrap();assert_eq!(p.report.blocked,0);let fingerprint=p.report.fingerprint.clone();let mut n=0;
        assert!(commit_plan_with(r,p,&fingerprint,||Ok(()),|root,rel,b,a|{n+=1;if n==2{Err("injected second publication failure".into())}else{replace(root,rel,b,a)}}).is_err());
        assert_eq!(fs::read(r.join("assets/a.scene")).unwrap(),serde_json::to_vec(&other).unwrap());assert_eq!(fs::read(r.join("assets/b.scene")).unwrap(),serde_json::to_vec(&other).unwrap());
    }
    #[test]
    #[ignore="requires generated native EV7 fixture and actual trusted Node semantic host"]
    fn ev7_actual_semantic_preview_and_native_apply(){
        let fixture_dir=PathBuf::from(std::env::var_os("COCOS_EV7_FIXTURE").unwrap());
        let run=RunDirectory::create().unwrap();let root=&run.0;
        let project=fixture_dir.join("ev5-project");
        for e in fs::read_dir(project.join("assets")).unwrap(){let e=e.unwrap();if e.file_type().unwrap().is_file(){fixture(root,&format!("assets/{}",e.file_name().to_str().unwrap()),&fs::read(e.path()).unwrap());}}
        for name in ["tsconfig.json","cc-features.d.ts","cc-native.d.ts"]{fixture(root,name,&fs::read(project.join(name)).unwrap());}
        let ids=fs::read(project.join("settings/interface-ids.json")).unwrap();fixture(root,"settings/interface-ids.json",&ids);
        let raw=fs::read(fixture_dir.join("ev7-legacy-native.json")).unwrap();fixture(root,"assets/legacy.scene",&raw);
        let repairs:m::Repairs=serde_json::from_slice(&fs::read(fixture_dir.join("ev7-repairs.json")).unwrap()).unwrap();
        let g=crate::infrastructure::semantic_generator::NodeSemanticGenerator::from_host_environment().unwrap().preview_only();
        let r=dry_run(root,&g,&repairs).unwrap();assert_eq!(r.blocked,0,"{:?}",r.findings);
        assert_eq!(fs::read(root.join("settings/interface-ids.json")).unwrap(),ids);assert!(!root.join(JOURNAL).exists());
        let r2=dry_run(root,&g,&repairs).unwrap();assert_eq!(r.fingerprint,r2.fingerprint);
        let tx=apply(root,&g,&repairs,&r.fingerprint).unwrap();assert_eq!(undo(root,&tx).unwrap(),1);
        assert_eq!(fs::read(root.join("assets/legacy.scene")).unwrap(),raw);assert_eq!(fs::read(root.join("settings/interface-ids.json")).unwrap(),ids);
    }

}
