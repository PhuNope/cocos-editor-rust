use cocos_editor_rs::{application::{asset_import::{ImportJob,ImportPreset,ImportOutcome},ports::AssetRepository},
    domain::asset::{AssetTypeTable,uuid_for_url},infrastructure::{asset_import::ImportService,fs_repos::{FsAssetRepository,ProjectPaths}}};
use std::{fs,path::PathBuf,sync::atomic::AtomicBool};
struct F(PathBuf);
impl F{
 fn new(tag:&str)->Self{let p=std::env::temp_dir().join(format!("gd4d-{}-{tag}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(p.join("assets/Moved")).unwrap();Self(p)}
 fn types()->AssetTypeTable{serde_json::from_value(serde_json::json!({"types":[{"id":"texture","label":"Texture","extensions":["png","jpeg"]},{"id":"audio","label":"Audio","extensions":["wav"]},{"id":"animation","label":"Animation","extensions":["anim"]},{"id":"font","label":"Font","extensions":["ttf","otf"]},{"id":"model","label":"Model","extensions":["mesh","gltf","glb"]},{"id":"material","label":"Material","extensions":["mtl"]},{"id":"effect","label":"Effect","extensions":["effect"]}]})).unwrap()}
 fn repo(&self)->FsAssetRepository{FsAssetRepository{paths:ProjectPaths{root:self.0.clone()},types:Self::types(),max_entries:100}}
 fn service(&self)->ImportService{ImportService::new(self.0.clone(),Self::types())}
 fn write(&self,path:&str,bytes:impl AsRef<[u8]>){fs::write(self.0.join("assets").join(path),bytes).unwrap()}
 fn job(&self,path:&str)->ImportJob{let url=format!("db://assets/{path}");ImportJob{uuid:self.repo().identity_for_url(&url).unwrap(),url,preset:ImportPreset::Standard,force:false}}
}
impl Drop for F{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
fn pcm_wav()->Vec<u8>{
 let samples=[0i16,12000,-24000,32767,-32768,0,11000,-12000];
 let mut b=b"RIFF".to_vec();b.extend((36+samples.len() as u32*2).to_le_bytes());b.extend(b"WAVEfmt ");b.extend(16u32.to_le_bytes());b.extend(1u16.to_le_bytes());b.extend(1u16.to_le_bytes());b.extend(8000u32.to_le_bytes());b.extend(16000u32.to_le_bytes());b.extend(2u16.to_le_bytes());b.extend(16u16.to_le_bytes());b.extend(b"data");b.extend((samples.len() as u32*2).to_le_bytes());for s in samples{b.extend(s.to_le_bytes());}b
}
#[test]
fn wav_mesh_texture_have_actual_preview_and_stable_catalog(){
 let f=F::new("pixels");f.write("Hit.wav",pcm_wav());
 f.write("Tri.mesh",br#"{"positions":[0,0,0,2,0,0,0,3,0],"indices":[0,1,2],"colors":[255,0,0,0,255,0,0,0,255]}"#);
 image::RgbaImage::from_pixel(90,45,image::Rgba([31,63,127,255])).save(f.0.join("assets/P.png")).unwrap();
 let s=f.service();let c=AtomicBool::new(false);
 let wav=s.run(&f.job("Hit.wav"),&c).unwrap();assert_eq!(wav.catalog.kind,"audio");assert!(wav.catalog.details.iter().any(|s|s.contains("8000 Hz")));assert!(wav.thumbnail.unwrap().rgba.chunks_exact(4).any(|p|p==[90,220,192,255]));
 let mesh=s.run(&f.job("Tri.mesh"),&c).unwrap();assert_eq!(mesh.catalog.subassets[0].kind,"mesh");assert!(mesh.thumbnail.unwrap().rgba.chunks_exact(4).any(|p|p==[90,220,192,255]));
 let p=s.run(&f.job("P.png"),&c).unwrap();assert!(p.catalog.details.iter().any(|s|s.contains("90 × 45")));
 assert_eq!(p.catalog.subassets.len(),2);
}
#[test]
fn gltf_external_buffer_fingerprint_and_slot_ids_survive_move(){
 let f=F::new("gltf");f.write("data.bin",[0u8;36]);
 let json=serde_json::json!({"asset":{"version":"2.0"},"buffers":[{"uri":"data.bin","byteLength":36}],
  "bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}],
  "meshes":[{"name":"Tri","primitives":[{"attributes":{"POSITION":0}}]}],"nodes":[{"mesh":0}],
  "scenes":[{"nodes":[0]}],"animations":[{"name":"Move","samplers":[{"input":0,"output":0}],"channels":[{"sampler":0,"target":{"node":0,"path":"translation"}}]} ]});
 f.write("A.gltf",serde_json::to_vec(&json).unwrap());let repo=f.repo();repo.migrate_identities().unwrap();
 let j=f.job("A.gltf");let c=AtomicBool::new(false);let s=f.service();let a=s.run(&j,&c).unwrap();
 assert!(a.catalog.subassets.iter().any(|v|v.kind=="animation"&&v.name=="Move"));
 let ids=a.catalog.subassets.iter().map(|v|v.id.clone()).collect::<Vec<_>>();
 assert_eq!(s.run(&j,&c).unwrap().outcome,ImportOutcome::CacheHit);
 f.write("data.bin",[1u8;36]);let b=s.run(&j,&c).unwrap();assert_ne!(a.fingerprint,b.fingerprint);assert_eq!(ids,b.catalog.subassets.iter().map(|v|v.id.clone()).collect::<Vec<_>>());
 let moved=repo.move_asset("db://assets/A.gltf","db://assets/Moved").unwrap();repo.move_asset("db://assets/data.bin","db://assets/Moved").unwrap();
 let mut j2=j.clone();j2.url=moved;assert_eq!(s.run(&j2,&c).unwrap().outcome,ImportOutcome::CacheHit);
 let old=fs::read(s.record_path(&j.uuid).unwrap()).unwrap();let mut bad=json;bad["buffers"][0]["uri"]=serde_json::json!("../data.bin");f.write("Moved/A.gltf",serde_json::to_vec(&bad).unwrap());
 assert!(s.run(&j2,&c).is_err());assert_eq!(fs::read(s.record_path(&j.uuid).unwrap()).unwrap(),old);
}
#[test]
fn material_import_uses_native_effect_and_project_texture_hashes(){
 let f=F::new("material");let native="12345678-1234-1234-1234-123456789abc";
 f.write("Color.effect",b"test");f.write("Color.effect.meta",serde_json::to_vec(&serde_json::json!({"importer":"effect","uuid":native})).unwrap());
 image::RgbaImage::from_pixel(4,4,image::Rgba([31,63,127,255])).save(f.0.join("assets/P.png")).unwrap();
 let texture=uuid_for_url("db://assets/P.png");
 f.write("Color.mtl",serde_json::to_vec(&serde_json::json!({"__type__":"cc.Material","_effectAsset":{"__uuid__":native},"_techIdx":0,"_props":[{"mainColor":{"__type__":"cc.Color","r":12,"g":34,"b":56,"a":255},"albedoTexture":{"__expectedType__":"cc.Texture2D","__uuid__":texture}}]})).unwrap());
 let s=f.service();let j=f.job("Color.mtl");let cancel=AtomicBool::new(false);
 let a=s.run(&j,&cancel).unwrap();assert_eq!(a.catalog.subassets[0].kind,"material-pass");assert_eq!(&a.thumbnail.unwrap().rgba[..4],&[12,34,56,255]);
 f.write("Color.effect",b"changed");assert_ne!(a.fingerprint,s.run(&j,&cancel).unwrap().fingerprint);
}

#[test]
fn font_sfnt_metrics_and_glb_catalog_validate_container_and_preserve_old(){
 let f=F::new("font-glb");let mut font=vec![0u8;12+3*16+54+6+4];
 font[..4].copy_from_slice(&[0,1,0,0]);font[4..6].copy_from_slice(&3u16.to_be_bytes());
 for (i,(tag,off,len)) in [(b"head",60u32,54u32),(b"maxp",114,6),(b"cmap",120,4)].iter().enumerate(){
  let p=12+i*16;font[p..p+4].copy_from_slice(*tag);font[p+8..p+12].copy_from_slice(&off.to_be_bytes());font[p+12..p+16].copy_from_slice(&len.to_be_bytes());
 }
 font[72..76].copy_from_slice(&0x5f0f3cf5u32.to_be_bytes());font[78..80].copy_from_slice(&1000u16.to_be_bytes());font[118..120].copy_from_slice(&42u16.to_be_bytes());
 f.write("Face.ttf",&font);
 let s=f.service();let c=AtomicBool::new(false);let job=f.job("Face.ttf");let r=s.run(&job,&c).unwrap();assert_eq!(r.catalog.kind,"font");assert!(r.catalog.details.iter().any(|s|s.contains("42 glyphs")));
 let cache=s.record_path(&job.uuid).unwrap();let prior=fs::read(&cache).unwrap();font[20..24].copy_from_slice(&9999u32.to_be_bytes());f.write("Face.ttf",font);
 assert!(s.run(&job,&c).is_err());assert_eq!(fs::read(cache).unwrap(),prior);
 let mut json=serde_json::to_vec(&serde_json::json!({"asset":{"version":"2.0"},"nodes":[{"name":"Root"}],"scenes":[{"nodes":[0]}]})).unwrap();while json.len()%4!=0{json.push(b' ');}
 let mut glb=b"glTF".to_vec();glb.extend(2u32.to_le_bytes());glb.extend((20+json.len() as u32).to_le_bytes());glb.extend((json.len() as u32).to_le_bytes());glb.extend(b"JSON");glb.extend(json);
 f.write("Scene.glb",&glb);let j=f.job("Scene.glb");let r=s.run(&j,&c).unwrap();assert!(r.catalog.subassets.iter().any(|v|v.name=="Root"&&v.kind=="node"));
 let prior=fs::read(s.record_path(&j.uuid).unwrap()).unwrap();glb[8]=0;f.write("Scene.glb",glb);assert!(s.run(&j,&c).is_err());assert_eq!(fs::read(s.record_path(&j.uuid).unwrap()).unwrap(),prior);
}

#[test]
fn native_animation_catalog_uses_real_clip_header_and_track_table(){
 let f=F::new("anim");let raw=serde_json::json!([{"__type__":"cc.AnimationClip","_name":"Move","_duration":1.25,"sample":30,"_tracks":[{"__id__":1}]},{"__type__":"cc.animation.VectorTrack"}]);
 f.write("Move.anim",serde_json::to_vec(&raw).unwrap());
 let j=f.job("Move.anim");let s=f.service();let cancel=AtomicBool::new(false);
 let c=s.run(&j,&cancel).unwrap();assert_eq!(c.catalog.kind,"animation");assert_eq!(c.catalog.subassets.len(),2);assert!(c.catalog.details[0].contains("1.250"));
 let p=s.record_path(&j.uuid).unwrap();let prior=fs::read(&p).unwrap();let mut bad=raw;bad[0]["_tracks"][0]["__id__"]=serde_json::json!(99);f.write("Move.anim",serde_json::to_vec(&bad).unwrap());assert!(s.run(&j,&cancel).is_err());assert_eq!(fs::read(p).unwrap(),prior);
}
