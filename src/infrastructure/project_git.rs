//! GD17 bounded project-local Git port. No shell, remote operations or
//! worktree writes. Stage uses exact reviewed bytes with --no-filters.
use std::{collections::{BTreeMap,BTreeSet},fs,io::{Read,Write},path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
use sha2::{Digest,Sha256};
use crate::{application::{filesystem::{source_references,SourceRef},ports::AssetRepository},domain::asset::AssetTypeTable,infrastructure::{asset_identity::plain_asset,fs_repos::{FsAssetRepository,ProjectPaths}}};
use super::host_process::{RunDirectory,wait_controlled_checked,diagnostics};
const MAX:u64=2*1024*1024;
const MAX_ROWS:usize=4096;
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Row{pub index:char,pub worktree:char,pub path:String}
impl Row{pub fn conflict(&self)->bool{matches!((self.index,self.worktree),('D','D')|('A','U')|('U','D')|('U','A')|('D','U')|('A','A')|('U','U'))}}
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Status{pub head:Option<String>,pub rows:Vec<Row>}
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct RefSide{pub label:String,pub refs:Vec<String>,pub missing:Vec<String>,pub problem:Option<String>}
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Review{
    pub row:Row,pub head:Option<String>,pub index_diff:String,pub worktree_diff:String,
    pub worktree_sha:Option<String>,pub worktree_bytes:u64,pub preview:String,
    pub mode:String,pub sides:Vec<RefSide>,pub stage_block:Option<String>,
}
fn hash(bytes:&[u8])->String{format!("{:x}",Sha256::digest(bytes))}
fn safe_path(s:&str)->bool{
    !s.is_empty()&&s.len()<=1024&&!s.contains(['\\',':','\0'])&&!s.chars().any(char::is_control)
        &&s.split('/').all(|p|!p.is_empty()&&p!="."&&p!=".."&&!p.eq_ignore_ascii_case(".git")&&!p.ends_with(['.',' ']))
}
fn git_path(path:&Path)->PathBuf{
    #[cfg(windows)] if let Some(s)=path.to_str(){
        if let Some(unc)=s.strip_prefix(r"\\?\UNC\"){return PathBuf::from(format!(r"\\{unc}"));}
        if let Some(drive)=s.strip_prefix(r"\\?\"){return PathBuf::from(drive);}
    }
    path.to_path_buf()
}
pub fn parse_status(bytes:&[u8])->Result<Vec<Row>,String>{
    let mut rows=vec![];let mut paths=BTreeSet::new();
    if !bytes.is_empty()&&bytes.last()!=Some(&0){return Err("Incomplete Git status".into())}
    for raw in bytes.split(|b|*b==0).filter(|b|!b.is_empty()){
        let s=std::str::from_utf8(raw).map_err(|_|"Non-UTF8 Git path")?;
        if s.len()<4||!s.is_char_boundary(3)||s.as_bytes()[2]!=b' '{return Err("Malformed Git porcelain row".into())}
        let x=s.as_bytes()[0] as char;let y=s.as_bytes()[1] as char;let path=&s[3..];
        if !" MADTU?".contains(x)||!" MADTU?".contains(y)||!safe_path(path)||!paths.insert(path.to_owned())||rows.len()>=MAX_ROWS{return Err("Unsupported or excessive Git status inventory".into())}
        rows.push(Row{index:x,worktree:y,path:path.into()});
    }Ok(rows)
}
#[derive(Clone)]
pub struct GitProject{root:PathBuf,git:PathBuf,types:AssetTypeTable}
impl GitProject{
    pub fn new(project:&Path,types:AssetTypeTable)->Result<Self,String>{
        let root=project.canonicalize().map_err(|e|e.to_string())?;
        if !root.is_dir(){return Err("Project folder missing".into())}
        let git=std::env::var_os("COCOS_GIT_EXE").map(PathBuf::from).or_else(||std::env::var_os("PATH").and_then(|p|std::env::split_paths(&p).filter(|p|p.is_absolute()).map(|p|p.join(if cfg!(windows){"git.exe"}else{"git"})).find(|p|p.is_file()&&!p.starts_with(&root)))).ok_or("Install Git or configure absolute COCOS_GIT_EXE")?;
        if !git.is_absolute(){return Err("Git must be an absolute trusted host executable".into())}
        let git=git.canonicalize().map_err(|e|e.to_string())?;
        if git.starts_with(&root)||!git.is_file(){return Err("Refuse project-local Git executable".into())}
        let this=Self{root,git,types};this.check_repo()?;Ok(this)
    }
    fn run(&self,args:&[&str],input:Option<&[u8]>,allow_one:bool)->Result<Vec<u8>,String>{
        let dir=RunDirectory::create()?;let out=dir.0.join("stdout");let err=dir.0.join("stderr");
        let empty=dir.0.join("empty-config");fs::write(&empty,b"").map_err(|e|e.to_string())?;
        let hooks=dir.0.join("no-hooks");fs::create_dir(&hooks).map_err(|e|e.to_string())?;
        let mut cmd=Command::new(&self.git);
        for (k,_) in std::env::vars_os(){if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_"){cmd.env_remove(k);}}
        cmd.env("GIT_CONFIG_GLOBAL",&empty).env("GIT_CONFIG_SYSTEM",&empty).env("GIT_CONFIG_NOSYSTEM","1").env("GIT_OPTIONAL_LOCKS","0").env("GIT_TERMINAL_PROMPT","0")
            .arg("--no-pager").arg("--literal-pathspecs").arg("-c").arg("core.fsmonitor=false").arg("-c").arg("core.untrackedCache=false")
            .arg("-c").arg(format!("core.hooksPath={}",hooks.display())).arg("-c").arg("submodule.recurse=false")
            .arg("-C").arg(git_path(&self.root)).args(args).stdout(fs::File::create(&out).map_err(|e|e.to_string())?).stderr(fs::File::create(&err).map_err(|e|e.to_string())?);
        let input_file=dir.0.join("input");
        if let Some(bytes)=input{let mut f=fs::File::create(&input_file).map_err(|e|e.to_string())?;f.write_all(bytes).map_err(|e|e.to_string())?;drop(f);cmd.stdin(fs::File::open(&input_file).map_err(|e|e.to_string())?);}else{cmd.stdin(Stdio::null());}
        #[cfg(windows)]{use std::os::windows::process::CommandExt;cmd.creation_flags(0x08000000);}
        let mut child=cmd.spawn().map_err(|e|format!("Git unavailable: {e}"))?;
        let status=wait_controlled_checked(&mut child,None,Duration::from_secs(15),"Project Git",||{
            if fs::metadata(&out).map_err(|e|e.to_string())?.len()>MAX||fs::metadata(&err).map_err(|e|e.to_string())?.len()>64*1024{return Err("Git output exceeds bounded review".into())}Ok(())
        })?;
        if !status.success()&&!(allow_one&&status.code()==Some(1)){return Err(format!("Git command failed: {}",diagnostics(&err)))}
        fs::read(out).map_err(|e|e.to_string())
    }
    fn check_repo(&self)->Result<(),String>{
        let root=self.run(&["rev-parse","--show-toplevel"],None,false)?;
        let p=PathBuf::from(std::str::from_utf8(&root).map_err(|_|"Invalid Git root")?.trim_end_matches(['\r','\n']));
        if p.canonicalize().map_err(|e|e.to_string())?!=self.root{return Err("Git root must equal project root; parent repositories are not touched".into())}
        // Git status/diff can call local clean filters. Do not permit repo
        // configured filter commands (including LFS); no arbitrary execution.
        let filters=self.run(&["config","--name-only","--get-regexp","^filter\\."],None,true)?;
        if !filters.is_empty(){return Err("Repository defines Git filters; review/stage unavailable without an isolated trusted filter provider".into())}
        Ok(())
    }
    pub fn status(&self)->Result<Status,String>{
        self.check_repo()?;
        let head=self.run(&["rev-parse","--verify","--quiet","HEAD"],None,true)?;
        let h=std::str::from_utf8(&head).map_err(|_|"Invalid HEAD")?.trim();
        let head=if h.is_empty(){None}else if [40,64].contains(&h.len())&&h.bytes().all(|b|b.is_ascii_hexdigit()){Some(h.to_owned())}else{return Err("Invalid HEAD object".into())};
        let rows=parse_status(&self.run(&["status","--porcelain=v1","-z","--no-renames","--untracked-files=all","--ignore-submodules=all"],None,false)?)?;
        Ok(Status{head,rows})
    }
    fn raw(&self,path:&str)->Result<Option<Vec<u8>>,String>{
        if !safe_path(path){return Err("Unsafe Git path".into())}
        let p=self.root.join(path);let mut cursor=self.root.clone();
        let parts=path.split('/').collect::<Vec<_>>();
        for part in &parts[..parts.len()-1]{
            cursor.push(part);
            match fs::symlink_metadata(&cursor){Ok(m) if m.is_dir()&&plain_asset(&m)=>{},Ok(_)=>return Err("Git path has linked parent".into()),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())}
        }
        match fs::symlink_metadata(&p){
            Ok(m) if m.is_file()&&plain_asset(&m)&&m.len()<=MAX=>{},
            Ok(_)=>return Err("Git review only supports plain files up to 2 MiB".into()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
            Err(e)=>return Err(e.to_string())
        }
        let mut b=vec![];fs::File::open(p).and_then(|f|f.take(MAX+1).read_to_end(&mut b)).map_err(|e|e.to_string())?;if b.len() as u64>MAX{return Err("Git file exceeds review limit".into())}
        Ok(Some(b))
    }
    fn mode(&self,path:&str)->Result<String,String>{
        let records=self.run(&["ls-files","--stage","-z","--",path],None,false)?;
        let mut modes=BTreeMap::new();
        for raw in records.split(|b|*b==0).filter(|b|!b.is_empty()){
            let line=std::str::from_utf8(raw).map_err(|_|"Invalid index record")?;
            let (fields,p)=line.split_once('\t').ok_or("Malformed index entry")?;
            let fields:Vec<_>=fields.split(' ').collect();
            if p!=path||fields.len()!=3||!matches!(fields[0],"100644"|"100755"){return Err("Linked, submodule or ambiguous index mode; not editable".into())}
            modes.insert(fields[2],fields[0].to_owned());
        }
        Ok(modes.get("0").or_else(||modes.get("2")).or_else(||modes.get("3")).cloned().unwrap_or_else(||"100644".into()))
    }
    fn typed_side(&self,label:&str,path:&str,bytes:&[u8],inventory:&[crate::domain::asset::AssetInfo])->RefSide{
        let kind=match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(){"scene"=>"scene","prefab"=>"prefab","asset"=>"scriptable","renderer"=>"renderer","mtl"=>"material",_=>""};
        let mut side=RefSide{label:label.into(),refs:vec![],missing:vec![],problem:None};
        if kind.is_empty(){return side}
        let refs=std::str::from_utf8(bytes).map_err(|e|e.to_string()).and_then(|t|{
            if kind=="scene"{let s:crate::domain::Scene=serde_json::from_str(t).map_err(|e|e.to_string())?;s.validate_loaded_graph()?;}
            source_references(kind,t)
        });
        match refs{Ok(refs)=>{
            let repo=FsAssetRepository{paths:ProjectPaths{root:self.root.clone()},types:self.types.clone(),max_entries:20_000};
            let set:BTreeSet<_>=refs.into_iter().collect();
            for r in set{match r{
                SourceRef::Asset(id)=>{if inventory.iter().filter(|a|a.uuid==id&&!a.editor_only).count()!=1{side.missing.push(id.clone())}side.refs.push(id);}
                SourceRef::NativeEffect(id)=>{if inventory.iter().filter(|a|a.asset_type=="effect"&&!a.editor_only&&repo.native_effect_id(&a.url).ok().as_deref()==Some(id.as_str())).count()!=1{side.missing.push(format!("effect:{id}"))}side.refs.push(format!("effect:{id}"));}
            }}
        },Err(e)=>side.problem=Some(e)}
        side
    }
    pub fn review(&self,path:&str)->Result<Review,String>{
        let status=self.status()?;let row=status.rows.into_iter().find(|r|r.path==path).ok_or("File is no longer changed; refresh status")?;
        let raw=self.raw(path)?;
        let mode=self.mode(path)?;
        let diff=|cached:bool|->Result<String,String>{
            let mut args=vec!["diff","--no-ext-diff","--no-textconv","--no-renames","--binary","--ignore-submodules=all"];
            if cached{args.push("--cached")}args.extend(["--",path]);let bytes=self.run(&args,None,false)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        };
        let preview=raw.as_ref().map(|b|std::str::from_utf8(b).ok().map(|s|s.chars().take(8192).collect()).unwrap_or_else(||"Binary file (review SHA-256 and size)".into())).unwrap_or_else(||"Deleted file".into());
        let mut sides=vec![];let mut stage_block=None;
        if row.conflict(){
            let repo=FsAssetRepository{paths:ProjectPaths{root:self.root.clone()},types:self.types.clone(),max_entries:20_000};
            let entries=repo.scan()?;
            for (i,label) in [(1,"Base"),(2,"Ours"),(3,"Theirs")]{
                let spec=format!(":{i}:{path}");
                // Missing conflict stage (e.g. delete/modify) is normal.
                if let Ok(b)=self.run(&["show",&spec],None,false){sides.push(self.typed_side(label,path,&b,&entries));}
                else{sides.push(RefSide{label:label.into(),refs:vec![],missing:vec![],problem:Some("Stage absent or unreadable".into())});}
            }
            if let Some(bytes)=&raw{
                let side=self.typed_side("Resolved worktree",path,bytes,&entries);
                if std::str::from_utf8(bytes).ok().is_some_and(|s|s.lines().any(|l|l.starts_with("<<<<<<<")||l.starts_with("=======")||l.starts_with(">>>>>>>"))){stage_block=Some("Resolve conflict markers manually first".into());}
                if side.problem.is_some()||!side.missing.is_empty(){stage_block=Some("Resolved typed file has invalid data or missing/ambiguous references".into());}
                sides.push(side);
            }
        }
        // Staging exact source bytes intentionally bypasses conversions.
        // Refuse paths with Git filter, working-tree encoding or EOL attribute.
        let attrs=self.run(&["check-attr","-z","filter","working-tree-encoding","eol","--",path],None,false)?;
        let fields:Vec<_>=attrs.split(|b|*b==0).collect();
        if fields.len()!=10||fields[..9].chunks_exact(3).any(|r|!matches!(r[2],b"unspecified"|b"unset")){stage_block=Some("Git conversion attributes are not supported by exact-byte stage".into());}
        Ok(Review{row,head:status.head,index_diff:diff(true)?,worktree_diff:diff(false)?,worktree_sha:raw.as_ref().map(|b|hash(b)),worktree_bytes:raw.as_ref().map_or(0,|b|b.len() as u64),preview,mode,sides,stage_block})
    }
    pub fn mutate(&self,review:&Review,stage:bool)->Result<Status,String>{
        if self.review(&review.row.path)?!=*review{return Err("Git review is stale; review the exact current file again".into())}
        let path=&review.row.path;
        if stage{
            if let Some(e)=&review.stage_block{return Err(e.clone())}
            let raw=self.raw(path)?;
            if raw.as_ref().map(|b|hash(b))!=review.worktree_sha{return Err("Worktree changed after Git review".into())}
            if let Some(bytes)=raw{
                let oid=self.run(&["hash-object","-w","--no-filters","--stdin"],Some(&bytes),false)?;
                let id=std::str::from_utf8(&oid).map_err(|_|"Invalid Git object identity")?.trim();
                if ![40,64].contains(&id.len())||!id.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Invalid Git object identity".into())}
                let entry=format!("{},{},{}",review.mode,id,path);
                self.run(&["update-index","--add","--cacheinfo",&entry],None,false)?;
            }else{self.run(&["update-index","--force-remove","--",path],None,false)?;}
        }else{
            if review.head.is_none()||review.row.conflict(){return Err("Unstage needs HEAD and a non-conflicted review".into())}
            self.run(&["restore","--staged","--",path],None,false)?;
        }
        self.status().map_err(|e|format!("Index operation completed; status refresh failed: {e}"))
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn exact_porcelain_rejects_rename_traversal_and_partial(){
        assert_eq!(parse_status(b" M assets/a.scene\0?? assets/new.txt\0").unwrap().len(),2);
        assert!(parse_status(b"UU assets/a.scene\0").unwrap()[0].conflict());
        for b in [b" M ../bad\0".as_slice(),b" M assets/a",b"R  new\0old\0",b" M .git/config\0"]{assert!(parse_status(b).is_err())}
    }
    #[test]fn gd17_real_git_review_stage_unstage_and_stale_rejection(){
        let root=RunDirectory::create().unwrap();
        let git=std::env::var_os("PATH").and_then(|p|std::env::split_paths(&p).filter(|p|p.is_absolute()).map(|p|p.join(if cfg!(windows){"git.exe"}else{"git"})).find(|p|p.is_file())).expect("Git required on CI");
        let run=|args:&[&str]|assert!(Command::new(&git).arg("-C").arg(&root.0).args(args).status().unwrap().success());
        run(&["init","-q"]);run(&["config","user.name","Fixture"]);run(&["config","user.email","fixture@example.invalid"]);
        run(&["config","core.autocrlf","false"]);fs::create_dir(root.0.join("assets")).unwrap();
        let target=root.0.join("assets/a.txt");fs::write(&target,b"old\n").unwrap();run(&["add","--","assets/a.txt"]);run(&["commit","-qm","fixture"]);
        fs::write(&target,b"new\n").unwrap();
        let service=GitProject::new(&root.0,AssetTypeTable::default()).unwrap();
        let review=service.review("assets/a.txt").unwrap();assert!(review.worktree_diff.contains("+new"));assert!(review.index_diff.is_empty());
        fs::write(&target,b"changed\n").unwrap();assert!(service.mutate(&review,true).is_err());
        let fresh=service.review("assets/a.txt").unwrap();let staged=service.mutate(&fresh,true).unwrap();assert_eq!(staged.rows[0].index,'M');assert_eq!(fs::read(&target).unwrap(),b"changed\n");
        let indexed=service.review("assets/a.txt").unwrap();assert!(indexed.index_diff.contains("+changed"));assert_eq!(service.mutate(&indexed,false).unwrap().rows[0].worktree,'M');
        assert_eq!(fs::read(&target).unwrap(),b"changed\n");
        run(&["config","filter.bad.clean","unexpected-command"]);assert!(service.status().is_err());
    }

    #[test]fn gd17_real_git_typed_conflict_reference_review(){
        use crate::domain::{Scene,Component,ComponentId,Value,asset::{uuid_for_url,AssetTypeDecl}};
        let root=RunDirectory::create().unwrap();
        let git=std::env::var_os("PATH").and_then(|p|std::env::split_paths(&p).filter(|p|p.is_absolute()).map(|p|p.join(if cfg!(windows){"git.exe"}else{"git"})).find(|p|p.is_file())).expect("Git required on CI");
        let run=|args:&[&str]|Command::new(&git).arg("-C").arg(&root.0).args(args).status().unwrap().success();
        assert!(run(&["init","-q","-b","main"]));assert!(run(&["config","user.name","Fixture"]));assert!(run(&["config","user.email","fixture@example.invalid"]));assert!(run(&["config","core.autocrlf","false"]));
        fs::create_dir(root.0.join("assets")).unwrap();for name in ["base.png","ours.png","theirs.png"]{fs::write(root.0.join("assets").join(name),b"fixture").unwrap();}
        let make=|name:&str|{
            let mut s=Scene::new("Conflict fixture");
            let n=s.create_node(s.root,"Sprite",None).unwrap();let c=ComponentId(s.alloc_id());
            let uuid=uuid_for_url(&format!("db://assets/{name}"));
            s.node_mut(n).unwrap().components.push(Component{id:c,type_id:"cc.Sprite".into(),enabled:true,props:BTreeMap::from([("spriteFrame".into(),Value::Asset(Some(uuid)))])});
            serde_json::to_vec(&s).unwrap()
        };
        let path=root.0.join("assets/conflict.scene");fs::write(&path,make("base.png")).unwrap();assert!(run(&["add","--","assets"]));assert!(run(&["commit","-qm","base"]));
        assert!(run(&["checkout","-qb","theirs"]));fs::write(&path,make("theirs.png")).unwrap();assert!(run(&["commit","-qam","theirs"]));
        assert!(run(&["checkout","-q","main"]));let ours=make("ours.png");fs::write(&path,&ours).unwrap();assert!(run(&["commit","-qam","ours"]));assert!(!run(&["merge","--no-commit","--no-ff","theirs"]));
        let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"texture".into(),label:"Texture".into(),extensions:vec!["png".into()],icon:String::new(),color:None},AssetTypeDecl{id:"scene".into(),label:"Scene".into(),extensions:vec!["scene".into()],icon:String::new(),color:None}]};
        let service=GitProject::new(&root.0,types).unwrap();
        let invalid=service.review("assets/conflict.scene").unwrap();
        assert!(invalid.row.conflict());assert!(invalid.stage_block.is_some());
        assert_eq!(invalid.sides[0].refs,vec![uuid_for_url("db://assets/base.png")]);assert_eq!(invalid.sides[1].refs,vec![uuid_for_url("db://assets/ours.png")]);assert_eq!(invalid.sides[2].refs,vec![uuid_for_url("db://assets/theirs.png")]);
        assert!(service.mutate(&invalid,true).is_err());
        // Manual resolution in fixture only; production never writes source.
        let resolved=make("theirs.png");fs::write(&path,&resolved).unwrap();let valid=service.review("assets/conflict.scene").unwrap();assert!(valid.stage_block.is_none(),"{:?}",valid.stage_block);
        service.mutate(&valid,true).unwrap();assert_eq!(fs::read(&path).unwrap(),resolved);
        assert!(service.status().unwrap().rows.iter().all(|r|!r.conflict()));
    }
}
