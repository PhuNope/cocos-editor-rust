use cocos_editor_rs::{domain::{animation_asset::{ClipAsset,parse_native},animation::{Animation,Interpolation},NodeId,Scene,Vec3,asset::AssetTypeTable},application::{animation,EditorContext,profile::EditorProfile,ports::AssetRepository,asset_import::{ImportJob,ImportPreset}},infrastructure::{asset_import::ImportService,fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}}};
use std::{collections::BTreeMap,fs,path::PathBuf,sync::atomic::AtomicBool};
const NATIVE:&str=include_str!("../sample-project/assets/Animation/NativeMove.anim");
const PORTABLE:&str=include_str!("../sample-project/assets/Animation/ReusableMove.animclip");

#[test]
fn native_clip_subset_preserves_curves_and_requires_explicit_binding(){
    let a=parse_native(NATIVE).unwrap();
    assert_eq!(a.slots.get(&NodeId(1)).unwrap(),"Rig/Joint");assert_eq!(a.clip.tracks[0].keys.len(),3);
    let mut scene=Scene::new("Retarget");let id=scene.create_node(scene.root,"Different joint",None).unwrap();
    assert!(a.bind(&scene,&BTreeMap::new(),"Move").is_err());
    let c=a.bind(&scene,&BTreeMap::from([(NodeId(1),id)]),"Move").unwrap();
    assert_eq!(c.tracks[0].target,id);assert_eq!(c.tracks[0].sample(0.5),Some(Vec3::new(2.,0.,0.)));
    let p=ClipAsset::capture(&c,&scene).unwrap();assert_eq!(ClipAsset::parse(&p.json().unwrap()).unwrap(),p);
    assert_eq!(ClipAsset::parse(PORTABLE).unwrap().clip.tracks[0].keys[0].interpolation,Interpolation::Smooth);
}
#[test]
fn object_table_native_refs_and_reject_lossy_or_external(){
    let j:serde_json::Value=serde_json::from_str(NATIVE).unwrap();let mut table=vec![j.clone(),j["_tracks"][0].clone()];
    table[0]["_tracks"]=serde_json::json!([{"__id__":1}]);
    assert_eq!(parse_native(&serde_json::to_string(&table).unwrap()).unwrap(),parse_native(NATIVE).unwrap());
    let mut invalid=j.clone();invalid["_tracks"][0]["_channels"][1]["_curve"]["_times"][1]=serde_json::json!(0.7);assert!(parse_native(&invalid.to_string()).is_err());
    let mut invalid=j.clone();invalid["_tracks"][0]["_channels"][0]["_curve"]["_values"][0]["rightTangent"]=serde_json::json!(1.);assert!(parse_native(&invalid.to_string()).is_err());
    let mut invalid=j.clone();invalid["_events"]=serde_json::json!([{"frame":1,"func":"Execute"}]);assert!(parse_native(&invalid.to_string()).is_err());
    let mut invalid=j.clone();invalid["_tracks"][0]["_binding"]["proxy"]=serde_json::json!({"__uuid__":"x"});assert!(parse_native(&invalid.to_string()).is_err());
    table[0]["_tracks"]=serde_json::json!([{"__id__":999}]);assert!(parse_native(&serde_json::to_string(&table).unwrap()).is_err());
}
struct Fixture(PathBuf);
impl Fixture {
    fn new()->Self{let p=std::env::temp_dir().join(format!("gd10b-clip-assets-{}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(p.join("assets")).unwrap();Self(p)}
    fn types()->AssetTypeTable{serde_json::from_value(serde_json::json!({"types":[{"id":"animation","label":"Animation","extensions":["anim"]},{"id":"animation-clip","label":"Reusable","extensions":["animclip"]}]})).unwrap()}
    fn repo(&self)->FsAssetRepository{FsAssetRepository{paths:ProjectPaths{root:self.0.clone()},types:Self::types(),max_entries:100}}
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn reusable_clip_resource_stale_source_and_one_undo(){
    let f=Fixture::new();fs::write(f.0.join("assets/Native.anim"),NATIVE).unwrap();
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:ProjectPaths{root:f.0.clone()}}),Box::new(f.repo()));
    let id=ctx.scene.create_node(ctx.scene.root,"Retargeted",None).unwrap();ctx.refresh_assets();
    let a=f.repo().scan().unwrap().into_iter().find(|a|a.name=="Native.anim").unwrap();let review=animation::load_clip(&ctx,&a.url,&a.uuid).unwrap();
    let before=ctx.scene.clone();let map=BTreeMap::from([(NodeId(1),id)]);
    fs::write(f.0.join("assets/Native.anim"),format!("{NATIVE}\n")).unwrap();
    assert!(animation::bind_clip(&ctx,&review,&map,"Copy",&Animation::default()).is_err());
    let review=animation::load_clip(&ctx,&a.url,&a.uuid).unwrap();
    let draft=animation::bind_clip(&ctx,&review,&map,"Copy",&Animation::default()).unwrap();assert_eq!(ctx.scene,before);
    let path=animation::save_clip(&mut ctx,&draft.clips[0],"Reusable").unwrap();assert_eq!(path,"db://assets/Reusable.animclip");assert!(animation::save_clip(&mut ctx,&draft.clips[0],"Reusable").is_err());
    let uuid=f.repo().identity_for_url(&path).unwrap();let service=ImportService::new(f.0.clone(),Fixture::types());let result=service.run(&ImportJob{uuid,url:path,preset:ImportPreset::Standard,force:false},&AtomicBool::new(false)).unwrap();assert_eq!(result.catalog.kind,"animation-clip");
    let epoch=ctx.scene_document_epoch();animation::apply(&mut ctx,epoch,&before.animation,draft.clone()).unwrap();assert_eq!(ctx.history.len(),1);ctx.undo();assert_eq!(ctx.scene,before);assert!(f.0.join("assets/Reusable.animclip").exists());
}
