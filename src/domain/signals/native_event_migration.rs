//! EV7 offline Creator object-table migration. Retain all ordinary rows and
//! native properties; convert only audited callback lists in a detached table.
use std::collections::{BTreeMap,BTreeSet};
use serde_json::{Value as J,json};
use crate::domain::{Value,NodeId,semantic::{SemanticIndex,managed_document::{OwnerScope,ExternalRefKind},managed_prefab}};
use super::{event_migration::{self as m,ComponentIdentity,Topology,Migration,Repairs,Repair},serializable_event as ev};
fn legacy(t:&str)->bool{matches!(t,"cc.ClickEvent"|"cc.EventHandler"|"Component.EventHandler"|"EventHandler"|"cc.SerializedSignalBinding")}
fn id(v:&J,len:usize)->Result<usize,String>{
    if v.as_object().is_none_or(|o|o.len()!=1){return Err("Expected exact native __id__ reference".into())}
    let i=v["__id__"].as_u64().and_then(|i|usize::try_from(i).ok()).filter(|i|*i<len).ok_or("Invalid native table reference")?;Ok(i)
}
fn ty(v:&J)->&str{v["__type__"].as_str().unwrap_or("")}
fn record<'a>(v:&'a J,table:&'a [J])->Result<(&'a J,Option<usize>),String>{if v.get("__id__").is_some(){let i=id(v,table.len())?;Ok((&table[i],Some(i)))}else{Ok((v,None))}}
fn string(row:&J,name:&str)->Result<Value,String>{match row.get(name){None|Some(J::Null)=>Ok(Value::String(String::new())),Some(J::String(s))=>Ok(Value::String(s.clone())),_=>Err(format!("Invalid native {name}"))}}
fn click(row:&J,table:&[J])->Result<Value,String>{
    if !matches!(ty(row),"cc.ClickEvent"|"cc.EventHandler"|"Component.EventHandler"|"EventHandler"){return Err("Expected legacy cc.ClickEvent record".into())}
    let o=row.as_object().ok_or("Legacy callback object required")?;
    if o.keys().any(|k|!matches!(k.as_str(),"__type__"|"target"|"component"|"_componentId"|"_componentName"|"handler"|"customEventData")){return Err("Unknown native callback fields; retain raw file for repair".into())}
    let target=if row["target"].is_null(){None}else{Some(NodeId(id(&row["target"],table.len())? as u64+1))};
    let mut fields=BTreeMap::from([("target".into(),Value::Node(target))]);for k in ["component","_componentId","_componentName","handler","customEventData"]{if row.get(k).is_some(){fields.insert(k.into(),string(row,k)?);}}
    Ok(Value::Object{type_id:"cc.ClickEvent".into(),fields})
}
fn signal(row:&J,table:&[J],topology:&Topology,owner:u64,asset:&str,i:usize,index:&SemanticIndex)->Result<(Value,Repair),String>{
    if ty(row)!="cc.SerializedSignalBinding"{return Err("Expected native GD3d signal".into())}
    if row.as_object().is_none_or(|o|o.keys().any(|k|!matches!(k.as_str(),"__type__"|"id"|"enabled"|"target"|"action"|"textValue"|"numberValue"|"boolValue"))){return Err("Unknown native GD3d signal fields".into())}
    let target=id(&row["target"],table.len())? as u64+1;
    let (node,actual)=topology.nodes.iter().find_map(|(n,cs)|cs.iter().find(|c|c.id==target).map(|c|(*n,&c.class))).ok_or("Native GD3d target not in a node component list")?;
    let action=super::legacy_offline::Action::ALL.into_iter().find(|a|row["action"]==a.id()).ok_or("Unknown GD3d action")?;
    let arg=match action{super::legacy_offline::Action::LabelText=>string(row,"textValue")?,super::legacy_offline::Action::LabelFontSize=>Value::Float(row["numberValue"].as_f64().ok_or("Invalid native GD3d number")?),_=>Value::Bool(row["boolValue"].as_bool().ok_or("Invalid native GD3d bool")?)};
    let enabled=row["enabled"].as_bool().ok_or("Invalid native GD3d enabled flag")?;
    let b=super::legacy_offline::Binding{id:row["id"].as_str().ok_or("Invalid native GD3d ID")?.into(),enabled,target:Some(NodeId(node)),action,arg:arg.clone()};
    let Value::Array(mut a)=super::legacy_offline::encode(&[b])else{unreachable!()};let v=a.pop().unwrap();super::legacy_offline::decode(Some(&Value::Array(vec![v.clone()])))?;
    let name=action.id().strip_suffix(".v1").unwrap().replace("cc.","ev4:cc.");
    let method=index.event_catalog().and_then(|c|c.method(&name)).ok_or("Missing native GD3d callable")?;
    if !index.event_catalog().unwrap().candidates(actual,ev::TargetKind::Component).iter().any(|c|c.method==method.method){return Err("Wrong native exact GD3d target class".into())}
    let val=match arg{Value::Bool(v)=>ev::Scalar::Boolean(v),Value::String(v)=>ev::Scalar::String(v),Value::Float(v)=>ev::Scalar::Number(v),_=>unreachable!()};
    let repair=Repair{asset:asset.into(),owner,field:super::legacy_offline::PROPERTY.into(),row:i,legacy_sha256:m::value_hash(&v)?,target:ev::Target{kind:ev::TargetKind::Component,id:if target==owner{"self".into()}else{format!("component:{target}")}},method_id:method.method.id.clone(),arguments:vec![ev::Argument::Constant{parameter_id:method.method.parameters[0].id.clone(),value:val}]};
    Ok((v,repair))
}
fn refs(v:&J,len:usize,out:&mut BTreeSet<usize>,depth:usize)->Result<(),String>{
    if depth>64{return Err("Native table reference depth exceeded".into())}
    if v.get("__id__").is_some(){out.insert(id(v,len)?);return Ok(())}
    match v{J::Array(a)=>for x in a{refs(x,len,out,depth+1)?},J::Object(o)=>for x in o.values(){refs(x,len,out,depth+1)?},_=>()}Ok(())
}
fn remap(v:&mut J,map:&BTreeMap<usize,usize>,len:usize)->Result<(),String>{
    if v.get("__id__").is_some(){let i=id(v,len)?;v["__id__"]=json!(*map.get(&i).ok_or("Removed callback record still referenced")?);return Ok(())}
    match v{J::Array(a)=>for x in a{remap(x,map,len)?},J::Object(o)=>for x in o.values_mut(){remap(x,map,len)?},_=>()}Ok(())
}
/// Return candidate only on complete successful migration. Native class IDs
/// must already match the compiled catalogue. Existing managed carriers are
/// not merged with legacy rows; that is an explicit conflict.
pub fn migrate(index:&SemanticIndex,asset:&str,table:&[J],repairs:&Repairs)->Result<(Vec<J>,Migration),String>{
    if table.is_empty()||table.len()>100_000||!matches!(ty(&table[0]),"cc.SceneAsset"|"cc.Prefab"){return Err("Expected native SceneAsset/Prefab object table".into())}
    let len=table.len();let mut all=m::Migration::default();let mut result=table.to_vec();let mut topo=Topology::default();
    for (i,row) in table.iter().enumerate(){if !matches!(ty(row),"cc.Node"|"cc.Scene"){continue}
        let a=row["_components"].as_array().ok_or("Native node component list missing")?;
        let mut cs=Vec::new();for r in a{let j=id(r,len)?;let c=&table[j];if id(&c["node"],len)?!=i||ty(c).is_empty(){return Err("Native component/node identity mismatch".into())}
            if topo.components.insert(j as u64+1,ty(c).into()).is_some(){return Err("Native component appears on multiple nodes".into())}cs.push(ComponentIdentity{id:j as u64+1,class:ty(c).into()});
        }topo.nodes.insert(i as u64+1,cs);
    }
    let mut removed=BTreeSet::new();
    for (&owner,host) in &topo.components{
        let row=&table[owner as usize-1];let mut fields=m::fields(host);
        if matches!(host.as_str(),"cc.Button"|"cc.Toggle"){fields.insert(super::legacy_offline::PROPERTY.into(),m::Field{event:"clickEvent".into(),first_scalar:None});}
        for f in repairs.fields.iter().filter(|f|f.host==*host){fields.insert(f.legacy_field.clone(),m::Field{event:f.event_field.clone(),first_scalar:None});}
        let mut props=BTreeMap::new();let mut local=repairs.clone();let mut old_rows=BTreeSet::new();let mut legacy_fields=vec![];
        for (name,_) in &fields{let Some(raw)=row.get(name)else{continue};let (raw,arr_ref)=record(raw,table)?;let a=raw.as_array().ok_or("Native callback list must be an array")?;
            if a.is_empty(){
                result[owner as usize-1].as_object_mut().ok_or("Missing native owner")?.remove(name);
                if let Some(j)=arr_ref{removed.insert(j);}
                all.changed=true;
                all.findings.push(m::finding(asset,owner,name,None,None,"converted","Removed empty retired native callback field",vec![]));
                continue
            }
            if !super::event_authoring::builtin_host(host){all.findings.push(m::finding(asset,owner,name,None,None,"blocked","Native custom owner must first be imported into editor authoring data with current schema; preserve unknown fields",vec![]));continue}
            if row["_managedGraphDocument"].as_str().is_some_and(|s|!s.is_empty()){all.findings.push(m::finding(asset,owner,name,None,None,"blocked","Native owner has both managed carrier and legacy data; explicit reconciliation",vec![]));continue}
            let mut vals=vec![];
            for (i,r) in a.iter().enumerate(){let (legacy,idx)=record(r,table)?;if let Some(j)=idx{old_rows.insert(j);}
                if name==super::legacy_offline::PROPERTY{let (v,repair)=signal(legacy,table,&topo,owner,asset,i,index)?;
                    if !local.rows.iter().any(|r|r.asset==asset&&r.owner==owner&&r.field==*name&&r.row==i){local.rows.push(repair)}
                    vals.push(v)
                }else{vals.push(click(legacy,table)?)}
            }
            if let Some(j)=arr_ref{old_rows.insert(j);}
            props.insert(name.clone(),Value::Array(vals));legacy_fields.push(name.clone());
        }
        if props.is_empty(){continue}
        let x=m::migrate_owner(index,&topo,asset,owner,host,OwnerScope::Scene,&mut props,&local);
        all.findings.extend(x.findings);all.used.extend(x.used.into_iter().filter(|i|*i<repairs.rows.len()));
        if !x.changed{continue}
        let d=managed_prefab::read(&props)?.ok_or("Missing migrated owner")?;let (_,checked)=d.checked(index,OwnerScope::Scene)?;
        let mut rv=Vec::new();let mut rr=Vec::new();
        for r in checked.report.external_requirements{if r.kind!=ExternalRefKind::Component{return Err("Native migration unexpected external kind".into())}
            let n=r.id.strip_prefix("component:").and_then(|s|s.parse::<usize>().ok()).filter(|n|*n>0&&*n<=len).ok_or("Bad native target ID")?;
            if !topo.components.contains_key(&(n as u64)){return Err("Native migration dangling component".into())}rv.push(json!({"__id__":n-1}));rr.push(json!({"kind":"component","id":r.id}));
        }
        let obj=result[owner as usize-1].as_object_mut().ok_or("Missing owner")?;
        for name in legacy_fields{obj.remove(&name);}
        obj.insert("_managedGraphDocument".into(),json!(serde_json::to_string(&json!({"version":1,"host":host,"runtimeClass":host,"scope":"scene","document":checked.document,"references":rr})).map_err(|e|e.to_string())?));
        obj.insert("_managedGraphReferences".into(),J::Array(rv));removed.extend(old_rows);all.changed=true;
    }
    // Discover legacy records left reachable outside audited fields (custom
    // or nested handlers). Do not discard unknown content.
    let mut used=BTreeSet::new();for (i,r) in result.iter().enumerate(){if !removed.contains(&i){refs(r,len,&mut used,0)?;}}
    for (i,r) in table.iter().enumerate(){if legacy(ty(r))&&(!removed.contains(&i)||used.contains(&i)){all.findings.push(m::finding(asset,i as u64+1,"native table",None,None,"blocked","Legacy callback outside a completely migrated audited owner",vec![]));}}
    // Detect legacy inline objects still inside ordinary rows too.
    fn inline(v:&J,depth:usize)->bool{depth<=64&&(legacy(ty(v))||match v{J::Array(a)=>a.iter().any(|x|inline(x,depth+1)),J::Object(o)=>o.values().any(|x|inline(x,depth+1)),_=>false})}
    for (i,r) in result.iter().enumerate(){if !removed.contains(&i)&&!legacy(ty(r))&&inline(r,0){all.findings.push(m::finding(asset,i as u64+1,"native inline",None,None,"blocked","Unmapped inline legacy callback",vec![]));}}
    if all.findings.iter().any(|f|f.status=="blocked"){all.changed=false;return Ok((table.to_vec(),all))}
    if used.iter().any(|i|removed.contains(i)){return Err("Shared legacy callback list has surviving references".into())}
    if all.changed{
        let mut map=BTreeMap::new();let mut next=Vec::new();
        for (i,r) in result.into_iter().enumerate(){if !removed.contains(&i){map.insert(i,next.len());next.push(r);}}
        for r in &mut next{remap(r,&map,len)?}result=next;
    }
    Ok((result,all))
}
