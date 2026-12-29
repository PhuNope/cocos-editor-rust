use cocos_editor_rs::{application::ports::AssetRepository,
 domain::{asset::{AssetTypeTable,uuid_for_url},asset_identity::IdentityStatus},
 infrastructure::fs_repos::{FsAssetRepository,ProjectPaths}};
use std::{fs,path::PathBuf};
struct Fixture(PathBuf);
impl Fixture {
    fn new(tag:&str)->Self{
        let p=std::env::temp_dir().join(format!("cocos-gd4a-{}-{tag}",std::process::id()));
        let _=fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("assets/Folder")).unwrap();
        fs::create_dir_all(p.join("assets/Dest")).unwrap();
        fs::write(p.join("assets/Folder/A.prefab"),b"asset bytes").unwrap();
        fs::write(p.join("assets/Folder/A.prefab.meta"),b"opaque Cocos meta").unwrap();
        Self(p)
    }
    fn repo(&self)->FsAssetRepository{
        FsAssetRepository{paths:ProjectPaths{root:self.0.clone()},types:AssetTypeTable::default(),max_entries:100}
    }
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
const OLD:&str="db://assets/Folder/A.prefab";
#[test]
fn stable_asset_migration_move_rename_and_cold_reopen_preserve_reference_identity(){
    let f=Fixture::new("move");let repo=f.repo();
    let id=uuid_for_url(OLD);
    assert_eq!(repo.scan().unwrap().iter().find(|a|a.url==OLD).unwrap().uuid,id);
    assert!(!f.0.join("settings/asset-identities.json").exists());
    repo.migrate_identities().unwrap();
    let moved=repo.move_asset("db://assets/Folder","db://assets/Dest").unwrap();
    assert_eq!(moved,"db://assets/Dest/Folder");
    let renamed=repo.rename("db://assets/Dest/Folder/A.prefab","B.prefab").unwrap();
    assert_eq!(f.repo().identity_for_url(&renamed).unwrap(),id);
    assert_eq!(fs::read(f.0.join("assets/Dest/Folder/B.prefab.meta")).unwrap(),b"opaque Cocos meta");
    let scanned=f.repo().scan().unwrap();
    assert_eq!(scanned.iter().find(|a|a.uuid==id).unwrap().url,renamed);
    assert!(!scanned.iter().any(|a|a.url==OLD));
    assert!(repo.move_asset("db://assets/Dest","db://assets/Dest/Folder").is_err());
}
#[test]
fn external_rename_is_not_guessed_and_explicit_prefix_repair_preserves_ids(){
    let f=Fixture::new("external");let repo=f.repo();
    repo.migrate_identities().unwrap();
    fs::rename(f.0.join("assets/Folder"),f.0.join("assets/Renamed")).unwrap();
    assert!(repo.scan().is_err());
    assert!(repo.migrate_identities().is_err());
    assert!(repo.identity_report().unwrap().rows.iter().any(|r|r.url==OLD&&r.status==IdentityStatus::Missing));
    repo.repair_identity_move("db://assets/Folder","db://assets/Renamed").unwrap();
    let new="db://assets/Renamed/A.prefab";
    assert_eq!(f.repo().identity_for_url(new).unwrap(),uuid_for_url(OLD));
    assert!(repo.scan().is_ok());
}
#[test]
fn copied_metadata_collision_requires_explicit_survivor_and_does_not_rewrite_sources(){
    let f=Fixture::new("collision");let repo=f.repo();repo.migrate_identities().unwrap();
    fs::write(f.0.join("assets/Copy.prefab"),b"copy").unwrap();
    let meta=f.0.join("settings/asset-identities.json");
    let mut j:serde_json::Value=serde_json::from_slice(&fs::read(&meta).unwrap()).unwrap();
    j["rows"].as_array_mut().unwrap().push(serde_json::json!({"url":"db://assets/Copy.prefab","uuid":uuid_for_url(OLD),"is_dir":false}));
    fs::write(&meta,serde_json::to_vec(&j).unwrap()).unwrap();
    assert!(repo.scan().is_err());
    repo.repair_identity_collision(OLD,"db://assets/Copy.prefab").unwrap();
    assert_eq!(repo.identity_for_url(OLD).unwrap(),uuid_for_url(OLD));
    assert_ne!(repo.identity_for_url("db://assets/Copy.prefab").unwrap(),uuid_for_url(OLD));
    assert_eq!(fs::read(f.0.join("assets/Copy.prefab")).unwrap(),b"copy");
}
#[test]
fn retired_id_is_never_reused_at_old_url_and_malformed_metadata_is_not_overwritten(){
    let f=Fixture::new("retire");let repo=f.repo();
    repo.migrate_identities().unwrap();let old=repo.identity_for_url(OLD).unwrap();
    fs::remove_file(f.0.join("assets/Folder/A.prefab")).unwrap();
    repo.retire_missing_identity(OLD).unwrap();
    fs::write(f.0.join("assets/Folder/A.prefab"),b"replacement").unwrap();
    assert!(repo.scan().is_err());
    repo.migrate_identities().unwrap();assert_ne!(repo.identity_for_url(OLD).unwrap(),old);
    let meta=f.0.join("settings/asset-identities.json");
    fs::write(&meta,b"not metadata").unwrap();
    assert!(repo.migrate_identities().is_err());assert_eq!(fs::read(meta).unwrap(),b"not metadata");
}
#[test]
fn stable_native_prefab_catalog_resolves_moved_id_not_old_url_replacement(){
    use cocos_editor_rs::domain::{Scene,prefab::{PrefabAsset,PrefabFile,PrefabVariant,VariantOverrides}};
    use cocos_editor_rs::infrastructure::scene_export::prefab::PrefabCatalog;
    let old="db://assets/Base.prefab";let moved="db://assets/Moved/Base.prefab";
    let id=uuid_for_url(old);let other=uuid_for_url("db://assets/other");
    let mut base=Scene::new("Base");base.create_node(base.root,"Original",None).unwrap();
    let (root,nodes)=base.prefab_parts();
    let original=PrefabAsset{kind:"prefab".into(),root,nodes};
    let mut replacement=Scene::new("Replacement");replacement.create_node(replacement.root,"Incorrect",None).unwrap();
    let (root,nodes)=replacement.prefab_parts();
    let replacement=PrefabAsset{kind:"prefab".into(),root,nodes};
    let mut catalog=PrefabCatalog::default();catalog.require_stable_identities(true);
    catalog.insert_with_uuid(moved.into(),id.clone(),PrefabFile::Prefab(original)).unwrap();
    catalog.insert_with_uuid(old.into(),other,PrefabFile::Prefab(replacement)).unwrap();
    catalog.insert("db://assets/Variant.prefab".into(),PrefabFile::Variant(PrefabVariant::new(&id,old,VariantOverrides::default()))).unwrap();
    let resolved=catalog.resolve_all().unwrap();
    assert!(resolved["db://assets/Variant.prefab"].asset.nodes.iter().any(|n|n.name=="Original"));
    assert!(!resolved["db://assets/Variant.prefab"].asset.nodes.iter().any(|n|n.name=="Incorrect"));
}
#[test]
fn migrated_project_admits_editor_creation_and_requires_registration_of_external_files(){
    let f=Fixture::new("new");let repo=f.repo();repo.migrate_identities().unwrap();
    let url=repo.create_file("db://assets","New.txt",b"new").unwrap();
    assert_eq!(repo.identity_for_url(&url).unwrap(),uuid_for_url(&url));
    assert!(repo.scan().is_ok());
    fs::write(f.0.join("assets/External.txt"),b"external").unwrap();
    assert!(repo.identity_for_url("db://assets/External.txt").is_err());
    assert!(repo.scan().is_err());
    repo.migrate_identities().unwrap();
    assert!(repo.scan().is_ok());
}
