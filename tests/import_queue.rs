use cocos_editor_rs::{application::{asset_import::{ImportJob,ImportPreset,ImportOutcome},ports::AssetRepository},
    domain::asset::{AssetTypeTable,uuid_for_url},
    infrastructure::{asset_import::{ImportService,ImportQueue},fs_repos::{ProjectPaths,FsAssetRepository}}};
use std::{fs,path::PathBuf,sync::atomic::AtomicBool,time::{Duration,Instant}};
struct Fixture(PathBuf);
impl Fixture{
 fn new(tag:&str)->Self{
  let p=std::env::temp_dir().join(format!("cocos-gd4c-{}-{tag}",std::process::id()));let _=fs::remove_dir_all(&p);
  fs::create_dir_all(p.join("assets/Moved")).unwrap();Self(p)
 }
 fn types()->AssetTypeTable{serde_json::from_value(serde_json::json!({"types":[{"id":"texture","label":"Texture","extensions":["png","jpg","jpeg"]},{"id":"renderer","label":"Renderer","extensions":["renderer"]}]})).unwrap()}
 fn service(&self)->ImportService{ImportService::new(self.0.clone(),Self::types())}
 fn repo(&self)->FsAssetRepository{FsAssetRepository{paths:ProjectPaths{root:self.0.clone()},types:Self::types(),max_entries:100}}
 fn png(&self,name:&str,color:[u8;4]){image::RgbaImage::from_pixel(180,90,image::Rgba(color)).save(self.0.join("assets").join(name)).unwrap()}
 fn job(&self,url:&str,preset:ImportPreset,force:bool)->ImportJob{ImportJob{uuid:self.repo().identity_for_url(url).unwrap(),url:url.into(),preset,force}}
}
impl Drop for Fixture{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
#[test]
fn texture_import_cache_reopens_and_moves_by_uuid_with_real_thumbnail(){
 let f=Fixture::new("texture");f.png("A.png",[12,34,56,255]);let repo=f.repo();repo.migrate_identities().unwrap();
 let job=f.job("db://assets/A.png",ImportPreset::Small,false);let cancel=AtomicBool::new(false);
 let first=f.service().run(&job,&cancel).unwrap();assert_eq!(first.outcome,ImportOutcome::Imported);
 let thumb=first.thumbnail.unwrap();assert_eq!((thumb.width,thumb.height),(64,32));assert_eq!(&thumb.rgba[..4],&[12,34,56,255]);
 let cached=f.service().run(&job,&cancel).unwrap();assert_eq!(cached.outcome,ImportOutcome::CacheHit);assert_eq!(first.fingerprint,cached.fingerprint);
 let moved=repo.move_asset(&job.url,"db://assets/Moved").unwrap();let mut moved_job=job.clone();moved_job.url=moved;
 let hit=f.service().run(&moved_job,&cancel).unwrap();assert_eq!(hit.outcome,ImportOutcome::CacheHit);
 moved_job.force=true;assert_eq!(f.service().run(&moved_job,&cancel).unwrap().outcome,ImportOutcome::Imported);
 assert_eq!(image::open(f.0.join("assets/Moved/A.png")).unwrap().to_rgba8().get_pixel(0,0).0,[12,34,56,255]);
}
#[test]
fn changed_settings_source_and_dependencies_invalidate_cache(){
 let f=Fixture::new("fingerprints");f.png("A.png",[10,20,30,255]);
 let cancel=AtomicBool::new(false);let s=f.service();let mut j=f.job("db://assets/A.png",ImportPreset::Small,false);
 let a=s.run(&j,&cancel).unwrap();j.preset=ImportPreset::Large;let b=s.run(&j,&cancel).unwrap();assert_ne!(a.fingerprint,b.fingerprint);
 f.png("A.png",[11,20,30,255]);let c=s.run(&j,&cancel).unwrap();assert_ne!(b.fingerprint,c.fingerprint);
 let id=uuid_for_url("db://assets/A.png");
 fs::write(f.0.join("assets/F.renderer"),serde_json::to_vec(&serde_json::json!({"version":1,"features":[{"enabled":true,"props":{"overrideMaterial":{"t":"asset","v":id}}}]})).unwrap()).unwrap();
 let r=f.job("db://assets/F.renderer",ImportPreset::Standard,false);
 let before=s.run(&r,&cancel).unwrap();assert_eq!(before.outcome,ImportOutcome::Imported);
 f.png("A.png",[12,20,30,255]);let after=s.run(&r,&cancel).unwrap();assert_ne!(before.fingerprint,after.fingerprint);assert_eq!(after.outcome,ImportOutcome::Imported);
 let record=s.record_path(&r.uuid).unwrap();let prior=fs::read(&record).unwrap();
 fs::remove_file(f.0.join("assets/A.png")).unwrap();assert!(s.run(&r,&cancel).is_err());assert_eq!(fs::read(record).unwrap(),prior);
}
#[test]
fn invalid_cancel_missing_dependency_preserve_previous_cache_and_source(){
 let f=Fixture::new("failure");f.png("A.png",[1,2,3,255]);let s=f.service();let mut j=f.job("db://assets/A.png",ImportPreset::Small,false);
 let cancel=AtomicBool::new(false);s.run(&j,&cancel).unwrap();let record=s.record_path(&j.uuid).unwrap();let prior=fs::read(&record).unwrap();
 fs::write(f.0.join("assets/A.png"),b"bad image").unwrap();assert!(s.run(&j,&cancel).is_err());assert_eq!(fs::read(&record).unwrap(),prior);
 assert_eq!(fs::read(f.0.join("assets/A.png")).unwrap(),b"bad image");
 f.png("A.png",[10,20,30,255]);j.force=true;cancel.store(true,std::sync::atomic::Ordering::Relaxed);
 assert!(s.run(&j,&cancel).is_err());assert_eq!(fs::read(&record).unwrap(),prior);
}
#[test]
fn worker_queue_returns_actual_outcomes_and_is_bounded(){
 let f=Fixture::new("queue");f.png("A.png",[1,2,3,255]);let j=f.job("db://assets/A.png",ImportPreset::Small,false);
 assert!(ImportQueue::start(f.service(),vec![j.clone();129]).is_err());
 let mut q=ImportQueue::start(f.service(),vec![j]).unwrap();let start=Instant::now();let mut results=Vec::new();
 while !q.is_finished(){results.extend(q.drain());assert!(start.elapsed()<Duration::from_secs(20));std::thread::sleep(Duration::from_millis(10));}
 results.extend(q.drain());assert_eq!(results.len(),1);assert_eq!(results[0].result.as_ref().unwrap().outcome,ImportOutcome::Imported);
}

#[test]
fn corrupted_cache_is_not_reused_and_reimport_regenerates(){
 let f=Fixture::new("corrupt");f.png("A.png",[6,7,8,255]);let s=f.service();let j=f.job("db://assets/A.png",ImportPreset::Small,false);let cancel=AtomicBool::new(false);
 let first=s.run(&j,&cancel).unwrap();let p=s.record_path(&j.uuid).unwrap();
 let mut data=fs::read(&p).unwrap();let last=data.len()-1;data[last]^=0xff;fs::write(&p,data).unwrap();
 let fresh=s.run(&j,&cancel).unwrap();assert_eq!(fresh.outcome,ImportOutcome::Imported);assert_eq!(first.fingerprint,fresh.fingerprint);
 assert_eq!(s.run(&j,&cancel).unwrap().outcome,ImportOutcome::CacheHit);
}
