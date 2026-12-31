//! S5 typed identity remapping. No scene paths, constructors or runtime hydration.
use super::{managed_authoring::{GraphDraft,SLOT,MAX_OWNER_BYTES},managed_document::{self as doc,WireValue as W,ExternalRefKind as K,MapKey}};
use crate::domain::{Node,NodeId,ComponentId,Value,signals::serializable_event as ev};
use std::collections::{BTreeMap,BTreeSet};

pub type NodeMap=BTreeMap<NodeId,NodeId>;
pub type ComponentMap=BTreeMap<ComponentId,ComponentId>;

pub fn read(props:&BTreeMap<String,Value>)->Result<Option<GraphDraft>,String>{
    let Some(value)=props.get(SLOT)else{return Ok(None)};
    let raw=value.as_str().ok_or("Invalid managed graph storage")?;
    if raw.len()>MAX_OWNER_BYTES{return Err("Managed owner exceeds 256 KiB".into())}
    let draft=GraphDraft::parse_unbound(raw)?;
    if draft.document.serialization_version!=1{return Err("Unknown managed document version".into())}
    validate_graph(&draft)?;
    Ok(Some(draft))
}
pub fn write(props:&mut BTreeMap<String,Value>,draft:&GraphDraft)->Result<(),String>{
    validate_graph(draft)?;
    let raw=serde_json::to_string(draft).map_err(|e|e.to_string())?;
    if raw.len()>MAX_OWNER_BYTES{return Err("Managed graph exceeds owner byte budget".into())}
    props.insert(SLOT.into(),Value::String(raw));Ok(())
}
fn visit(v:&mut W,f:&mut impl FnMut(&mut W)->Result<(),String>)->Result<(),String>{
    f(v)?;
    match v{
        W::Array(a)=>for v in a{visit(v,f)?},
        W::Object(o)=>for v in o.fields.values_mut(){visit(v,f)?},
        W::Record(a)=>for r in a{visit(&mut r.value,f)?},
        W::Map(a)=>for e in a{visit(&mut e.key,f)?;visit(&mut e.value,f)?},
        _=>{}
    }Ok(())
}
fn walk(d:&mut GraphDraft,mut f:impl FnMut(&mut W)->Result<(),String>)->Result<(),String>{
    for v in d.document.props.values_mut(){visit(v,&mut f)?}
    for o in d.document.managed_objects.values_mut(){for v in o.fields.values_mut(){visit(v,&mut f)?}}
    Ok(())
}
fn parse_id(s:&str,prefix:&str)->Result<u64,String>{
    let n=s.strip_prefix(prefix).and_then(|s|s.parse::<u64>().ok()).ok_or_else(||format!("Invalid scoped identity: {s}"))?;
    if n==0||format!("{prefix}{n}")!=s{return Err(format!("Noncanonical scoped identity: {s}"))}Ok(n)
}
fn inspect(d:&GraphDraft,mut f:impl FnMut(&W)->Result<(),String>)->Result<(),String>{
    let mut stack:Vec<(&W,usize)>=d.document.props.values().chain(d.document.managed_objects.values().flat_map(|o|o.fields.values())).map(|v|(v,0)).collect();
    let mut seen=0;let mut objects=d.document.managed_objects.len();
    while let Some((v,depth))=stack.pop(){
        seen+=1;if depth>doc::MAX_DEPTH||seen>doc::MAX_VALUES||stack.len()>doc::MAX_VALUES{return Err("Managed graph value/depth quota exceeded".into())}
        f(v)?;
        match v{
            W::Array(a)=>stack.extend(a.iter().map(|v|(v,depth+1))),
            W::Object(o)=>{
                objects+=1;if objects>doc::MAX_OBJECTS||o.schema_version!=1||!doc::safe_field(&o.type_id)||o.fields.keys().any(|k|!doc::safe_field(k)){return Err("Invalid inline class/schema or object quota exceeded".into())}
                stack.extend(o.fields.values().map(|v|(v,depth+1)));
            },
            W::Record(a)=>stack.extend(a.iter().map(|e|(&e.value,depth+1))),
            W::Map(a)=>stack.extend(a.iter().flat_map(|e|[(&e.key,depth+1),(&e.value,depth+1)])),
            _=>{}
        }
    }Ok(())
}
pub(crate) fn validate_graph(d:&GraphDraft)->Result<(),String>{
    if d.document.serialization_version!=1||d.version!=1||d.next_id==0||d.next_id>9_007_199_254_740_990||d.document.managed_objects.len()>doc::MAX_OBJECTS{return Err("Unsupported managed document version or ID counter".into())}
    if d.document.props.keys().any(|k|!doc::safe_field(k)){return Err("Unsafe managed owner field".into())}
    for (id,o) in &d.document.managed_objects{
        let n=parse_id(id,"r")?;if n>=d.next_id{return Err("Managed object ID outside monotonic counter".into())}
        if o.schema_version!=1||!doc::safe_field(&o.type_id)||o.fields.keys().any(|k|!doc::safe_field(k)){return Err("Invalid managed class or fields".into())}
    }
    inspect(d,|v|{
        match v{
            W::ManagedRef(id) if !d.document.managed_objects.contains_key(id)=>return Err(format!("Dangling managed object {id}")),
            W::Event(d)=>{
                d.checked()?;
                for row in &d.bindings{if row.target.kind==ev::TargetKind::Component&&row.target.id!="self"{parse_id(&row.target.id,"component:")?;}}
            },
            W::ExternalRef(e) if e.kind==K::Node=>{parse_id(&e.id,"node:")?;},
            W::ExternalRef(e) if e.kind==K::Component=>{parse_id(&e.id,"component:")?;},
            W::ExternalRef(e) if !doc::external_valid(&e.id)=>return Err("Invalid external reference ID".into()),
            W::Record(entries)=>{let mut keys=BTreeSet::new();for x in entries{if !doc::safe_key(&x.key)||!keys.insert(&x.key){return Err("Unsafe or duplicate Record key".into())}}},
            W::Map(entries)=>{let mut keys=BTreeSet::new();for x in entries{if !keys.insert(MapKey::from_wire(&x.key)?){return Err("Duplicate typed Map key".into())}}},
            W::String(s) if s.len()>doc::MAX_STRING_BYTES=>return Err("Managed string quota exceeded".into()),
            W::Int(_)|W::Float(_) if doc::scalar_number(v).is_none()=>return Err("Invalid managed scalar".into()),
            _=>{}
        }Ok(())
    })?;
    if !d.unreachable().is_empty(){return Err("Unreachable managed object; explicitly clean up before prefab operation".into())}
    doc::bounded_json_size(d,MAX_OWNER_BYTES)?;Ok(())
}
/// Unknown/out-of-scope identity rejects the entire detached operation.
pub fn remap(props:&mut BTreeMap<String,Value>,nodes:&NodeMap,components:&ComponentMap)->Result<usize,String>{
    let Some(mut draft)=read(props)? else{return Ok(0)};
    let mut count=0;
    walk(&mut draft,|v|{
        if let W::Event(d)=v{
            for row in &mut d.bindings{if row.target.kind==ev::TargetKind::Component&&row.target.id!="self"{
                let mapped=components.get(&ComponentId(parse_id(&row.target.id,"component:")?)).map(|c|format!("component:{}",c.0)).ok_or("EV3 listener target leaves reusable scope")?;
                if mapped!=row.target.id{row.target.id=mapped;count+=1;}
            }}
        }
        if let W::ExternalRef(e)=v{
            let mapped=match e.kind{
                K::Node=>nodes.get(&NodeId(parse_id(&e.id,"node:")?)).map(|n|format!("node:{}",n.0)),
                K::Component=>components.get(&ComponentId(parse_id(&e.id,"component:")?)).map(|c|format!("component:{}",c.0)),
                _=>return Ok(())
            }.ok_or_else(||format!("Managed reference {} leaves the reusable scope or is missing; repair it first",e.id))?;
            if mapped!=e.id{count+=1;e.id=mapped;}
        }Ok(())
    })?;
    if count!=0{write(props,&draft)?}Ok(count)
}
pub fn identity_maps(nodes:&[Node])->(NodeMap,ComponentMap){
    (nodes.iter().map(|n|(n.id,n.id)).collect(),nodes.iter().flat_map(|n|n.components.iter().map(|c|(c.id,c.id))).collect())
}
pub fn validate_scope(nodes:&[Node])->Result<(),String>{
    let (ns,cs)=identity_maps(nodes);
    for n in nodes{for c in &n.components{
        if let Some(d)=read(&c.props)?{
            if d.host!=c.type_id{return Err("Managed graph host identity changed".into())}
            inspect(&d,|v|{
                if let W::Event(d)=v{for row in &d.bindings{if row.target.kind==ev::TargetKind::Component&&row.target.id!="self"&&!cs.contains_key(&ComponentId(parse_id(&row.target.id,"component:")?)){return Err("EV3 listener target leaves reusable scope".into())}}}
                if let W::ExternalRef(e)=v{
                    let exists=match e.kind{K::Node=>ns.contains_key(&NodeId(parse_id(&e.id,"node:")?)),K::Component=>cs.contains_key(&ComponentId(parse_id(&e.id,"component:")?)),_=>true};
                    if !exists{return Err(format!("Managed reference {} leaves the reusable scope or is missing",e.id))}
                }Ok(())
            })?;
        }
    }}Ok(())
}
pub fn remap_nodes(nodes:&mut [Node],ns:&NodeMap,cs:&ComponentMap)->Result<(),String>{
    for n in nodes{for c in &mut n.components{remap(&mut c.props,ns,cs)?;}}Ok(())
}
pub fn has_graph(nodes:&[Node])->bool{nodes.iter().any(super::managed_authoring::node_has_slot)}

/// Stable correspondence of components in a linked instance. Never infer a
/// missing component from its display name or changing same-type ordinal.
pub fn link_component_ids(instance:&Node,file:&Node)->ComponentMap{
    instance.components.iter().zip(&file.components).map(|(a,b)|(a.id,b.id)).collect()
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::domain::{Scene,Component,prefab::{PrefabAsset,diff_prefabs_checked,apply_overrides_checked,list_overrides,drop_override,OverrideTarget}};
    use crate::domain::semantic::managed_document::{ManagedDocument,ExternalRef,MapEntry,RecordEntry};
    fn refv(kind:K,id:String)->W{W::ExternalRef(ExternalRef{kind,id})}
    fn graph(root:NodeId,child:NodeId,component:ComponentId)->GraphDraft{
        let mut document=ManagedDocument::parse(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-graph.json")).unwrap();
        document.props.insert("node".into(),refv(K::Node,format!("node:{}",child.0)));
        document.props.insert("component".into(),refv(K::Component,format!("component:{}",component.0)));
        document.props.insert("external_map".into(),W::Map(vec![MapEntry{key:refv(K::Node,format!("node:{}",root.0)),value:refv(K::Component,format!("component:{}",component.0))},MapEntry{key:refv(K::Scriptable,"shared-so".into()),value:W::Int(3.)}]));
        GraphDraft{version:1,host:"Host".into(),source:"assets/host.ts".into(),next_id:3,document}
    }
    fn scene()->(Scene,NodeId,NodeId,ComponentId){
        let mut s=Scene::new("World");let r=s.create_node(s.root,"Root",None).unwrap();let c=s.create_node(r,"Child",None).unwrap();
        let target=ComponentId(s.alloc_id());s.node_mut(c).unwrap().components.push(Component{id:target,type_id:"Target".into(),enabled:true,props:BTreeMap::new()});
        let owner=ComponentId(s.alloc_id());let mut props=BTreeMap::new();write(&mut props,&graph(r,c,target)).unwrap();s.node_mut(r).unwrap().components.push(Component{id:owner,type_id:"Host".into(),enabled:true,props});
        (s,r,c,target)
    }
    #[test]fn s5_two_instances_remap_node_and_component_keys_keep_alias_cycles_and_so_identity(){
        let (mut s,r,child,target)=scene();let before=s.snapshot(r).unwrap();
        let prefab=PrefabAsset::from_subtree_checked(&before,None).unwrap();
        validate_scope(&prefab.nodes).unwrap();
        let shell=s.root;let a=prefab.instantiate_checked(&mut s,shell,0,"P","db://assets/p.prefab").unwrap();let b=prefab.instantiate_checked(&mut s,shell,1,"P","db://assets/p.prefab").unwrap();
        validate_scope(&a.nodes).unwrap();validate_scope(&b.nodes).unwrap();
        let ga=read(&a.nodes[0].components[0].props).unwrap().unwrap();let gb=read(&b.nodes[0].components[0].props).unwrap().unwrap();
        assert_ne!(ga.document.props["node"],gb.document.props["node"]);assert_ne!(ga.document.props["component"],gb.document.props["component"]);
        assert_eq!(ga.document.props["primary"],ga.document.props["secondary"]);assert_eq!(ga.document.managed_objects,gb.document.managed_objects);
        let W::Map(a_map)=&ga.document.props["external_map"]else{panic!()};let W::Map(b_map)=&gb.document.props["external_map"]else{panic!()};
        assert_ne!(a_map[0],b_map[0]);assert_eq!(a_map[1],b_map[1]);
        assert_eq!(s.snapshot(r).unwrap(),before);assert_eq!(read(&before.nodes[0].components[0].props).unwrap().unwrap(),graph(r,child,target));
        let file=PrefabAsset::from_subtree_checked(&a,Some(&prefab)).unwrap();assert!(prefab.equivalent_variant_graph(&file));
    }
    #[test]fn s5_variant_paths_stable_across_map_reorder_and_unrelated_base_record_edit(){
        let (s,r,_,_)=scene();let base=PrefabAsset::from_subtree_checked(&s.snapshot(r).unwrap(),None).unwrap();let mut target=base.clone();
        let p=&mut target.nodes[0].components[0].props;let mut d=read(p).unwrap().unwrap();
        d.document.props.insert("custom_record".into(),W::Record(vec![RecordEntry{key:"alpha".into(),value:W::Int(1.)},RecordEntry{key:"beta".into(),value:W::Int(2.)}]));
        write(p,&d).unwrap();let base=target.clone();
        let W::Record(entries)=d.document.props.get_mut("custom_record").unwrap()else{panic!()};entries[0].value=W::Int(10.);
        let W::Map(entries)=d.document.props.get_mut("external_map").unwrap()else{panic!()};entries[0].value=W::Int(99.);entries.swap(0,1);
        write(&mut target.nodes[0].components[0].props,&d).unwrap();
        let delta=diff_prefabs_checked(&base,&target).unwrap();
        assert!(apply_overrides_checked(&base,&delta).unwrap().equivalent_variant_graph(&target));
        let mut newer=base.clone();let mut n=read(&newer.nodes[0].components[0].props).unwrap().unwrap();
        let W::Record(entries)=n.document.props.get_mut("custom_record").unwrap()else{panic!()};entries[1].value=W::Int(22.);
        write(&mut newer.nodes[0].components[0].props,&n).unwrap();
        let merged=apply_overrides_checked(&newer,&delta).unwrap();let m=read(&merged.nodes[0].components[0].props).unwrap().unwrap();
        assert_eq!(m.document.props["custom_record"],W::Record(vec![RecordEntry{key:"alpha".into(),value:W::Int(10.)},RecordEntry{key:"beta".into(),value:W::Int(22.)}]));
        let rows=list_overrides(&base,&delta);let row=rows.iter().find(|r|r.field.contains("Record[\"alpha\"]")).unwrap();assert!(matches!(row.target,OverrideTarget::ManagedPath{..}));
        let mut delta=delta;assert!(drop_override(&mut delta,&row.target));let restored=apply_overrides_checked(&newer,&delta).unwrap();
        assert_eq!(read(&restored.nodes[0].components[0].props).unwrap().unwrap().document.props["custom_record"],n.document.props["custom_record"]);
    }
    #[test]fn s5_missing_external_identity_and_collision_do_not_mutate_original(){
        let (s,r,_,_)=scene();let mut tree=s.snapshot(r).unwrap();let before=tree.clone();
        tree.nodes.pop();assert!(validate_scope(&tree.nodes).is_err());assert!(validate_scope(&before.nodes).is_ok());
        let mut p=before.nodes[0].components[0].props.clone();let raw=p.clone();
        assert!(remap(&mut p,&NodeMap::new(),&ComponentMap::new()).is_err());assert_eq!(p,raw);
    }
    #[test]fn s5_nested_instances_with_same_inner_file_ids_remain_independent(){
        let (mut s,r,_,_)=scene();let inner=PrefabAsset::from_subtree_checked(&s.snapshot(r).unwrap(),None).unwrap();
        let host=s.create_node(s.root,"Host wrapper",None).unwrap();
        for index in 0..2{let copy=inner.instantiate_checked(&mut s,host,index,"I","db://assets/i.prefab").unwrap();s.insert_subtree(copy).unwrap();}
        let outer=PrefabAsset::from_subtree_checked(&s.snapshot(host).unwrap(),None).unwrap();
        validate_scope(&outer.nodes).unwrap();
        let shell=s.root;let copy=outer.instantiate_checked(&mut s,shell,0,"O","db://assets/o.prefab").unwrap();validate_scope(&copy.nodes).unwrap();
        let rebuilt=PrefabAsset::from_subtree_checked(&copy,Some(&outer)).unwrap();assert!(outer.equivalent_variant_graph(&rebuilt));
        let mut changed=inner.clone();let p=&mut changed.nodes[0].components[0].props;let mut graph=read(p).unwrap().unwrap();graph.document.managed_objects.get_mut("r1").unwrap().fields.insert("damage".into(),W::Int(19.));write(p,&graph).unwrap();
        let refreshed=crate::domain::prefab::refresh_nested(&outer,"I","db://assets/i.prefab",&inner,&changed).expect("nested references remapped");
        validate_scope(&refreshed.nodes).unwrap();
        let owners=refreshed.nodes.iter().flat_map(|n|&n.components).filter_map(|c|read(&c.props).unwrap()).collect::<Vec<_>>();
        assert_eq!(owners.len(),2);assert_ne!(owners[0].document.props["component"],owners[1].document.props["component"]);
        assert!(owners.iter().all(|d|d.document.managed_objects["r1"].fields["damage"]==W::Int(19.)));
    }
    #[test]fn s5_explicit_schema_rename_preserves_graph_identity(){
        use crate::domain::semantic::{SemanticDocument,SemanticIndex,managed_authoring::{migration_fields,migrate_field,add_missing_fields},managed_document::OwnerScope};
        let mut schema:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap();
        let host=schema["classes"].as_array_mut().unwrap().iter_mut().find(|c|c["classId"]=="Host").unwrap();
        let field=host["fields"].as_array_mut().unwrap().iter_mut().find(|f|f["name"]=="primary").unwrap();field["name"]=serde_json::json!("renamed");
        let index=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(schema).unwrap()).unwrap();
        let document=ManagedDocument::parse(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-graph.json")).unwrap();
        let mut draft=GraphDraft{version:1,host:"Host".into(),source:"assets/host.ts".into(),next_id:3,document};
        let old=draft.clone();assert!(draft.checked(&index,OwnerScope::Scene).is_err());
        assert_eq!(migration_fields(&draft,&index),vec![(None,"primary".into())]);
        migrate_field(&mut draft,&index,None,"primary",Some("renamed")).unwrap();
        assert_eq!(add_missing_fields(&mut draft,&index).unwrap(),0);assert!(draft.checked(&index,OwnerScope::Scene).is_ok());
        assert_eq!(draft.document.props["renamed"],old.document.props["primary"]);assert_eq!(draft.document.managed_objects,old.document.managed_objects);
    }

}
