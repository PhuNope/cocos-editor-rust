//! Bounded project shader asset scan. Never follow symlinks, infer feature
//! requirements, or replace the Editor's existing asset identity registry.
use std::{collections::{BTreeMap,BTreeSet},fs,path::{Path,PathBuf}};
use serde_json::{Value,json};
use crate::{application::{build::BuildControl,semantic_generation::valid_fingerprint,
    shader_catalog::{ShaderAssetPackage,ShaderCatalogAsset,ShaderCatalogCollector,ShaderCatalogOptions,ShaderCatalogSnapshot},
    shader_discovery::ShaderDiscoveryInput},domain::asset::{EDITOR_ONLY_MARKER,is_editor_folder_name,uuid_for_url}};
use super::{fs_repos::ProjectPaths,host_process::RunDirectory,shader_discovery::digest,
    shader_artifacts::MAX_JSON,web_compilation::read_plain};

const MAX_TOTAL:u64=64*1024*1024;
const MAX_VISITS:usize=32768;
const MAX_DEPTH:usize=64;
const MAX_META:u64=256*1024;
pub struct FsShaderCatalogCollector {pub paths:ProjectPaths}
/// Host-selected engine checkout and curated builtin assets. Never deserialize
/// an absolute Engine path from a project catalog. Lists are relative to each
/// package's root under the fixed editor/assets directory.
pub struct EngineShaderAssets {
    pub engine_root:PathBuf,
    pub packages:BTreeMap<String,Vec<String>>,
}
struct AssetRoot {
    base:PathBuf,
    dir:PathBuf,
    chunk_root:Option<PathBuf>,
    engine:bool,
}
impl AssetRoot {
    fn url(&self,path:&Path)->Result<String,String>{
        let rel=path.strip_prefix(&self.base).map_err(|_|"Shader asset outside source root")?;
        let rel=rel.to_str().ok_or("Non-UTF-8 shader path")?.replace('\\',"/");
        Ok(format!("db://{}/{}",if self.engine{"engine"}else{"assets"},rel))
    }
}
fn program_name(s:&str)->bool {
    !s.is_empty()&&s.len()<=128&&s.split('/').enumerate().all(|(i,p)|{
        let mut bytes=p.bytes();
        bytes.next().is_some_and(|b|b.is_ascii_alphabetic()||b==b'_')&&
            bytes.all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-')||(i>0&&b==b'.'))
    })
}
pub(super) fn resolve_file(root:&Path,relative_path:&str)->Result<PathBuf,String>{
    let rel=relative(relative_path,false)?;
    let parent=rel.parent().ok_or("Missing shader file parent")?;
    let dir=resolve_dir(root,parent)?;
    let file=dir.join(rel.file_name().ok_or("Missing shader filename")?);
    if !fs::symlink_metadata(&file).map_err(|e|format!("{}: {e}",file.display()))?.file_type().is_file(){
        return Err("Expected plain shader file".into());
    }
    Ok(file)
}
fn token(s:&str)->bool {
    !s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'|b':'|b'/'))
}
fn uuid(s:&str)->bool {
    s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})
}
fn relative(s:&str,empty:bool)->Result<PathBuf,String>{
    if s.is_empty()&&empty{return Ok(PathBuf::new());}
    if s.is_empty()||s.len()>1024||s.split('/').any(|p|p.is_empty()||p.starts_with('.')||
        p.contains(['\\',':'])||p.chars().any(char::is_control)||is_editor_folder_name(p)) {
        return Err(format!("Invalid shader asset root: {s}"));
    }
    Ok(PathBuf::from(s))
}
fn plain_dir(path:&Path)->Result<(),String>{
    if !fs::symlink_metadata(path).map_err(|e|format!("{}: {e}",path.display()))?.file_type().is_dir(){
        return Err(format!("Expected plain shader directory: {}",path.display()));
    }
    Ok(())
}
fn marked(path:&Path)->Result<bool,String>{
    match fs::symlink_metadata(path.join(EDITOR_ONLY_MARKER)){
        Ok(_)=>Ok(true),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),
        Err(e)=>Err(e.to_string()),
    }
}
fn resolve_dir(root:&Path,rel:&Path)->Result<PathBuf,String>{
    plain_dir(root)?;
    let mut path=root.to_path_buf();
    if marked(&path)?{return Err("Shader root is editor-only".into());}
    for part in rel.components(){
        path.push(part);plain_dir(&path)?;
        if marked(&path)?{return Err("Shader root is editor-only".into());}
    }
    Ok(path)
}
fn package_closure<'a>(packages:&BTreeMap<&'a str,&'a ShaderAssetPackage>,root:&'a str,
    active:&mut BTreeSet<&'a str>,done:&mut BTreeSet<&'a str>)->Result<(),String>{
    if active.contains(root){return Err(format!("Shader package dependency cycle: {root}"));}
    if done.contains(root){return Ok(());}
    let p=packages.get(root).ok_or_else(||format!("Unknown shader package: {root}"))?;
    active.insert(root);
    for dep in &p.dependencies{package_closure(packages,dep,active,done)?;}
    active.remove(root);done.insert(root);Ok(())
}
fn options_graph<'a>(options:&'a ShaderCatalogOptions,engine:Option<&EngineShaderAssets>)->Result<(BTreeMap<&'a str,&'a ShaderAssetPackage>,BTreeSet<&'a str>),String>{
    if options.features["version"].as_u64()!=Some(1)||options.features["target"].as_str().is_none()
        ||!valid_fingerprint(&options.toolchain_sha256)||options.packages.is_empty()||options.packages.len()>512
        ||options.boot.len()>512||options.on_demand.len()>512||options.effects.len()>512||options.retained.len()>4096{
        return Err("Invalid shader catalog options".into());
    }
    let mut packages=BTreeMap::new();
    let mut roots:Vec<(bool,PathBuf)>=Vec::new();
    for p in &options.packages{
        if !token(&p.id)||p.dependencies.len()>128||packages.insert(p.id.as_str(),p).is_some(){
            return Err("Invalid or duplicate shader package".into());
        }
        let root=relative(&p.asset_root,true)?;
        // Disjoint roots only in v1. Compare ASCII case-insensitively so
        // the same configuration cannot alias on Windows.
        let folded=PathBuf::from(p.asset_root.to_ascii_lowercase());
        let builtin=engine.is_some_and(|e|e.packages.contains_key(&p.id));
        if roots.iter().any(|(is_engine,r)|*is_engine==builtin&&(r.as_os_str().is_empty()||folded.as_os_str().is_empty()||r.starts_with(&folded)||folded.starts_with(r))){
            return Err("Overlapping shader package asset roots".into());
        }
        roots.push((builtin,folded));
        if let Some(chunk)=&p.chunk_root{relative(chunk,true)?;}
        let _=root;
    }
    if let Some(engine)=engine{
        if !engine.engine_root.is_absolute()||engine.packages.is_empty()||engine.packages.len()>512{
            return Err("Invalid trusted Engine shader mount".into());
        }
        let mut count=0usize;
        for (id,files) in &engine.packages{
            if !packages.contains_key(id.as_str())||files.is_empty(){return Err("Unknown or empty Engine shader package".into());}
            count=count.checked_add(files.len()).ok_or("Engine asset count overflow")?;
            if count>8192{return Err("Engine asset list limit exceeded".into());}
            let mut seen=BTreeSet::new();
            for file in files{
                relative(file,false)?;
                if !seen.insert(file.to_ascii_lowercase()){return Err("Duplicate Engine shader asset path".into());}
                if !matches!(Path::new(file).extension().and_then(|e|e.to_str()),Some("effect"|"mtl"|"chunk")){
                    return Err("Invalid Engine shader asset extension".into());
                }
            }
        }
    }
    let mut validated=BTreeSet::new();
    for id in packages.keys(){package_closure(&packages,id,&mut BTreeSet::new(),&mut validated)?;}
    let mut selected=BTreeSet::new();
    for id in options.boot.iter().chain(&options.on_demand){package_closure(&packages,id,&mut BTreeSet::new(),&mut selected)?;}
    if selected.is_empty(){return Err("No selected shader packages".into());}
    for (id,policy) in &options.effects{
        if !uuid(id)||policy.requires.is_empty()||policy.requires.len()>64||policy.requires.iter().any(|s|!token(s))
            ||policy.defaults.len()>64||policy.externals.len()>256{return Err("Invalid Effect feature policy".into());}
        let mut names=BTreeSet::new();
        for external in &policy.externals{
            if !program_name(&external.name)||!names.insert(&external.name)||!packages.contains_key(external.package.as_str()){
                return Err("Invalid or duplicate external shader program".into());
            }
            relative(&external.path,false)?;
            if !matches!(Path::new(&external.path).extension().and_then(|e|e.to_str()),Some("glsl"|"vert"|"frag"|"comp")){
                return Err("External shader program must be raw GLSL".into());
            }
        }
    }
    Ok((packages,selected))
}
fn chunk_id(path:&Path,root:&Path)->Result<String,String>{
    let relative=path.strip_prefix(root).map_err(|_|"Shader chunk outside declared chunk root")?;
    let without=relative.with_extension("");
    let id=without.to_str().ok_or("Non-UTF-8 shader chunk name")?.replace('\\',"/");
    if id.len()>128||id.split('/').any(|p|p.is_empty()||!p.as_bytes()[0].is_ascii_alphanumeric()&&!matches!(p.as_bytes()[0],b'_'|b'-')
        ||!p.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))){
        return Err(format!("Invalid shader chunk include ID: {id}"));
    }
    Ok(id)
}
pub(super) fn effect_uuid(path:&Path)->Result<String,String>{
    let mut name=path.as_os_str().to_os_string();name.push(".meta");
    let bytes=read_plain(Path::new(&name),MAX_META)?;
    let meta:Value=serde_json::from_slice(&bytes).map_err(|e|format!("Effect metadata: {e}"))?;
    if meta["importer"].as_str()!=Some("effect"){return Err("Expected Effect .meta importer".into());}
    meta["uuid"].as_str().filter(|id|uuid(id)).map(str::to_owned).ok_or_else(||"Expected canonical Effect .meta UUID".into())
}
struct Scan<'a>{
    options:&'a ShaderCatalogOptions,control:&'a BuildControl,
    project_identities:super::asset_identity::Index,
    effects:BTreeMap<String,Value>,materials:BTreeMap<(String,String),Value>,chunks:BTreeMap<(String,String),Value>,
    references:Vec<(String,String,String)>,assets:Vec<ShaderCatalogAsset>,
    sources:BTreeMap<String,Vec<u8>>,total:u64,visits:usize,
}
impl Scan<'_>{
    fn source(&mut self,path:&Path)->Result<(String,Vec<u8>),String>{
        self.control.checkpoint()?;
        let bytes=read_plain(path,MAX_JSON)?;
        if bytes.is_empty(){return Err(format!("Empty shader asset: {}",path.display()));}
        let id=digest(&bytes);
        if !self.sources.contains_key(&id){
            self.total=self.total.checked_add(bytes.len() as u64).ok_or("Shader catalog byte overflow")?;
            if self.total>MAX_TOTAL||self.sources.len()>=8192{return Err("Shader catalog source budget exceeded".into());}
            self.sources.insert(id.clone(),bytes.clone());
        }
        Ok((id,bytes))
    }
    fn file(&mut self,path:&Path,package:&ShaderAssetPackage,root:&AssetRoot)->Result<(),String>{
        let ext=path.extension().and_then(|e|e.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(),"effect"|"mtl"|"chunk"){return Ok(());}
        let url=root.url(path)?;
        let (sha,bytes)=self.source(path)?;
        let (kind,id)=match ext.as_str(){
            "effect"=>{
                if self.effects.len()>=512{return Err("Effect catalog limit exceeded".into());}
                let uuid=effect_uuid(path)?;
                let policy=self.options.effects.get(&uuid).ok_or_else(||format!("Missing Effect feature policy: {url} ({uuid})"))?;
                let requires:BTreeSet<_>=policy.requires.iter().collect();
                let entry=json!({"uuid":uuid,"descriptor":{"package":package.id,"id":format!("effect-{uuid}"),"sha256":sha,"externals":[]},
                    "requires":requires,"defaults":policy.defaults});
                if self.effects.insert(uuid.clone(),entry).is_some(){return Err(format!("Duplicate Effect UUID: {uuid}"));}
                ("effect",uuid)
            },
            "mtl"=>{
                if self.materials.len()>=4096{return Err("Material catalog limit exceeded".into());}
                let material:Value=serde_json::from_slice(&bytes).map_err(|e|format!("Material {url}: {e}"))?;
                let effect=material["_effectAsset"]["__uuid__"].as_str().filter(|s|uuid(s))
                    .ok_or_else(||format!("Invalid Material Effect UUID: {url}"))?;
                if material["__type__"].as_str()!=Some("cc.Material"){return Err(format!("Expected cc.Material: {url}"));}
                let id=if root.engine{uuid_for_url(&url)}else{self.project_identities.resolve(&url)?};
                self.references.push((package.id.clone(),effect.to_owned(),url.clone()));
                if self.materials.insert((package.id.clone(),id.clone()),json!({"package":package.id,"id":id,"sha256":sha})).is_some(){
                    return Err("Duplicate Material identity".into());
                }
                ("material",id)
            },
            _=>{
                if self.chunks.len()>=4096{return Err("Chunk catalog limit exceeded".into());}
                let id=chunk_id(path,root.chunk_root.as_deref().ok_or("Missing package chunk root")?)?;
                if self.chunks.insert((package.id.clone(),id.clone()),json!({"package":package.id,"id":id,"sha256":sha})).is_some(){
                    return Err("Duplicate shader chunk ID".into());
                }
                ("chunk",id)
            }
        };
        self.assets.push(ShaderCatalogAsset{package:package.id.clone(),id,url,kind:kind.to_owned(),sha256:sha});
        Ok(())
    }
    fn walk(&mut self,dir:&Path,package:&ShaderAssetPackage,root:&AssetRoot,depth:usize,chunks_only:bool)->Result<(),String>{
        if depth>MAX_DEPTH{return Err("Shader scan depth limit exceeded".into());}
        self.control.checkpoint()?;
        plain_dir(dir)?;
        if marked(dir)?{return Ok(());}
        // Limit enumeration before allocating/sorting. Errors are never
        // dropped as in the best-effort Assets panel listing.
        let mut entries=Vec::new();
        for entry in fs::read_dir(dir).map_err(|e|e.to_string())?{
            self.control.checkpoint()?;
            self.visits+=1;
            if self.visits>MAX_VISITS{return Err("Shader scan entry limit exceeded".into());}
            entries.push(entry.map_err(|e|e.to_string())?);
        }
        entries.sort_by_key(|e|e.file_name());
        for entry in entries{
            self.control.checkpoint()?;
            let name=entry.file_name().into_string().map_err(|_|"Non-UTF-8 asset filename")?;
            if name.starts_with('.')||name.ends_with(".tmp")||name.ends_with(".meta"){continue;}
            let kind=entry.file_type().map_err(|e|e.to_string())?;
            let path=entry.path();
            if kind.is_symlink(){return Err(format!("Symbolic link in shader asset root: {}",path.display()));}
            if kind.is_dir(){
                if !is_editor_folder_name(&name){self.walk(&path,package,root,depth+1,chunks_only)?;}
            }else if kind.is_file(){
                if !chunks_only||path.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("chunk")){
                    self.file(&path,package,root)?;
                }
            }
            else{return Err("Unsupported shader asset file type".into());}
        }
        Ok(())
    }
}
impl ShaderCatalogCollector for FsShaderCatalogCollector{
    fn collect(&self,options:&ShaderCatalogOptions,control:&BuildControl)->Result<ShaderCatalogSnapshot,String>{
        self.collect_inner(options,None,false,control)
    }
}
impl FsShaderCatalogCollector{
    pub fn collect_with_engine(&self,options:&ShaderCatalogOptions,engine:&EngineShaderAssets,control:&BuildControl)->Result<ShaderCatalogSnapshot,String>{
        self.collect_inner(options,Some(engine),false,control)
    }
    /// Enumerate the declared Engine chunk roots, but keep the builtin
    /// Effect/Material allowlist explicit. Engine prepare computes the exact
    /// transitive include closure from these bounded candidates.
    pub fn collect_with_engine_chunks(&self,options:&ShaderCatalogOptions,engine:&EngineShaderAssets,
        control:&BuildControl)->Result<ShaderCatalogSnapshot,String>{
        self.collect_inner(options,Some(engine),true,control)
    }
    fn collect_inner(&self,options:&ShaderCatalogOptions,engine:Option<&EngineShaderAssets>,auto_chunks:bool,control:&BuildControl)->Result<ShaderCatalogSnapshot,String>{
        control.checkpoint()?;
        let (packages,selected)=options_graph(options,engine)?;
        let root=fs::canonicalize(&self.paths.root).map_err(|e|e.to_string())?;
        let paths=ProjectPaths{root};
        let assets=paths.assets_dir();
        plain_dir(&assets)?;
        let engine_assets=engine.filter(|e|selected.iter().any(|id|e.packages.contains_key(*id))).map(|e|{
            plain_dir(&e.engine_root)?;
            let root=fs::canonicalize(&e.engine_root).map_err(|e|e.to_string())?;
            // 'editor' here is a fixed trusted Engine layout, not an
            // authored editor-only project subfolder.
            let editor=root.join("editor");plain_dir(&editor)?;
            let builtin=editor.join("assets");plain_dir(&builtin)?;
            if builtin.starts_with(&assets)||assets.starts_with(&builtin){return Err("Engine and project shader roots overlap".into());}
            Ok::<_,String>(builtin)
        }).transpose()?;
        let project_identities=super::asset_identity::Index::load(&self.paths.root)?;
        let mut scan=Scan{options,control,project_identities,effects:BTreeMap::new(),materials:BTreeMap::new(),chunks:BTreeMap::new(),
            references:Vec::new(),assets:Vec::new(),sources:BTreeMap::new(),total:0,visits:0};
        let mut roots=BTreeMap::new();
        for id in selected{
            let p=packages[id];
            let files=engine.and_then(|e|e.packages.get(id));
            let base=if files.is_some(){engine_assets.as_ref().ok_or("Missing Engine shader root")?}else{&assets};
            let dir=resolve_dir(base,&relative(&p.asset_root,true)?)?;
            let chunks=p.chunk_root.as_deref().map(|r|resolve_dir(&dir,&relative(r,true)?)).transpose()?;
            let root=AssetRoot{base:base.clone(),dir,chunk_root:chunks,engine:files.is_some()};
            if let Some(files)=files{
                let mut files=files.clone();files.sort();
                for file in files{
                    control.checkpoint()?;
                    let path=resolve_file(&root.dir,&file)?;
                    // In auto mode a listed chunk must still be within the
                    // declared namespace, but is collected only once by walk.
                    if auto_chunks&&path.extension().and_then(|e|e.to_str())==Some("chunk"){
                        chunk_id(&path,root.chunk_root.as_deref().ok_or("Missing package chunk root")?)?;
                    }else{scan.file(&path,p,&root)?;}
                }
                if auto_chunks{
                    if let Some(chunk_root)=&root.chunk_root{
                        scan.walk(chunk_root,p,&root,0,true)?;
                    }
                }
            }else{scan.walk(&root.dir,p,&root,0,false)?;}
            roots.insert(id,root);
        }
        // Resolve explicit external bindings after scanning all selected
        // roots. Program names and ownership are not inferred from GLSL.
        let effects:Vec<_>=scan.effects.keys().cloned().collect();
        let mut external_assets=BTreeMap::<(String,String),ShaderCatalogAsset>::new();
        for uuid in effects{
            control.checkpoint()?;
            let owner=scan.effects[&uuid]["descriptor"]["package"].as_str().ok_or("Missing Effect owner")?.to_owned();
            let policy=&options.effects[&uuid];
            let mut closure=BTreeSet::new();package_closure(&packages,&owner,&mut BTreeSet::new(),&mut closure)?;
            let mut externals=Vec::new();
            let mut bindings=policy.externals.clone();bindings.sort_by(|a,b|a.name.cmp(&b.name));
            for binding in bindings{
                if !closure.contains(binding.package.as_str()){return Err("Undeclared external shader package dependency".into());}
                let root=roots.get(binding.package.as_str()).ok_or("Missing selected external shader package")?;
                let path=resolve_file(&root.dir,&binding.path)?;
                let url=root.url(&path)?;
                let (sha,_)=scan.source(&path)?;
                let asset=ShaderCatalogAsset{package:binding.package.clone(),id:binding.name.clone(),url,kind:"program".into(),sha256:sha.clone()};
                let key=(binding.package.clone(),binding.name.clone());
                if let Some(previous)=external_assets.get(&key){
                    if previous!=&asset{return Err("Conflicting external shader identity".into());}
                }else{external_assets.insert(key,asset);}
                externals.push(json!({"name":binding.name,"package":binding.package,"sha256":sha}));
            }
            scan.effects.get_mut(&uuid).ok_or("Missing collected Effect")?["descriptor"]["externals"]=json!(externals);
        }
        scan.assets.extend(external_assets.into_values());
        let mut access=BTreeMap::new();
        for (package,effect,url) in &scan.references{
            let owner=scan.effects.get(effect).and_then(|e|e["descriptor"]["package"].as_str())
                .ok_or_else(||format!("Unresolved Material Effect UUID: {url} ({effect})"))?;
            if !access.contains_key(package){
                let mut closure=BTreeSet::new();package_closure(&packages,package,&mut BTreeSet::new(),&mut closure)?;
                access.insert(package.clone(),closure);
            }
            if !access[package].contains(owner){return Err(format!("Undeclared Material Effect package dependency: {url}"));}
        }
        let sorted=|items:&[String]|items.iter().cloned().collect::<BTreeSet<_>>();
        let declarations:Vec<_>=packages.values().map(|p|json!({"id":p.id,"dependencies":sorted(&p.dependencies),"variants":[]})).collect();
        // Retained variants remain authored and Engine-validated; sort by
        // serialized record for stable catalog bytes across input ordering.
        let mut retained=options.retained.clone();retained.sort_by_key(Value::to_string);
        let catalog=json!({"version":1,"request":{"version":1,"features":options.features,"toolchainSha256":options.toolchain_sha256,
            "boot":sorted(&options.boot),"onDemand":sorted(&options.on_demand),"packages":declarations},
            "catalog":{"version":1,"effects":scan.effects.into_values().collect::<Vec<_>>(),
                "materials":scan.materials.into_values().collect::<Vec<_>>(),"retained":retained},
            "chunkCatalog":{"version":1,"chunks":scan.chunks.into_values().collect::<Vec<_>>()}});
        let catalog_json=serde_json::to_vec(&catalog).map_err(|e|e.to_string())?;
        if catalog_json.len() as u64>MAX_JSON{return Err("Shader catalog metadata budget exceeded".into());}
        scan.assets.sort_by(|a,b|(&a.package,&a.url).cmp(&(&b.package,&b.url)));
        control.checkpoint()?;
        Ok(ShaderCatalogSnapshot{catalog_sha256:digest(&catalog_json),catalog_json,assets:scan.assets,sources:scan.sources})
    }
}
/// Keep the private hash-addressed directory alive only for the synchronous
/// discovery/prepare operation. No authored paths reach the output store.
pub fn with_shader_catalog_input<T>(snapshot:&ShaderCatalogSnapshot,control:&BuildControl,
    operation:impl FnOnce(&ShaderDiscoveryInput)->Result<T,String>)->Result<T,String>{
    control.checkpoint()?;
    if snapshot.catalog_json.is_empty()||snapshot.catalog_json.len() as u64>MAX_JSON
        ||digest(&snapshot.catalog_json)!=snapshot.catalog_sha256||snapshot.sources.len()>8192{
        return Err("Invalid shader catalog snapshot".into());
    }
    let run=RunDirectory::create()?;
    let source_store=run.0.join("sources");fs::create_dir(&source_store).map_err(|e|e.to_string())?;
    let mut total=0u64;
    for (id,bytes) in &snapshot.sources{
        control.checkpoint()?;
        let len=bytes.len() as u64;
        total=total.checked_add(len).ok_or("Shader source budget overflow")?;
        if !valid_fingerprint(id)||len==0||len>MAX_JSON||total>MAX_TOTAL||digest(bytes)!=*id{
            return Err("Invalid catalog source snapshot".into());
        }
        fs::write(source_store.join(id),bytes).map_err(|e|e.to_string())?;
    }
    control.checkpoint()?;
    operation(&ShaderDiscoveryInput{catalog_json:snapshot.catalog_json.clone(),source_store})
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::application::shader_catalog::ShaderEffectPolicy;
    const UUID:&str="60f7195c-ec2a-45eb-ba94-8955f60e81d0";
    fn fixture()->(RunDirectory,FsShaderCatalogCollector,ShaderCatalogOptions){
        let run=RunDirectory::create().unwrap();
        let assets=run.0.join("assets");
        for dir in ["base/chunks/shared","dlc","unused","base/Editor","base/hidden"]{fs::create_dir_all(assets.join(dir)).unwrap();}
        fs::write(assets.join("base/hidden/.editor-only"),b"").unwrap();
        fs::write(assets.join("base/fx.effect"),b"effect").unwrap();
        fs::write(assets.join("base/fx.effect.meta"),serde_json::to_vec(&json!({"importer":"effect","uuid":UUID})).unwrap()).unwrap();
        fs::write(assets.join("base/chunks/shared/a.chunk"),b"chunk").unwrap();
        fs::write(assets.join("dlc/m.mtl"),serde_json::to_vec(&json!({"__type__":"cc.Material","_effectAsset":{"__uuid__":UUID},"_techIdx":0,"_defines":[{}]})).unwrap()).unwrap();
        for p in ["unused/bad.mtl","base/Editor/bad.mtl","base/hidden/bad.mtl"]{fs::write(assets.join(p),b"bad").unwrap();}
        let p=|id:&str,dependencies:Vec<String>,chunk_root:Option<String>|ShaderAssetPackage{id:id.into(),asset_root:id.into(),dependencies,chunk_root};
        let options=ShaderCatalogOptions{features:json!({"version":1,"target":"linux-vulkan","enable":["ui"]}),
            toolchain_sha256:"a".repeat(64),boot:vec![],on_demand:vec!["dlc".into()],
            packages:vec![p("dlc",vec!["base".into()],None),p("base",vec![],Some("chunks".into())),p("unused",vec![],None)],
            effects:BTreeMap::from([(UUID.into(),ShaderEffectPolicy{requires:vec!["ui".into()],defaults:BTreeMap::new(),externals:vec![]})]),retained:vec![]};
        let collector=FsShaderCatalogCollector{paths:ProjectPaths{root:run.0.clone()}};
        (run,collector,options)
    }
    #[test]
    fn selected_bundle_scan_uses_meta_uuid_and_deterministic_snapshots(){
        let (run,collector,mut options)=fixture();
        let control=BuildControl::default();
        let first=collector.collect(&options,&control).unwrap();
        assert_eq!(first.assets.len(),3);assert_eq!(first.sources.len(),3);
        let c:Value=serde_json::from_slice(&first.catalog_json).unwrap();
        assert_eq!(c["catalog"]["effects"][0]["uuid"],UUID);
        assert_eq!(c["catalog"]["effects"][0]["descriptor"]["id"],format!("effect-{UUID}"));
        assert_eq!(c["catalog"]["materials"][0]["id"],uuid_for_url("db://assets/dlc/m.mtl"));
        assert_eq!(c["chunkCatalog"]["chunks"][0]["id"],"shared/a");
        options.packages.reverse();
        assert_eq!(collector.collect(&options,&control).unwrap().catalog_sha256,first.catalog_sha256);
        let path=with_shader_catalog_input(&first,&control,|i|{
            assert_eq!(fs::read_dir(&i.source_store).unwrap().count(),3);Ok(i.source_store.clone())
        }).unwrap();
        assert!(!path.exists());
        fs::write(run.0.join("assets/base/chunks/shared/a.chunk"),b"changed").unwrap();
        assert_ne!(collector.collect(&options,&control).unwrap().catalog_sha256,first.catalog_sha256);
        let mut bad=first;bad.sources.values_mut().next().unwrap()[0]^=1;
        assert!(with_shader_catalog_input(&bad,&control,|_|Ok(())).is_err());
    }
    #[test]
    fn trusted_builtin_mount_and_explicit_external_programs(){
        use crate::application::shader_catalog::ShaderExternalProgram;
        let (run,collector,mut options)=fixture();
        let control=BuildControl::default();
        let engine=run.0.join("engine");
        let builtin=engine.join("editor/assets");
        fs::create_dir_all(builtin.join("chunks/shared")).unwrap();
        fs::rename(run.0.join("assets/base/fx.effect"),builtin.join("fx.effect")).unwrap();
        fs::rename(run.0.join("assets/base/fx.effect.meta"),builtin.join("fx.effect.meta")).unwrap();
        fs::rename(run.0.join("assets/base/chunks/shared/a.chunk"),builtin.join("chunks/shared/a.chunk")).unwrap();
        fs::write(builtin.join("unselected.mtl"),b"invalid").unwrap();
        fs::write(builtin.join("kernel.glsl"),b"#version 450\nvoid main() {}\n").unwrap();
        options.packages[1].asset_root="".into();
        options.effects.get_mut(UUID).unwrap().externals.push(ShaderExternalProgram{name:"shared/kernel".into(),package:"base".into(),path:"kernel.glsl".into()});
        let mount=EngineShaderAssets{engine_root:engine,packages:BTreeMap::from([("base".into(),vec!["fx.effect".into(),"chunks/shared/a.chunk".into()])])};
        let snapshot=collector.collect_with_engine(&options,&mount,&control).unwrap();
        assert_eq!(snapshot.assets.len(),4);
        fs::write(builtin.join("chunks/shared/b.chunk"),b"another chunk").unwrap();
        fs::write(builtin.join("chunks/ignored.mtl"),b"invalid material").unwrap();
        let auto=collector.collect_with_engine_chunks(&options,&mount,&control).unwrap();
        assert_eq!(auto.assets.len(),5);
        assert!(auto.assets.iter().any(|a|a.id=="shared/b"&&a.kind=="chunk"));
        assert_eq!(auto.assets.iter().filter(|a|a.id=="shared/a").count(),1);
        assert_ne!(auto.catalog_sha256,snapshot.catalog_sha256);
        assert!(!auto.assets.iter().any(|a|a.url.ends_with("ignored.mtl")||a.url.ends_with("unselected.mtl")));
        assert!(snapshot.assets.iter().any(|a|a.url=="db://engine/fx.effect"));
        let c:Value=serde_json::from_slice(&snapshot.catalog_json).unwrap();
        assert_eq!(c["catalog"]["effects"][0]["descriptor"]["externals"][0]["name"],"shared/kernel");
        assert_eq!(c["catalog"]["effects"][0]["descriptor"]["externals"][0]["sha256"],digest(&fs::read(builtin.join("kernel.glsl")).unwrap()));
        options.effects.get_mut(UUID).unwrap().externals[0].package="dlc".into();
        assert!(collector.collect_with_engine(&options,&mount,&control).unwrap_err().contains("Undeclared external"));
        options.effects.get_mut(UUID).unwrap().externals[0].package="base".into();
        options.effects.get_mut(UUID).unwrap().externals[0].path="../kernel.glsl".into();
        assert!(collector.collect_with_engine(&options,&mount,&control).is_err());
    }
    #[test]
    fn rejects_missing_policy_dependency_and_overlapping_roots(){
        let (run,collector,mut options)=fixture();let control=BuildControl::default();
        options.packages[0].dependencies.clear();options.boot=vec!["base".into()];
        assert!(collector.collect(&options,&control).unwrap_err().contains("Undeclared"));
        options.packages[0].dependencies.push("base".into());options.effects.clear();
        assert!(collector.collect(&options,&control).unwrap_err().contains("Missing Effect feature policy"));
        options.effects.insert(UUID.into(),ShaderEffectPolicy{requires:vec!["ui".into()],defaults:BTreeMap::new(),externals:vec![]});
        options.packages[2].asset_root="BASE/chunks".into();
        assert!(collector.collect(&options,&control).unwrap_err().contains("Overlapping"));
        options.packages[2].asset_root="unused".into();
        fs::remove_file(run.0.join("assets/base/fx.effect.meta")).unwrap();
        assert!(collector.collect(&options,&control).is_err());
        assert!(control.cancel());assert!(collector.collect(&options,&control).unwrap_err().contains("cancelled"));
    }
}
