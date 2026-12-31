//! Explicit bounded worker. A single atomic cache record holds a verified
//! header and payload. No runtime build consumes this cache.
use std::{collections::{BTreeMap,BTreeSet},fs,io::Cursor,path::{Path,PathBuf},
    sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},thread};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use crate::{application::{asset_import::*,ports::AssetRepository},
    domain::{Value,asset::{AssetInfo,AssetTypeTable},renderer_asset::RendererAsset}};
use super::{asset_identity,atomic_scene_file,fs_repos::{FsAssetRepository,ProjectPaths},web_compilation::read_plain};

mod formats;
pub(super) fn model_dependency_uris(bytes:&[u8],uuid:&str,glb:bool)->Result<Vec<(String,u64)>,String>{
    Ok(formats::gltf(bytes,uuid,glb)?.uris.into_iter().collect())
}
const VERSION:u32=2;
const MAX_SOURCE:u64=16*1024*1024;
const MAX_DEP_TOTAL:u64=32*1024*1024;
const MAX_RECORD:usize=2*1024*1024;
const MAGIC:&[u8;4]=b"CIR1";
fn hex(bytes:&[u8])->String{bytes.iter().map(|b|format!("{b:02x}")).collect()}
fn sha(bytes:&[u8])->String{hex(&Sha256::digest(bytes))}
fn valid_uuid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if matches!(i,8|13|18|23){b==b'-'}else{b.is_ascii_digit()||(b'a'..=b'f').contains(&b)})}
fn cancelled(c:&AtomicBool)->Result<(),String>{if c.load(Ordering::Acquire){Err("Cancelled".into())}else{Ok(())}}
fn check_plain(path:&Path,folder:bool)->Result<(),String>{
    match fs::symlink_metadata(path){
        Ok(m) if asset_identity::plain_asset(&m)&&(if folder{m.is_dir()}else{m.is_file()})=>Ok(()),
        Ok(_)=>Err("Import cache must stay inside plain project directories/files".into()),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e.to_string())
    }
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Fingerprint{
    version:u32,uuid:String,importer:String,format:String,preset:ImportPreset,source_sha:String,dependencies:BTreeMap<String,String>
}
impl Fingerprint{fn digest(&self)->Result<String,String>{serde_json::to_vec(self).map(|b|sha(&b)).map_err(|e|e.to_string())}}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Header{input:Fingerprint,fingerprint:String,payload_sha:String,width:u32,height:u32,catalog_sha:String,catalog:ImportCatalog}
struct Snapshot{input:Fingerprint,source:Vec<u8>,url:String}
fn collect_refs(v:&Value,out:&mut BTreeSet<String>){
    match v{Value::Asset(Some(id))=>{out.insert(id.clone());},Value::Array(a)=>for v in a{collect_refs(v,out)},
        Value::Object{fields,..}=>for v in fields.values(){collect_refs(v,out)},_=>{}}
}
fn exact<'a>(assets:&'a [AssetInfo],id:&str)->Result<&'a AssetInfo,String>{
    let mut matches=assets.iter().filter(|a|a.uuid==id&&!a.is_dir);
    let a=matches.next().ok_or("Import source/dependency missing")?;
    if matches.next().is_some(){return Err("Ambiguous import UUID".into())}
    Ok(a)
}
#[derive(Clone)]
pub struct ImportService{root:PathBuf,types:AssetTypeTable,hooks:crate::extension::sdk::Hooks}
impl ImportService{
    pub fn new(root:PathBuf,types:AssetTypeTable)->Self{Self{root,types,hooks:Default::default()}}
    pub(crate) fn with_plugin_hooks(mut self,hooks:crate::extension::sdk::Hooks)->Self{self.hooks=hooks;self}
    fn repo(&self)->FsAssetRepository{FsAssetRepository{paths:ProjectPaths{root:self.root.clone()},types:self.types.clone(),max_entries:10000}}
    pub fn record_path(&self,uuid:&str)->Result<PathBuf,String>{
        if !valid_uuid(uuid){return Err("Invalid import UUID".into())}
        let temp=self.root.join("temp");let base=temp.join("cocos-import-v1");
        check_plain(&temp,true)?;check_plain(&base,true)?;
        let path=base.join(format!("{uuid}.cache"));check_plain(&path,false)?;Ok(path)
    }
    fn snapshot(&self,job:&ImportJob,control:&AtomicBool)->Result<Snapshot,String>{
        cancelled(control)?;
        if !valid_uuid(&job.uuid){return Err("Invalid import UUID".into())}
        let repo=self.repo();let assets=repo.scan()?;
        let a=exact(&assets,&job.uuid)?;
        if !repo.identity_migrated()&&a.url!=job.url{return Err("Legacy import source moved; queue again".into())}
        if !supported(a){return Err("Unsupported GD4c importer".into())}
        let path=asset_identity::plain_path(&repo.paths,&a.url)?;
        self.hooks.check_import(&a.asset_type,a.size)?;
        let source=read_plain(&path,MAX_SOURCE)?;
        self.hooks.check_import(&a.asset_type,source.len() as u64)?;
        let mut deps=BTreeMap::new();
        let mut ids=BTreeSet::new();
        let mut budget=MAX_DEP_TOTAL;
        let ext=a.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().replace("jpeg","jpg");
        let importer=match a.asset_type.as_str(){
            "renderer"=>{let renderer=RendererAsset::parse(&source)?;for v in renderer.features.iter().flat_map(|f|f.props.values()){collect_refs(v,&mut ids);} "renderer-document-v2"},
            "material"=>{
                let material=crate::domain::material::Material::parse(std::str::from_utf8(&source).map_err(|e|e.to_string())?)?;
                for f in material.passes.iter().flatten(){collect_refs(&f.value,&mut ids);}
                let mut matching=Vec::new();
                for effect in assets.iter().filter(|a|a.asset_type=="effect"){
                    cancelled(control)?;
                    if repo.native_effect_id(&effect.url).ok().as_deref()==Some(material.effect.as_str()){matching.push(effect);}
                }
                if matching.len()!=1{return Err("Material needs one project Effect with the native UUID".into())}
                let effect=matching[0];ids.insert(effect.uuid.clone());
                let mut meta=asset_identity::plain_path(&repo.paths,&effect.url)?.into_os_string();meta.push(".meta");
                let p=PathBuf::from(meta);check_plain(&p,false)?;
                let b=read_plain(&p,64*1024)?;
                deps.insert(format!("effect-meta:{}",effect.uuid),sha(&b));
                "material-preview-v2"
            },
            "model" if ext=="gltf"||ext=="glb"=>{
                let catalog=formats::gltf(&source,&job.uuid,ext=="glb")?;
                let folder=a.url.rsplit_once('/').ok_or("Invalid glTF URL")?.0;
                for (uri,min) in catalog.uris{
                    cancelled(control)?;
                    let url=format!("{folder}/{uri}");
                    let dep=assets.iter().find(|a|a.url==url&&!a.is_dir).ok_or_else(||format!("Missing glTF dependency {url}"))?;
                    if dep.uuid==job.uuid{return Err("Self-referential glTF dependency".into())}
                    let bytes=read_plain(&asset_identity::plain_path(&repo.paths,&dep.url)?,budget.min(MAX_SOURCE))?;
                    if (bytes.len() as u64)<min{return Err(format!("Truncated glTF dependency {url}"))}
                    budget-=bytes.len() as u64;deps.insert(dep.uuid.clone(),sha(&bytes));
                }
                "gltf-catalog-v2"
            },
            "model"=>"mesh-preview-v2","audio"=>"wav-preview-v2","font"=>"font-catalog-v2","animation"=>"animation-catalog-v2","animation-clip"=>"reusable-animation-v1",
            "texture"=>"texture-thumbnail-v2",_=>return Err("Unsupported importer".into())
        };
        if ids.len()+deps.len()>128{return Err("Import dependency count exceeds 128".into())}
        for id in ids{
            cancelled(control)?;
            if id==job.uuid{return Err("Self-referential import dependency".into())}
            let dep=exact(&assets,&id)?;
            let bytes=read_plain(&asset_identity::plain_path(&repo.paths,&dep.url)?,budget.min(MAX_SOURCE))?;
            budget-=bytes.len() as u64;deps.insert(id,sha(&bytes));
        }
        Ok(Snapshot{input:Fingerprint{version:VERSION,uuid:job.uuid.clone(),importer:importer.into(),format:ext,preset:job.preset,
            source_sha:sha(&source),dependencies:deps},source,url:a.url.clone()})
    }
    pub fn run(&self,job:&ImportJob,control:&AtomicBool)->Result<ImportResult,String>{
        self.run_with_hook(job,control,||{})
    }
    fn run_with_hook(&self,job:&ImportJob,control:&AtomicBool,before_publish:impl FnOnce())->Result<ImportResult,String>{
        let snap=self.snapshot(job,control)?;
        let digest=snap.input.digest()?;
        let path=self.record_path(&job.uuid)?;
        let old=atomic_scene_file::read_bounded(&path,MAX_RECORD)?;
        if !job.force && let Some(bytes)=&old && let Ok((header,payload))=decode_record(bytes)
            && header.input==snap.input && header.fingerprint==digest {
            let thumbnail=decode_thumbnail(&header,payload)?;
            cancelled(control)?;
            let current=self.snapshot(job,control)?;if current.input!=snap.input||current.url!=snap.url{return Err("Source/dependencies changed; retry import".into())}
            return Ok(ImportResult{outcome:ImportOutcome::CacheHit,fingerprint:digest,url:snap.url,
                thumbnail,dependencies:snap.input.dependencies.len(),catalog:header.catalog});
        }
        let edge=job.preset.edge();
        let (catalog,preview)=match snap.input.importer.as_str(){
            "texture-thumbnail-v2"=>{
                let format=image::guess_format(&snap.source).map_err(|_|"Invalid texture image")?;
                if !matches!(format,image::ImageFormat::Png|image::ImageFormat::Jpeg){return Err("Only PNG/JPEG image bytes accepted".into())}
                if (snap.input.format=="png")!=(format==image::ImageFormat::Png){return Err("Texture extension/content mismatch".into())}
                let mut reader=image::ImageReader::with_format(Cursor::new(&snap.source),format);
                let mut limits=image::Limits::default();limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);
                limits.max_alloc=Some(96*1024*1024);reader.limits(limits);
                let image=reader.decode().map_err(|e|format!("Texture decode: {e}"))?;
                cancelled(control)?;
                let catalog=formats::texture_catalog(&job.uuid,image.width(),image.height())?;
                (catalog,Some(image.thumbnail(edge,edge).into_rgba8()))
            },
            "renderer-document-v2"=>{let r=RendererAsset::parse(&snap.source)?;(formats::renderer_catalog(&job.uuid,r.features.len())?,None)},
            "mesh-preview-v2"=>{let(c,p)=formats::mesh(&snap.source,&job.uuid,edge)?;(c,Some(p))},
            "material-preview-v2"=>{let(c,p)=formats::material(&snap.source,&job.uuid,edge)?;(c,Some(p))},
            "wav-preview-v2"=>{let(c,p)=formats::wav(&snap.source,&job.uuid,edge)?;(c,Some(p))},
            "font-catalog-v2"=>(formats::font(&snap.source,&job.uuid)?,None),
            "animation-catalog-v2"=>(formats::animation(&snap.source,&job.uuid)?,None),
            "reusable-animation-v1"=>(formats::reusable_animation(&snap.source,&job.uuid)?,None),
            "gltf-catalog-v2"=>(formats::gltf(&snap.source,&job.uuid,snap.input.format=="glb")?.catalog,None),
            _=>return Err("Unknown importer".into())
        };
        cancelled(control)?;
        catalog.validate(&job.uuid)?;
        let (payload,width,height)=if let Some(preview)=preview{
            let (w,h)=preview.dimensions();let mut bytes=Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(preview).write_to(&mut bytes,image::ImageFormat::Png).map_err(|e|e.to_string())?;
            (bytes.into_inner(),w,h)
        }else if snap.input.importer=="renderer-document-v2"{(snap.source.clone(),0,0)}
        else{(serde_json::to_vec(&catalog).map_err(|e|e.to_string())?,0,0)};
        let catalog_sha=sha(&serde_json::to_vec(&catalog).map_err(|e|e.to_string())?);
        let header=Header{fingerprint:digest.clone(),payload_sha:sha(&payload),width,height,input:snap.input.clone(),catalog_sha,catalog};
        let thumbnail=decode_thumbnail(&header,&payload)?;
        let bytes=encode_record(&header,&payload)?;
        cancelled(control)?;
        // Recheck prior cache bytes as well as all current input immediately
        // before replacing a single atomic record. The old record is never erased.
        atomic_scene_file::publish(&path,&bytes,false,||{
            before_publish();
            cancelled(control)?;
            if self.record_path(&job.uuid)?!=path{return Err("Import cache path changed".into())}
            if atomic_scene_file::read_bounded(&path,MAX_RECORD)?!=old{return Err("Import cache changed externally; retry".into())}
            let current=self.snapshot(job,control)?;if current.input!=snap.input||current.url!=snap.url{return Err("Source/settings/dependencies changed; retry import".into())}
            cancelled(control)
        })?;
        Ok(ImportResult{outcome:ImportOutcome::Imported,fingerprint:digest,url:snap.url,thumbnail,dependencies:snap.input.dependencies.len(),catalog:header.catalog})
    }
}
fn encode_record(header:&Header,payload:&[u8])->Result<Vec<u8>,String>{
    let h=serde_json::to_vec(header).map_err(|e|e.to_string())?;
    if h.len()>64*1024||h.len()+8+payload.len()>MAX_RECORD{return Err("Import cache record too large".into())}
    let mut bytes=Vec::with_capacity(h.len()+8+payload.len());bytes.extend(MAGIC);bytes.extend((h.len() as u32).to_le_bytes());bytes.extend(h);bytes.extend(payload);Ok(bytes)
}
fn decode_record(bytes:&[u8])->Result<(Header,&[u8]),String>{
    if bytes.len()<8||bytes.len()>MAX_RECORD||&bytes[..4]!=MAGIC{return Err("Unsupported import cache version".into())}
    let len=u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if len>64*1024||8+len>bytes.len(){return Err("Invalid cache header size".into())}
    let h:Header=serde_json::from_slice(&bytes[8..8+len]).map_err(|e|e.to_string())?;
    let payload=&bytes[8+len..];
    if h.input.version!=VERSION||h.input.digest()?!=h.fingerprint||sha(payload)!=h.payload_sha||sha(&serde_json::to_vec(&h.catalog).map_err(|e|e.to_string())?)!=h.catalog_sha{return Err("Import cache digest mismatch".into())}
    Ok((h,payload))
}
fn decode_thumbnail(h:&Header,payload:&[u8])->Result<Option<ImportThumbnail>,String>{
    h.catalog.validate(&h.input.uuid)?;
    if h.input.importer=="renderer-document-v2"{
        if h.width!=0||h.height!=0||sha(payload)!=h.input.source_sha{return Err("Invalid renderer artifact".into())}
        RendererAsset::parse(payload)?;return Ok(None)
    }
    if matches!(h.input.importer.as_str(),"gltf-catalog-v2"|"font-catalog-v2"|"animation-catalog-v2"|"reusable-animation-v1"){
        if h.width!=0||h.height!=0||serde_json::to_vec(&h.catalog).map_err(|e|e.to_string())?!=payload{return Err("Invalid catalog artifact".into())}
        return Ok(None)
    }
    if !matches!(h.input.importer.as_str(),"texture-thumbnail-v2"|"mesh-preview-v2"|"material-preview-v2"|"wav-preview-v2")||h.width==0||h.height==0||h.width>h.input.preset.edge()||h.height>h.input.preset.edge(){
        return Err("Invalid thumbnail metadata".into())
    }
    let mut r=image::ImageReader::with_format(Cursor::new(payload),image::ImageFormat::Png);
    let mut limits=image::Limits::default();limits.max_image_width=Some(256);limits.max_image_height=Some(256);limits.max_alloc=Some(2*1024*1024);r.limits(limits);
    let image=r.decode().map_err(|e|e.to_string())?.into_rgba8();
    if image.dimensions()!=(h.width,h.height){return Err("Thumbnail dimensions mismatch".into())}
    Ok(Some(ImportThumbnail{width:h.width,height:h.height,rgba:image.into_raw()}))
}

pub struct ImportQueue{cancel:Arc<AtomicBool>,worker:Option<thread::JoinHandle<()>>,rx:mpsc::Receiver<QueueResult>}
impl ImportQueue{
    pub fn start(service:ImportService,jobs:Vec<ImportJob>)->Result<Self,String>{
        if jobs.is_empty()||jobs.len()>128{return Err("Import queue requires 1–128 sources".into())}
        let mut ids=BTreeSet::new();if jobs.iter().any(|j|!ids.insert(j.uuid.clone())){return Err("Duplicate queue source".into())}
        let cancel=Arc::new(AtomicBool::new(false));let control=cancel.clone();let(tx,rx)=mpsc::channel();
        let worker=thread::Builder::new().name("editor-import".into()).spawn(move||{
            for job in jobs{let result=service.run(&job,&control);if tx.send(QueueResult{job,result}).is_err(){break;}}
        }).map_err(|e|e.to_string())?;
        Ok(Self{cancel,worker:Some(worker),rx})
    }
    pub fn cancel(&self){self.cancel.store(true,Ordering::Release)}
    pub fn drain(&mut self)->Vec<QueueResult>{self.rx.try_iter().collect()}
    pub fn is_finished(&self)->bool{self.worker.as_ref().is_none_or(|w|w.is_finished())}
}
impl Drop for ImportQueue{fn drop(&mut self){self.cancel();if let Some(w)=self.worker.take(){let _=w.join();}}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn source_change_or_cancel_at_commit_keeps_previous_verified_record(){
        let dir=crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let root=dir.0.clone();fs::create_dir_all(root.join("assets")).unwrap();
        let file=root.join("assets/A.png");
        image::RgbaImage::from_pixel(32,16,image::Rgba([1,2,3,255])).save(&file).unwrap();
        let types=AssetTypeTable{types:vec![crate::domain::asset::AssetTypeDecl{id:"texture".into(),label:"Texture".into(),extensions:vec!["png".into()],icon:String::new(),color:None}]};
        let service=ImportService::new(root,types);
        let job=ImportJob{uuid:crate::domain::asset::uuid_for_url("db://assets/A.png"),url:"db://assets/A.png".into(),preset:ImportPreset::Standard,force:true};
        let stop=AtomicBool::new(false);
        service.run(&job,&stop).unwrap();let path=service.record_path(&job.uuid).unwrap();let before=fs::read(&path).unwrap();
        let changed=service.run_with_hook(&job,&stop,||image::RgbaImage::from_pixel(32,16,image::Rgba([9,8,7,255])).save(&file).unwrap());
        assert!(changed.unwrap_err().contains("changed"));assert_eq!(fs::read(&path).unwrap(),before);
        let cancelled=service.run_with_hook(&job,&stop,||stop.store(true,Ordering::Release));
        assert_eq!(cancelled.unwrap_err(),"Cancelled");assert_eq!(fs::read(path).unwrap(),before);
    }
}
