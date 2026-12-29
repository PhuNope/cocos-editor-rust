use cocos_editor_rs::domain::{Component,ComponentId,Scene,Value,NodeId,signals::{Binding,Action,PROPERTY,decode,encode,validate}};
use cocos_editor_rs::infrastructure::scene_export::{export_scene,registry::ProjectRegistry};
fn add(scene:&mut Scene,node:NodeId,kind:&str)->ComponentId{
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(node).unwrap().components.push(Component{id,type_id:kind.into(),enabled:true,props:Default::default()});
    id
}
fn fixture()->(Scene,NodeId,ComponentId,NodeId,ComponentId){
    let mut scene=Scene::new("Signals");
    let button=scene.create_node(scene.root,"Button",None).unwrap();
    let target=scene.create_node(scene.root,"Target",None).unwrap();
    let button_id=add(&mut scene,button,"cc.Button");
    let label_id=add(&mut scene,target,"cc.Label");
    (scene,button,button_id,target,label_id)
}
fn binding(target:NodeId)->Binding{
    Binding{id:"listener-1".into(),enabled:true,target:Some(target),action:Action::LabelText,arg:Value::String("clicked".into())}
}
#[test]
fn serialized_signal_native_export_points_at_exact_component_and_keeps_order(){
    let(mut scene,button,button_id,target,_)=fixture();
    let first=binding(target);
    let mut second=first.clone();second.id="listener-2".into();second.arg=Value::String("last".into());
    let mut disabled=first.clone();disabled.id="listener-3".into();disabled.enabled=false;disabled.target=None;
    let list=vec![first,second,disabled];let value=encode(&list);
    assert_eq!(decode(Some(&value)).unwrap(),list);
    scene.node_mut(button).unwrap().component_by_id_mut(button_id).unwrap().props.insert(PROPERTY.into(),value);
    let out=export_scene(&scene,"signals",&ProjectRegistry::default()).unwrap();
    let b=out.table.iter().find(|v|v["__type__"]=="cc.Button").unwrap();
    let label=out.table.iter().position(|v|v["__type__"]=="cc.Label").unwrap();
    assert_eq!(b["serializedClickSignals"][0]["target"]["__id__"].as_u64(),Some(label as u64));
    assert_eq!(b["serializedClickSignals"][1]["textValue"],"last");
    assert_eq!(b["serializedClickSignals"][2]["target"],serde_json::Value::Null);
    assert_eq!(b["serializedClickSignals"][2]["enabled"],false);
    assert!(b.get("clickEvents").is_none());
}
#[test]
fn serialized_signal_rejects_ambiguous_wrong_type_duplicate_and_missing_enabled_targets(){
    let(mut scene,_,_,target,_)=fixture();
    let v=binding(target);assert!(validate(&scene,&[v.clone()]).is_ok());
    let mut wrong=v.clone();wrong.arg=Value::Bool(true);assert!(validate(&scene,&[wrong]).is_err());
    assert!(validate(&scene,&[v.clone(),v.clone()]).is_err());
    let mut missing=v.clone();missing.target=Some(NodeId(999));assert!(validate(&scene,&[missing.clone()]).is_err());
    missing.enabled=false;assert!(validate(&scene,&[missing]).is_ok());
    add(&mut scene,target,"cc.Label");
    assert!(validate(&scene,&[v]).is_err());
}
#[test]
fn serialized_signal_prefab_copy_remaps_typed_target_not_listener_identity(){
    let (mut scene,button,button_id,target,_)=fixture();
    let root=scene.create_node(scene.root,"Group",None).unwrap();
    scene.reparent(button,root,0).unwrap();scene.reparent(target,root,1).unwrap();
    scene.node_mut(button).unwrap().component_by_id_mut(button_id).unwrap().props.insert(PROPERTY.into(),encode(&[binding(target)]));
    let tree=scene.snapshot(root).unwrap();
    let copy=scene.clone_with_new_ids(&tree);
    let cloned=copy.nodes.iter().find(|n|n.name=="Button").unwrap();
    let cloned_target=copy.nodes.iter().find(|n|n.name=="Target").unwrap();
    let list=decode(cloned.component("cc.Button").unwrap().get(PROPERTY)).unwrap();
    assert_eq!(list[0].target,Some(cloned_target.id));
    assert_ne!(cloned_target.id,target);
    assert_eq!(list[0].id,"listener-1");
}
