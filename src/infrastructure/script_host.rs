//! Trusted host adapter. No project-controlled executable/tool resolution or auto install.
use std::{fs,path::{Path,PathBuf},process::{Child,Command,Stdio},sync::mpsc::{self,Receiver},time::{Duration,Instant}};
use serde::Deserialize;
use crate::application::script_workspace::{LanguageRequest,LanguageResult,Source};
use super::host_process::{RunDirectory,diagnostics,wait_controlled};
fn tool(file:&str)->Result<PathBuf,String>{
 if let Some(p)=std::env::var_os("COCOS_SEMANTIC_TOOL").map(PathBuf::from).filter(|p|p.is_absolute()){
  if let Some(dir)=p.parent(){let f=dir.join(file);if f.is_file(){return Ok(f)}}
 }
 let exe=std::env::current_exe().map_err(|e|e.to_string())?;
 for root in exe.ancestors().skip(1).take(6){let p=root.join("tools/semantic-index").join(file);if p.is_file(){return Ok(p)}}
 Err("Trusted tools/semantic-index not found beside the Editor".into())
}
fn command(file:&str)->Result<Command,String>{
 let tool=tool(file)?;
 let node=std::env::var_os("COCOS_SEMANTIC_NODE").or_else(||std::env::var_os("COCOS_NODE_EXECUTABLE"));
 let mut c=match node{Some(p)=>{let p=PathBuf::from(p);if !p.is_absolute()||!p.is_file(){return Err("Configured Node path must be absolute".into())}Command::new(p)},None=>Command::new("node")};
 c.arg(&tool).current_dir(tool.parent().unwrap()).env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null());Ok(c)
}
fn bounded(path:&Path,max:usize)->Result<Vec<u8>,String>{super::atomic_scene_file::read_bounded(path,max)?.ok_or("Missing result".into())}
pub fn declarations(root:&Path)->Result<Vec<Source>,String>{
 let temp=root.join("temp");let dir=temp.join("declarations");if !dir.exists(){return Ok(vec![])}
 for p in [&temp,&dir]{let m=fs::symlink_metadata(p).map_err(|e|e.to_string())?;if !m.is_dir()||!super::asset_identity::plain_asset(&m){return Err("Declaration folder is not plain".into())}}
 let mut out=vec![];let mut total=0;
 for folder in [dir.clone(),dir.join("engine")]{if !folder.exists(){continue}let m=fs::symlink_metadata(&folder).map_err(|e|e.to_string())?;if !m.is_dir()||!super::asset_identity::plain_asset(&m){return Err("Declaration folder is not plain".into())}
  for e in fs::read_dir(&folder).map_err(|e|e.to_string())?{let e=e.map_err(|e|e.to_string())?;let p=e.path();if !p.to_string_lossy().ends_with(".d.ts"){continue}let m=fs::symlink_metadata(&p).map_err(|e|e.to_string())?;if !m.is_file()||!super::asset_identity::plain_asset(&m){return Err("Declaration source is not plain".into())}
   let text=String::from_utf8(bounded(&p,4*1024*1024)?).map_err(|e|e.to_string())?;total+=text.len();if total>12*1024*1024||out.len()>=128{return Err("Generated declaration snapshot exceeds limit".into())}
   let path=p.strip_prefix(root).map_err(|e|e.to_string())?.to_string_lossy().replace('\\',"/");out.push(Source{path,text,editable:false});
  }
 }out.sort_by(|a,b|a.path.cmp(&b.path));Ok(out)
}
pub fn analyze(req:LanguageRequest)->Result<Receiver<Result<LanguageResult,String>>,String>{
 let mut c=command("editor-language.cjs")?;
 let (tx,rx)=mpsc::channel();
 std::thread::Builder::new().name("script-language".into()).spawn(move||{
  let result=(||{
   let stage=RunDirectory::create()?;let input=stage.0.join("request.json");let output=stage.0.join("result.json");let stderr=stage.0.join("stderr.txt");
   let bytes=serde_json::to_vec(&req).map_err(|e|e.to_string())?;if bytes.len()>32*1024*1024{return Err("Language request too large".into())}
   fs::write(&input,bytes).map_err(|e|e.to_string())?;
   let mut child=c.arg(input).arg(&output).stdout(Stdio::null()).stderr(Stdio::from(fs::File::create(&stderr).map_err(|e|e.to_string())?)).spawn().map_err(|e|format!("Cannot launch pinned TypeScript tool: {e}"))?;
   let status=wait_controlled(&mut child,None,Duration::from_secs(35),"TypeScript language service")?;
   if !status.success(){return Err(format!("Language service: {}",diagnostics(&stderr)))}
   let response:LanguageResult=serde_json::from_slice(&bounded(&output,32*1024*1024)?).map_err(|e|e.to_string())?;
   if response.version!=1||response.completion.len()>160||response.diagnostics.len()>256||response.symbols.len()>512||response.references.len()>512||response.definitions.len()>512{return Err("Invalid language response".into())}
   Ok(response)
  })();let _=tx.send(result);
 }).map_err(|e|e.to_string())?;Ok(rx)
}
#[derive(Debug,Clone,Deserialize)]pub struct DebugFrame{pub name:String,pub line:usize,pub column:usize}
#[derive(Debug,Clone,Deserialize)]pub struct Local{pub name:String,pub value:String}
#[derive(Debug,Clone,Deserialize)]pub struct DebugReport{pub version:u8,pub serial:u64,pub revision:u64,pub state:String,pub message:String,pub frames:Vec<DebugFrame>,pub locals:Vec<Local>}
pub struct ScriptDebug{child:Child,stage:RunDirectory,started:Instant,serial:u64,report:Option<DebugReport>,stopped:bool}
impl ScriptDebug{
 pub fn launch(source:&str,line:usize)->Result<Self,String>{
  let stage=RunDirectory::create()?;let input=stage.0.join("request.json");let mut c=command("editor-debug.cjs")?;
  fs::write(input,serde_json::to_vec(&serde_json::json!({"version":1,"source":source,"line":line})).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
  let child=c.arg(&stage.0).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e|format!("Cannot start script debug host: {e}"))?;
  Ok(Self{child,stage,started:Instant::now(),serial:0,report:None,stopped:false})
 }
 pub fn report(&self)->Option<&DebugReport>{self.report.as_ref()}
 pub fn pending(&self)->bool{self.report.as_ref().map_or(self.serial!=0,|r|r.serial!=self.serial)}
 pub fn stopped(&self)->bool{self.stopped}
 pub fn poll(&mut self)->Result<(),String>{
  if self.stopped{return Ok(())}
  let exited=self.child.try_wait().map_err(|e|e.to_string())?.is_some();
  let path=self.stage.0.join("report.json");
  if let Ok(raw)=bounded(&path,256*1024){if let Ok(r)=serde_json::from_slice::<DebugReport>(&raw){
   if r.version==1&&r.serial<=self.serial&&r.frames.len()<=32&&r.locals.len()<=64&&matches!(r.state.as_str(),"starting"|"running"|"paused"|"finished"|"failed"|"stopped")&&self.report.as_ref().is_none_or(|o|r.revision>o.revision){self.report=Some(r);}
  }}
  if exited{self.stopped=true;if self.report.as_ref().is_none_or(|r|!matches!(r.state.as_str(),"finished"|"failed"|"stopped")){return Err("Debug host exited without a terminal report".into())}return Ok(())}
  if self.started.elapsed()>Duration::from_secs(125){self.stop()?;return Err("Script debug timed out".into())}
  Ok(())
 }
 pub fn send(&mut self,op:&str)->Result<(),String>{
  if self.stopped||self.pending()||self.report.as_ref().is_none_or(|r|r.state!="paused")||!matches!(op,"step"|"continue"){return Err("Wait for a paused source frame".into())}
  let serial=self.serial+1;let raw=serde_json::to_vec(&serde_json::json!({"version":1,"serial":serial,"op":op})).map_err(|e|e.to_string())?;
  super::atomic_scene_file::publish(&self.stage.0.join("command.json"),&raw,false,||Ok(())).or_else(|_|super::atomic_scene_file::publish(&self.stage.0.join("command.json"),&raw,true,||Ok(())))?;
  self.serial=serial;Ok(())
 }
 pub fn stop(&mut self)->Result<(),String>{if self.stopped{return Ok(())}if self.child.try_wait().map_err(|e|e.to_string())?.is_none(){self.child.kill().map_err(|e|e.to_string())?;self.child.wait().map_err(|e|e.to_string())?;}self.stopped=true;Ok(())}
}
impl Drop for ScriptDebug{fn drop(&mut self){let _=self.stop();}}
#[cfg(test)]
mod tests{
 use super::*;
 use crate::{application::{ports::AssetRepository,script_workspace::{ScriptWorkspace,Preview,Edit,LanguageRequest,Source}},infrastructure::fs_repos::{FsAssetRepository,ProjectPaths}};
 #[test]
 fn draft_transaction_stale_disk_and_confirmed_save(){
  let stage=RunDirectory::create().unwrap();let dir=stage.0.join("assets");fs::create_dir(&dir).unwrap();
  fs::write(dir.join("A.ts"),"const name = 'A';").unwrap();fs::write(dir.join("B.ts"),"const name = 'B';").unwrap();
  let repo=FsAssetRepository{paths:ProjectPaths{root:stage.0.clone()},types:Default::default(),max_entries:100};
  let a=repo.scan().unwrap().into_iter().find(|a|a.url.ends_with("/A.ts")).unwrap();let mut w=ScriptWorkspace::default();w.open(&repo,&a.url,&a.uuid).unwrap();
  let original=w.snapshot(&repo,true).unwrap();w.preview=Some(Preview{snapshot:original.clone(),edits:vec![Edit{path:"assets/A.ts".into(),text:"const other = 'A';".into(),count:1},Edit{path:"assets/B.ts".into(),text:"const other = 'B';".into(),count:1}],label:"Semantic rename".into()});
  fs::write(dir.join("B.ts"),"external change").unwrap();assert!(w.apply_preview(&repo).is_err());assert_eq!(w.docs.len(),1);assert!(!w.dirty());
  fs::write(dir.join("B.ts"),"const name = 'B';").unwrap();assert_eq!(w.apply_preview(&repo).unwrap(),2);assert!(w.dirty());assert_eq!(fs::read_to_string(dir.join("A.ts")).unwrap(),"const name = 'A';");
  w.undo_preview().unwrap();assert!(!w.dirty());assert!(w.owns("db://assets"));
  w.docs.get_mut(&a.url).unwrap().text="const name = 'edited';".into();assert!(w.close(&a.url,false).is_err());
  fs::write(dir.join("A.ts"),"external").unwrap();assert!(w.save(&repo,&a.url).is_err());assert_eq!(fs::read_to_string(dir.join("A.ts")).unwrap(),"external");assert!(w.dirty());
  w.reload(&repo,&a.url,true).unwrap();assert!(!w.dirty());w.docs.get_mut(&a.url).unwrap().text="const verified = 1;".into();w.save(&repo,&a.url).unwrap();assert_eq!(fs::read_to_string(dir.join("A.ts")).unwrap(),"const verified = 1;");
 }
 #[test]
 #[ignore="requires pinned Node and TypeScript installed"]
 fn actual_script_language_and_debug_adapter(){
  let text="function test(): number {\n const seed: number = 4;\n const result = seed + 2;\n return result;\n}\ntest();";
  let q=LanguageRequest{version:1,files:vec![Source{path:"assets/a.ts".into(),text:text.into(),editable:true}],file:"assets/a.ts".into(),position:text.find("seed").unwrap()+1,rename:Some("start".into())};
  let r=analyze(q).unwrap().recv_timeout(Duration::from_secs(40)).unwrap().unwrap();assert_eq!(r.diagnostics.len(),0);assert!(r.edits[0].text.contains("start + 2"));
  let mut dbg=ScriptDebug::launch(text,3).unwrap();
  fn wait(d:&mut ScriptDebug,serial:u64,state:&str){for _ in 0..300{d.poll().unwrap();if d.report().is_some_and(|r|r.serial==serial&&r.state==state){return}std::thread::sleep(Duration::from_millis(40));}panic!("debug report: {:?}",d.report());}
  wait(&mut dbg,0,"paused");assert_eq!(dbg.report().unwrap().frames[0].line,3);assert!(dbg.report().unwrap().locals.iter().any(|l|l.name=="seed"&&l.value=="4"));
  dbg.send("step").unwrap();wait(&mut dbg,1,"paused");assert_eq!(dbg.report().unwrap().frames[0].line,4);
  dbg.send("continue").unwrap();wait(&mut dbg,2,"finished");dbg.stop().unwrap();assert!(dbg.stopped());
  let mut stopped=ScriptDebug::launch(text,3).unwrap();wait(&mut stopped,0,"paused");stopped.stop().unwrap();assert!(stopped.stopped());
 }
}
