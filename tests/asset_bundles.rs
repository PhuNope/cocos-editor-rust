use cocos_editor_rs::{application::{asset_bundles::{BundleConfig,BundleDefinition,build_report},recent_assets::RecentAsset,ports::AssetRepository},
 domain::{asset::{AssetTypeTable,uuid_for_url},Scene,Component,ComponentId,Value},
 infrastructure::{asset_bundles::BundleStore,fs_repos::{FsAssetRepository,ProjectPaths}}};
use std::{fs,path::PathBuf};
struct F(PathBuf);
impl F{
 fn new(tag:&str)->Self{let p=std::env::temp_dir().join(format!("gd4e-{}-{tag}",std::process::id()));let _=fs::remove_dir_all(&p);
 for folder in ["assets/Levels","assets/Art","assets/Shared","assets/Levels/Nested","assets/editor"]{fs::create_dir_all(p.join(folder)).unwrap();}Self(p)}
 fn types()->AssetTypeTable{serde_json::from_value(serde_json::json!({"types":[{"id":"scene","label":"Scene","extensions":["scene"]},{"id":"prefab","label":"Prefab","extensions":["prefab"]},{"id":"texture","label":"Texture","extensions":["png"]},{"id":"model","label":"Model","extensions":["gltf","glb"]},{"id":"material","label":"Material","extensions":["mtl"]},{"id":"effect","label":"Effect","extensions":["effect"]},{"id":"text","label":"Text","extensions":["txt"]}]})).unwrap()}
 fn repo(&self)->FsAssetRepository{FsAssetRepository{paths:ProjectPaths{root:self.0.clone()},types:Self::types(),max_entries:200}}
 fn write(&self,path:&str,bytes:impl AsRef<[u8]>){fs::write(self.0.join("assets").join(path),bytes).unwrap()}
 fn bundle(&self,id:&str,folder:&str,deps:&[&str])->BundleDefinition{let url=format!("db://assets/{folder}");BundleDefinition{id:id.into(),root:RecentAsset{uuid:self.repo().identity_for_url(&url).unwrap(),url},dependencies:deps.iter().map(|s|s.to_string()).collect()}}
 fn scene(&self,path:&str,ids:&[String]){let mut s=Scene::new("Level");let root=s.root;s.node_mut(root).unwrap().components.push(Component{id:ComponentId(3),type_id:"test.C".into(),enabled:true,props:std::collections::BTreeMap::from([("nested".into(),Value::Array(ids.iter().map(|id|Value::Asset(Some(id.clone()))).collect())),("text".into(),Value::String("fake asset".into()))])});self.write(path,serde_json::to_vec(&s).unwrap());}
}
impl Drop for F{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn bundle_config_explicit_atomic_save_move_and_conflict(){
 let f=F::new("config");f.write("Art/A.png",b"asset");let repo=f.repo();repo.migrate_identities().unwrap();let store=BundleStore::new(f.0.clone());
 let original=store.load().unwrap();assert!(!f.0.join("settings/asset-bundles.json").exists());
 let mut config=BundleConfig::default();config.bundles.push(f.bundle("art","Art",&[]));
 let saved=store.save(&original,&config,&repo).unwrap();
 assert!(store.save(&original,&config,&repo).is_err());
 let moved=repo.rename("db://assets/Art","NewArt").unwrap();assert_eq!(moved,"db://assets/NewArt");
 let loaded=store.load().unwrap();assert_eq!(loaded.config,saved.config);
 let r=build_report(&repo,&loaded.config).unwrap();assert!(r.assets.iter().any(|a|a.url.ends_with("NewArt/A.png")&&a.bundle=="art"));
 repo.create_folder("db://assets","Art").unwrap();
 let r=build_report(&repo,&loaded.config).unwrap();assert!(r.bundles.iter().any(|b|b.id=="art"&&b.root=="db://assets/NewArt"));
}
#[test]
fn bundle_config_rejects_overlapping_and_cyclic_definitions(){
 let f=F::new("invalid");let repo=f.repo();let store=BundleStore::new(f.0.clone());let d=store.load().unwrap();
 let mut cfg=BundleConfig::default();cfg.bundles=vec![f.bundle("levels","Levels",&[]),f.bundle("nested","Levels/Nested",&[])];
 assert!(store.save(&d,&cfg,&repo).is_err());assert!(!f.0.join("settings/asset-bundles.json").exists());
 cfg.bundles=vec![f.bundle("levels","Levels",&["art"]),f.bundle("art","Art",&["levels"])];
 assert!(store.save(&d,&cfg,&repo).is_err());
}
#[test]
fn dependency_graph_reports_missing_undeclared_editor_only_cycles_and_closure(){
 let f=F::new("graph");f.write("Shared/C.png",b"c");f.write("editor/Hidden.png",b"h");
 let a=uuid_for_url("db://assets/Levels/A.scene");let b=uuid_for_url("db://assets/Art/B.scene");let c=uuid_for_url("db://assets/Shared/C.png");let editor=uuid_for_url("db://assets/editor/Hidden.png");
 let missing="aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa".to_owned();
 f.scene("Levels/A.scene",&[b.clone(),c.clone(),missing,editor,b.clone()]);
 f.scene("Art/B.scene",&[a.clone(),c.clone()]);f.write("Art/Bad.scene",b"invalid");
 let mut cfg=BundleConfig::default();cfg.bundles=vec![f.bundle("levels","Levels",&["art"]),f.bundle("art","Art",&["shared"]),f.bundle("shared","Shared",&[])];
 let r=build_report(&f.repo(),&cfg).unwrap();
 assert!(r.issues.iter().any(|i|i.kind=="missing-reference"));assert!(r.issues.iter().any(|i|i.kind=="runtime-to-editor"));
 assert!(r.issues.iter().any(|i|i.kind=="undeclared-bundle-dependency"&&i.owner.ends_with("B.scene")));
 assert!(!r.issues.iter().any(|i|i.kind=="undeclared-bundle-dependency"&&i.owner.ends_with("A.scene")));
 assert!(r.issues.iter().any(|i|i.kind=="observed-bundle-cycle"));assert!(r.issues.iter().any(|i|i.kind=="skipped-source"));
 assert!(r.edges.iter().any(|e|e.from==a&&e.to==b&&e.references==2));
 let reachable=r.reachable(&a);assert!(reachable.contains(&b)&&reachable.contains(&c)&&!reachable.contains(&a));
 assert_eq!(serde_json::to_string(&r).unwrap(),serde_json::to_string(&build_report(&f.repo(),&cfg).unwrap()).unwrap());
}
#[test]
fn report_resolves_native_effect_and_gltf_uri_without_guessing_strings(){
 let f=F::new("native-uri");
 let native="12345678-1234-1234-1234-123456789abc";
 f.write("Shared/F.effect",b"effect");f.write("Shared/F.effect.meta",serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":native})).unwrap());
 f.write("Art/M.mtl",serde_json::to_vec(&serde_json::json!({"__type__":"cc.Material","_effectAsset":{"__uuid__":native},"_techIdx":0,"_props":[{"mainColor":{"__type__":"cc.Color","r":12,"g":34,"b":56,"a":255}}]})).unwrap());
 f.write("Levels/data.bin",[0u8;4]);f.write("Levels/C.gltf",serde_json::to_vec(&serde_json::json!({"asset":{"version":"2.0"},"buffers":[{"uri":"data.bin","byteLength":4}]})).unwrap());
 let repo=f.repo();repo.migrate_identities().unwrap();let cfg=BundleConfig::default();
 let r=build_report(&repo,&cfg).unwrap();
 assert!(r.edges.iter().any(|e|e.from==uuid_for_url("db://assets/Art/M.mtl")&&e.to==uuid_for_url("db://assets/Shared/F.effect")));
 assert!(r.edges.iter().any(|e|e.from==uuid_for_url("db://assets/Levels/C.gltf")&&e.to==uuid_for_url("db://assets/Levels/data.bin")));
 f.write("Levels/data.bin",[0]);assert!(build_report(&repo,&cfg).unwrap().issues.iter().any(|i|i.kind=="truncated-reference"));
}
#[test]
fn malformed_settings_never_overwritten_on_open(){
 let f=F::new("malformed-config");fs::create_dir_all(f.0.join("settings")).unwrap();let file=f.0.join("settings/asset-bundles.json");fs::write(&file,b"invalid").unwrap();
 assert!(BundleStore::new(f.0.clone()).load().is_err());assert_eq!(fs::read(file).unwrap(),b"invalid");
}

#[test]
fn report_export_exclusive_and_never_adds_unregistered_asset(){
 let f=F::new("export");let report=build_report(&f.repo(),&BundleConfig::default()).unwrap();
 let dest=f.0.join("report.json");cocos_editor_rs::infrastructure::asset_bundles::export_report(&f.0,&dest,&report).unwrap();
 let original=fs::read(&dest).unwrap();
 assert!(cocos_editor_rs::infrastructure::asset_bundles::export_report(&f.0,&dest,&report).is_err());
 assert_eq!(fs::read(dest).unwrap(),original);
 let rejected=f.0.join("assets/report.json");assert!(cocos_editor_rs::infrastructure::asset_bundles::export_report(&f.0,&rejected,&report).is_err());assert!(!rejected.exists());
}

#[test]
fn ab1_v1_migration_backup_collect_uuid_move_and_stale_conflict(){
 use cocos_editor_rs::{application::addressables::collect,domain::content_addressables::planner::{Settings,Collector,AddressRule,PackingMode,ArchiveGroup}};
 let f=F::new("ab1-migrate");f.write("Art/A.txt","same");f.write("Shared/B.txt","same");let repo=f.repo();repo.migrate_identities().unwrap();
 let store=BundleStore::new(f.0.clone());let original=store.load().unwrap();let mut cfg=BundleConfig::default();
 cfg.bundles=vec![f.bundle("art","Art",&[]),f.bundle("shared","Shared",&[])];
 let v1=store.save(&original,&cfg,&repo).unwrap();let path=f.0.join("settings/asset-bundles.json");let old=fs::read(&path).unwrap();
 let mut meta=Settings::default();meta.collectors=vec![Collector{bundle_id:"art".into(),kinds:vec!["text".into()],address_rule:AddressRule::RelativePath,labels:vec!["ui".into()]}];
 let meta=collect(&cfg,&meta,&build_report(&repo,&cfg).unwrap()).unwrap();
 assert_eq!(meta.entries.len(),1);assert_eq!(meta.entries[0].address.as_deref(),Some("Art/A.txt"));
 assert_eq!(fs::read(&path).unwrap(),old);
 let mut meta=meta;meta.profiles[0].packing_mode=PackingMode::Custom;meta.profiles[0].archive_groups=vec![ArchiveGroup{id:"frontend".into(),bundle_ids:vec!["art".into(),"shared".into()]}];
 let saved=store.save_addressables(&v1,&cfg,&meta,&repo).unwrap();
 let backup=f.0.join("settings").join(format!("asset-bundles.v1.{}.bak",v1.revision().unwrap()));assert_eq!(fs::read(backup).unwrap(),old);
 assert_eq!(store.load().unwrap().addressables.as_ref(),Some(&meta));assert_eq!(store.load().unwrap().config,cfg);
 assert!(store.save_addressables(&v1,&cfg,&meta,&repo).is_err());
 let moved=repo.rename("db://assets/Art/A.txt","Renamed.txt").unwrap();assert!(moved.ends_with("Renamed.txt"));
 let repeated=collect(&cfg,&meta,&build_report(&repo,&cfg).unwrap()).unwrap();assert_eq!(repeated,meta);
 // Unrelated old v1 editor save preserves the whole v2 section.
 let mut next=cfg.clone();next.main_dependencies=vec!["art".into()];
 let saved=store.save(&saved,&next,&repo).unwrap();assert_eq!(saved.addressables.as_ref(),Some(&meta));
 let mut removed=next.clone();removed.bundles.retain(|b|b.id!="shared");
 let before=fs::read(&path).unwrap();assert!(store.save(&saved,&removed,&repo).is_err());assert_eq!(fs::read(&path).unwrap(),before);
}
#[test]
#[ignore="requires exact paired Engine and trusted Node runtime"]
fn actual_ab1_saved_planner_three_modes(){
 use cocos_editor_rs::{application::addressables::collect,domain::content_addressables::planner::{Settings,Collector,AddressRule,PackingMode,ArchiveGroup,Request,canonical,digest},infrastructure::addressables::plan_saved_with_request};
 let f=F::new("ab1-host");f.write("Art/A.txt","same");f.write("Shared/B.txt","same");let repo=f.repo();repo.migrate_identities().unwrap();
 let cfg=BundleConfig{version:1,main_dependencies:vec![],bundles:vec![f.bundle("art","Art",&[]),f.bundle("shared","Shared",&[])]};
 let store=BundleStore::new(f.0.clone());let mut saved=store.load().unwrap();
 let mut meta=Settings::default();meta.collectors=vec![Collector{bundle_id:"art".into(),kinds:vec!["text".into()],address_rule:AddressRule::RelativePath,labels:vec!["ui".into()]},Collector{bundle_id:"shared".into(),kinds:vec!["text".into()],address_rule:AddressRule::Uuid,labels:vec![]}];
 meta=collect(&cfg,&meta,&build_report(&repo,&cfg).unwrap()).unwrap();
 let mut plans=vec![];
 for (mode,count) in [(PackingMode::PerBundle,4),(PackingMode::PackAll,1),(PackingMode::Custom,3)]{
    meta.profiles[0].packing_mode=mode;meta.profiles[0].archive_groups=if mode==PackingMode::Custom{vec![ArchiveGroup{id:"frontend".into(),bundle_ids:vec!["art".into(),"shared".into()]}]}else{vec![]};
    saved=store.save_addressables(&saved,&cfg,&meta,&repo).unwrap();
    let (v,request)=plan_saved_with_request(&repo).unwrap();let parsed:Request=serde_json::from_str(&request).unwrap();assert_eq!(canonical(&parsed).unwrap(),request.as_bytes());assert_eq!(v["sourceFingerprint"],parsed.source_fingerprint);assert_eq!(digest(&parsed.config).unwrap(),v["configFingerprint"].as_str().unwrap());assert_eq!(v["buildQualified"],false);assert_eq!(v["summary"]["physicalArchives"],count);
    assert_eq!(v["summary"]["uniquePlannedSourceBytes"],4);plans.push(v);
 }
 assert_eq!(plans[0]["logicalFingerprint"],plans[1]["logicalFingerprint"]);
 assert_eq!(plans[1]["logicalFingerprint"],plans[2]["logicalFingerprint"]);
 assert_eq!(plans[0]["catalog"]["assets"],plans[2]["catalog"]["assets"]);
 if let Some(p)=std::env::var_os("COCOS_AB1_EVIDENCE"){fs::write(p,serde_json::to_vec_pretty(&plans).unwrap()).unwrap();}
}

#[test]
#[ignore="requires exact paired Engine, trusted Node and TypeScript 5.8.3"]
fn actual_bf1_saved_bundle_scan(){
 use cocos_editor_rs::{domain::content_addressables::planner::{Settings,PackingMode,ArchiveGroup},infrastructure::bundle_feature_discovery::analyze};
 let f=F::new("bf1-host");
 for (path,class) in [("Main.scene","cc.Camera"),("Levels/Level.scene","cc.AudioSource"),("Art/Art.scene","cc.Graphics")]{
  let mut s=Scene::new(path);let root=s.root;s.node_mut(root).unwrap().components.push(Component{id:ComponentId(3),type_id:class.into(),enabled:true,props:Default::default()});f.write(path,serde_json::to_vec(&s).unwrap());
 }
 f.write("Art/A.txt","same");f.write("Levels/B.txt","same");
 let repo=f.repo();repo.migrate_identities().unwrap();
 let cfg=BundleConfig{version:1,main_dependencies:vec![],bundles:vec![f.bundle("art","Art",&[]),f.bundle("levels","Levels",&["art"])]};
 let store=BundleStore::new(f.0.clone());let mut saved=store.load().unwrap();
 let project=serde_json::json!({"export_presets":{"presets":[{"id":"release","target":"webgl2","mode":"Release","scene_uuid":repo.identity_for_url("db://assets/Main.scene").unwrap(),"bundles":[]}]}});
 let project_path=f.0.join("settings/project.json");let bytes=serde_json::to_vec(&project).unwrap();fs::write(&project_path,&bytes).unwrap();
 let mut meta=Settings::default();let mut plans=vec![];
 for mode in [PackingMode::PerBundle,PackingMode::PackAll,PackingMode::Custom]{
  meta.profiles[0].packing_mode=mode;meta.profiles[0].archive_groups=if mode==PackingMode::Custom{vec![ArchiveGroup{id:"frontend".into(),bundle_ids:vec!["main".into(),"art".into()]}]}else{vec![]};
  saved=store.save_addressables(&saved,&cfg,&meta,&repo).unwrap();let revision=saved.revision().unwrap();
  let r=analyze(&repo,"release",&revision).unwrap().value;assert_eq!(r["layoutStatus"],"checked");assert_eq!(r["stripAllowed"],false);
  assert_eq!(r["discoveryComplete"],true,"{}",r);assert!(!r["startup"]["requiredFeatures"].as_array().unwrap().iter().any(|x|x=="audio"));
  let l=r["bundles"].as_array().unwrap().iter().find(|x|x["id"]=="levels").unwrap();assert!(l["directFeatures"].as_array().unwrap().iter().any(|x|x=="audio"));
  assert!(l["transitiveFeatures"].as_array().unwrap().iter().any(|x|x=="renderer-2d"));
  assert_eq!(fs::read(&project_path).unwrap(),bytes);assert_eq!(store.load().unwrap().revision(),Some(revision));plans.push(r);
 }
 assert_eq!(plans[0]["logicalDemand"],plans[1]["logicalDemand"]);assert_eq!(plans[1]["compilerDemand"],plans[2]["compilerDemand"]);
 assert!(analyze(&repo,"release",&"0".repeat(64)).is_err());
}

#[test]
#[ignore="requires paired Engine, trusted Node/TypeScript and pinned ccbuild"]
fn actual_bf2_saved_split_plan(){
 use cocos_editor_rs::{domain::content_addressables::planner::Settings,infrastructure::bundle_feature_discovery::plan_split};
 let f=F::new("bf2-host");
 for (path,class) in [("Main.scene","cc.Camera"),("Levels/Level.scene","cc.AudioSource"),("Art/Art.scene","cc.Graphics")]{
  let mut s=Scene::new(path);let root=s.root;s.node_mut(root).unwrap().components.push(Component{id:ComponentId(3),type_id:class.into(),enabled:true,props:Default::default()});f.write(path,serde_json::to_vec(&s).unwrap());
 }
 let repo=f.repo();repo.migrate_identities().unwrap();
 let cfg=BundleConfig{version:1,main_dependencies:vec![],bundles:vec![f.bundle("art","Art",&[]),f.bundle("levels","Levels",&["art"])]};
 let store=BundleStore::new(f.0.clone());let saved=store.save_addressables(&store.load().unwrap(),&cfg,&Settings::default(),&repo).unwrap();let revision=saved.revision().unwrap();
 let project=serde_json::json!({"export_presets":{"presets":[{"id":"release","target":"webgl2","mode":"Release","scene_uuid":repo.identity_for_url("db://assets/Main.scene").unwrap(),"bundles":[]}]}});
 let bytes=serde_json::to_vec(&project).unwrap();let path=f.0.join("settings/project.json");fs::write(&path,&bytes).unwrap();
 let r=plan_split(&repo,"release",&revision).unwrap().value;assert_eq!(r["status"],"split-source-advisory");assert_eq!(r["lazyEnabled"],false);
 let m=&r["modes"][2];assert!(m["sizes"]["startupSourceBytes"].as_u64().unwrap()<m["sizes"]["totalSourceBytes"].as_u64().unwrap());
 assert!(m["featureOwners"].as_array().unwrap().iter().any(|x|x["id"]=="audio"&&x["chunkId"]!="boot"));assert_eq!(fs::read(path).unwrap(),bytes);assert_eq!(store.load().unwrap().revision(),Some(revision));
}

#[test]
#[ignore="requires paired Engine, trusted Node/TypeScript, pinned ccbuild"]
fn actual_bf3_saved_compiled_route(){
 use cocos_editor_rs::{domain::content_addressables::planner::Settings,infrastructure::bundle_feature_discovery::compile_split};
 let f=F::new("bf3-host");
 for (path,class) in [("Main.scene","cc.Camera"),("Levels/Level.scene","cc.AudioSource")]{
  let mut s=Scene::new(path);let root=s.root;s.node_mut(root).unwrap().components.push(Component{id:ComponentId(3),type_id:class.into(),enabled:true,props:Default::default()});f.write(path,serde_json::to_vec(&s).unwrap());
 }
 let repo=f.repo();repo.migrate_identities().unwrap();let cfg=BundleConfig{version:1,main_dependencies:vec![],bundles:vec![f.bundle("levels","Levels",&[])]};
 let store=BundleStore::new(f.0.clone());let saved=store.save_addressables(&store.load().unwrap(),&cfg,&Settings::default(),&repo).unwrap();let rev=saved.revision().unwrap();
 let project=serde_json::json!({"export_presets":{"presets":[{"id":"release","target":"webgl2","mode":"Release","scene_uuid":repo.identity_for_url("db://assets/Main.scene").unwrap(),"bundles":[]}]}});
 let path=f.0.join("settings/project.json");let bytes=serde_json::to_vec(&project).unwrap();fs::write(&path,&bytes).unwrap();
 let (out,r)=compile_split(&repo,"release",&rev,false).unwrap();assert!(out.join("bf3-manifest.json").is_file());assert_eq!(r.value["compilerQualified"],true);assert_eq!(r.value["runtimeQualified"],false);assert!(r.value["measurements"]["deferred"]["bytes"].as_u64().unwrap()>0);
 assert_eq!(fs::read(&path).unwrap(),bytes);assert_eq!(store.load().unwrap().revision(),Some(rev));
}

#[test]
#[ignore="requires paired actual BF3 engine output and trusted Engine/Node/TS"]
fn actual_bf4_sealed_route(){
 use cocos_editor_rs::infrastructure::bundle_feature_discovery::seal_bf4;
 let source=PathBuf::from(std::env::var_os("COCOS_BF4_BF3").expect("paired BF3 package"));let v:serde_json::Value=serde_json::from_slice(&fs::read(source.join("bf3-manifest.json")).unwrap()).unwrap();let pin=v["fingerprint"].as_str().unwrap();
 let f=F::new("bf4-host");let (out,r)=seal_bf4(&f.0,&source,pin).unwrap();assert_eq!(r.value["runtimeQualified"],false);assert_eq!(r.value["compiledAbiSha256"],v["abi"]["compiledAbiSha256"]);assert!(out.join("bf4-runtime.mjs").is_file());assert!(out.join("engine").is_dir());assert!(seal_bf4(&f.0,&source,&"0".repeat(64)).is_err());
}

#[test]
#[ignore="requires paired BF5 actual installed package and AB2 archive"]
fn actual_bf5_sealed_binding_route(){
 use cocos_editor_rs::infrastructure::bundle_feature_discovery::seal_bf5;
 use sha2::{Digest,Sha256};
 let root=PathBuf::from(std::env::var_os("COCOS_BF5_EVIDENCE").expect("paired BF5 evidence")).join("qualified");
 let engine=root.join("installed-engine");let archive=root.join("archive-per-bundle");
 let v:serde_json::Value=serde_json::from_slice(&fs::read(engine.join("bf4-receipt.json")).unwrap()).unwrap();let pin=v["fingerprint"].as_str().unwrap();
 let archive_pin=format!("{:x}",Sha256::digest(fs::read(archive.join("ab2-receipt.json")).unwrap()));
 let f=F::new("bf5-host");let (out,r)=seal_bf5(&f.0,&engine,pin,&archive,&archive_pin).unwrap();assert_eq!(r.value["runtimeQualified"],false);assert_eq!(r.value["assets"],6);assert_eq!(r.value["bundles"],4);assert!(out.join("bf5-binding.json").is_file());assert!(out.join("content-addressables/ab4-resource-package.mjs").is_file());assert!(seal_bf5(&f.0,&engine,pin,&archive,&"0".repeat(64)).is_err());
}
