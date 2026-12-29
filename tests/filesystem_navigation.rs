use cocos_editor_rs::{application::{ports::{AssetRepository,SettingsStore},settings::SettingsScope,
    filesystem::{FavoriteAssets,resolve_entry,dependency_owners},recent_assets::RecentAsset,search::SearchQuery},
    domain::{asset::{AssetTypeTable,uuid_for_url},Scene,Value,Component,ComponentId},
    infrastructure::fs_repos::{FsAssetRepository,FsSettingsStore,ProjectPaths}};
use std::{fs,path::PathBuf};
struct Fixture(PathBuf);
impl Fixture{
    fn new(tag:&str)->Self{
        let p=std::env::temp_dir().join(format!("cocos-gd4b-{}-{tag}",std::process::id()));
        let _=fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("assets/Textures")).unwrap();
        fs::create_dir_all(p.join("assets/Moved")).unwrap();
        Self(p)
    }
    fn repo(&self)->FsAssetRepository{
        let types:AssetTypeTable=serde_json::from_value(serde_json::json!({"types":[
            {"id":"texture","label":"Texture","extensions":["png"]},{"id":"scene","label":"Scene","extensions":["scene"]},
            {"id":"prefab","label":"Prefab","extensions":["prefab"]},{"id":"scriptable","label":"Data","extensions":["asset"]},
            {"id":"material","label":"Material","extensions":["mtl"]},{"id":"effect","label":"Effect","extensions":["effect"]},
            {"id":"renderer","label":"Renderer","extensions":["renderer"]}]})).unwrap();
        FsAssetRepository{paths:ProjectPaths{root:self.0.clone()},types,max_entries:100}
    }
    fn write(&self,name:&str,bytes:impl AsRef<[u8]>){fs::write(self.0.join("assets").join(name),bytes).unwrap();}
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn filesystem_pins_and_recents_follow_stable_id_not_old_url_replacement(){
    let f=Fixture::new("pins");f.write("Textures/A.png",b"a");
    let repo=f.repo();let old="db://assets/Textures/A.png";let id=uuid_for_url(old);
    let entry=RecentAsset{uuid:id.clone(),url:old.into()};
    let mut favorites=FavoriteAssets::default();assert!(favorites.toggle(entry.clone()).unwrap());
    repo.migrate_identities().unwrap();
    let moved=repo.move_asset(old,"db://assets/Moved").unwrap();
    repo.create_file("db://assets/Textures","A.png",b"new").unwrap();
    let current=repo.scan().unwrap();
    assert_eq!(resolve_entry(&entry,&current,true).unwrap().url,moved);
    assert!(resolve_entry(&entry,&current,false).is_none());
    let mut duplicate=current.clone();duplicate.push(resolve_entry(&entry,&current,true).unwrap().clone());
    assert!(resolve_entry(&entry,&duplicate,true).is_none());
    let store=FsSettingsStore{user_dir:f.0.join("user"),project:ProjectPaths{root:f.0.clone()}};
    store.save(SettingsScope::FavoriteAssets,&favorites.json()).unwrap();
    let mut reopened=FavoriteAssets::from_json(&store.load(SettingsScope::FavoriteAssets).unwrap());
    assert_eq!(reopened.entries(),favorites.entries());
    assert!(!reopened.toggle(RecentAsset{uuid:id,url:moved}).unwrap());
    assert!(reopened.entries().is_empty());
    let other=FsSettingsStore{user_dir:f.0.join("user"),project:ProjectPaths{root:f.0.join("other")}};
    assert!(other.load(SettingsScope::FavoriteAssets).is_none());
}
#[test]
fn filesystem_search_matches_path_uuid_and_type_without_changing_node_search(){
    let f=Fixture::new("search");f.write("Textures/A.png",b"a");let assets=f.repo().scan().unwrap();
    let a=assets.iter().find(|a|a.name=="A.png").unwrap();
    assert!(SearchQuery::parse("textures t:texture").matches_asset(a));
    assert!(SearchQuery::parse(&a.uuid).matches_asset(a));
    assert!(!SearchQuery::parse("textures t:scene").matches_asset(a));
    assert!(SearchQuery::parse("textures t:folder").matches_asset(assets.iter().find(|a|a.name=="Textures").unwrap()));
}
#[test]
fn dependency_owners_find_typed_nested_refs_ignore_strings_and_track_moved_uuid(){
    let f=Fixture::new("owners");f.write("Textures/A.png",b"a");
    let repo=f.repo();repo.migrate_identities().unwrap();
    let id=repo.identity_for_url("db://assets/Textures/A.png").unwrap();
    let mut scene=Scene::new("Scene");let root=scene.root;
    scene.node_mut(root).unwrap().components.push(Component{id:ComponentId(3),type_id:"game.Test".into(),enabled:false,
        props:std::collections::BTreeMap::from([("nested".into(),Value::Array(vec![Value::Object{type_id:"game.Nested".into(),fields:std::collections::BTreeMap::from([("asset".into(),Value::Asset(Some(id.clone())))])}])),("string".into(),Value::String(id.clone()))])});
    let text=serde_json::to_vec(&scene).unwrap();repo.create_file("db://assets","Owner.scene",&text).unwrap();
    let fake=serde_json::json!({"__type__":"game.Text","props":{"text":{"t":"string","v":id}}});
    repo.create_file("db://assets","String.asset",&serde_json::to_vec(&fake).unwrap()).unwrap();
    repo.create_file("db://assets","Broken.scene",b"invalid").unwrap();
    let moved=repo.move_asset("db://assets/Textures/A.png","db://assets/Moved").unwrap();
    let before=fs::read(f.0.join("assets/Owner.scene")).unwrap();
    let report=dependency_owners(&repo,&RecentAsset{uuid:id,url:moved}).unwrap();
    assert_eq!(report.owners.len(),1);
    assert_eq!(report.owners[0].asset.url,"db://assets/Owner.scene");
    assert_eq!(report.owners[0].references,1);
    assert_eq!(report.skipped.len(),1);
    assert_eq!(fs::read(f.0.join("assets/Owner.scene")).unwrap(),before);
}

#[test]
fn dependency_owners_resolve_variant_base_and_native_effect_metadata(){
    use cocos_editor_rs::domain::prefab::{PrefabAsset,PrefabVariant,VariantOverrides};
    let f=Fixture::new("variant-effect");
    let base=Scene::new("Base");let (root,nodes)=base.prefab_parts();
    f.write("Base.prefab",PrefabAsset{kind:"prefab".into(),root,nodes}.to_json());
    let base_id=uuid_for_url("db://assets/Base.prefab");
    f.write("Variant.prefab",PrefabVariant::new(&base_id,"db://assets/Base.prefab",VariantOverrides::default()).to_json());
    let native="12345678-1234-1234-1234-123456789abc";
    f.write("Color.effect",b"effect");
    f.write("Color.effect.meta",serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":native})).unwrap());
    f.write("Color.mtl",serde_json::to_vec(&serde_json::json!({"__type__":"cc.Material","_effectAsset":{"__uuid__":native},"_techIdx":0,"_props":[{"mainColor":{"__type__":"cc.Color","r":255,"g":255,"b":255,"a":255}}]})).unwrap());
    let repo=f.repo();repo.migrate_identities().unwrap();
    let base_moved=repo.move_asset("db://assets/Base.prefab","db://assets/Moved").unwrap();
    let report=dependency_owners(&repo,&RecentAsset{uuid:base_id,url:base_moved}).unwrap();
    assert!(report.skipped.is_empty(),"{:?}",report.skipped);
    assert_eq!(report.owners.iter().map(|o|o.asset.url.as_str()).collect::<Vec<_>>(),["db://assets/Variant.prefab"]);
    let effect=RecentAsset{uuid:uuid_for_url("db://assets/Color.effect"),url:"db://assets/Color.effect".into()};
    let report=dependency_owners(&repo,&effect).unwrap();
    assert_eq!(report.owners.iter().map(|o|o.asset.url.as_str()).collect::<Vec<_>>(),["db://assets/Color.mtl"]);
    repo.create_file("db://assets","Duplicate.effect",b"effect").unwrap();
    f.write("Duplicate.effect.meta",serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":native})).unwrap());
    assert!(dependency_owners(&repo,&effect).is_err());
}
#[test]
fn dependency_audit_reports_oversize_without_claiming_zero_owners(){
    let f=Fixture::new("oversize");f.write("Textures/A.png",b"a");f.write("Big.scene",vec![b' ';512*1024+1]);
    let report=dependency_owners(&f.repo(),&RecentAsset{uuid:uuid_for_url("db://assets/Textures/A.png"),url:"db://assets/Textures/A.png".into()}).unwrap();
    assert_eq!(report.scanned,0);assert_eq!(report.skipped.len(),1);assert!(report.skipped[0].contains("budget"));
}
