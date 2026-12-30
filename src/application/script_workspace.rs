//! Script drafts, immutable language snapshots and checked preview transactions.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
use crate::{application::ports::AssetRepository,domain::asset::AssetInfo};
pub const FILE_LIMIT:usize=512*1024;
const TAB_LIMIT:usize=48;
const SNAPSHOT_LIMIT:usize=16*1024*1024;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Document{pub uuid:String,pub url:String,pub baseline:String,pub text:String,pub line:usize,pub column:usize}
impl Document{pub fn dirty(&self)->bool{self.text!=self.baseline}}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Source{pub path:String,pub text:String,pub editable:bool}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Snapshot{pub files:Vec<Source>,pub identities:BTreeMap<String,String>}
#[derive(Clone,Debug,Serialize)]
pub struct LanguageRequest{pub version:u8,pub files:Vec<Source>,pub file:String,pub position:usize,pub rename:Option<String>}
#[derive(Clone,Debug,Deserialize)]
pub struct Location{pub path:String,pub start:usize,pub length:usize,pub line:usize,pub column:usize,pub label:String}
#[derive(Clone,Debug,Deserialize)]
pub struct Diagnostic{#[serde(flatten)]pub location:Location,pub code:u32,pub category:String,pub message:String}
#[derive(Clone,Debug,Deserialize)]
pub struct Hover{#[serde(rename="type")]pub kind:String,pub documentation:String}
#[derive(Clone,Debug,Deserialize)]
pub struct Completion{pub name:String,pub kind:String,pub insert:String,pub start:usize,pub length:usize}
#[derive(Clone,Debug,PartialEq,Eq,Deserialize)]
pub struct Edit{pub path:String,pub text:String,pub count:usize}
#[derive(Clone,Debug,Deserialize)]
pub struct LanguageResult{pub version:u8,pub diagnostics:Vec<Diagnostic>,pub symbols:Vec<Location>,pub hover:Option<Hover>,pub completion:Vec<Completion>,pub definitions:Vec<Location>,pub references:Vec<Location>,pub edits:Vec<Edit>,#[serde(rename="renameError")]pub rename_error:Option<String>}
#[derive(Clone,Debug)]
pub struct Preview{pub snapshot:Snapshot,pub edits:Vec<Edit>,pub label:String}
#[derive(Default)]
pub struct ScriptWorkspace{pub docs:BTreeMap<String,Document>,pub active:Option<String>,pub preview:Option<Preview>,undo:Option<(Vec<Document>,Vec<Document>)>}
pub fn source_path(url:&str)->Result<&str,String>{
 let p=url.strip_prefix("db://").ok_or("Invalid script URL")?;
 if !p.starts_with("assets/")||p.len()>512||p.contains(['\\',':'])||p.split('/').any(|s|s.is_empty()||s=="."||s==".."){return Err("Invalid script URL".into())}Ok(p)
}
pub fn supported(a:&AssetInfo)->bool{!a.is_dir&&matches!(a.url.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(),"ts"|"js"|"txt"|"json"|"md"|"glsl"|"effect"|"vert"|"frag")}
fn is_script(path:&str)->bool{path.to_ascii_lowercase().ends_with(".ts")||path.to_ascii_lowercase().ends_with(".js")}
fn verify(repo:&dyn AssetRepository,url:&str,uuid:&str)->Result<AssetInfo,String>{
 source_path(url)?;let entries=repo.scan()?;let mut matches=entries.into_iter().filter(|a|a.uuid==uuid);
 let a=matches.next().filter(|a|a.url==url&&supported(a)).ok_or("Script asset moved, missing or unsupported")?;
 if matches.next().is_some(){return Err("Ambiguous script UUID".into())}Ok(a)
}
fn read(repo:&dyn AssetRepository,url:&str)->Result<String,String>{let s=repo.read_dependency_text(url,FILE_LIMIT as u64)?;if s.len()>FILE_LIMIT||s.contains('\0'){return Err("Expected bounded UTF-8 text".into())}Ok(s)}
impl ScriptWorkspace{
 pub fn dirty(&self)->bool{self.docs.values().any(Document::dirty)}
 pub fn owns(&self,url:&str)->bool{let p=url.to_ascii_lowercase();let prefix=format!("{p}/");self.docs.keys().any(|u|{let u=u.to_ascii_lowercase();u==p||u.starts_with(&prefix)})}
 pub fn open(&mut self,repo:&dyn AssetRepository,url:&str,uuid:&str)->Result<(),String>{
  verify(repo,url,uuid)?;
  if let Some(doc)=self.docs.get(url){if doc.uuid!=uuid{return Err("Open draft identity changed".into())}}
  else{if self.docs.len()>=TAB_LIMIT{return Err("Close a tab before opening another".into())}let text=read(repo,url)?;self.docs.insert(url.into(),Document{uuid:uuid.into(),url:url.into(),baseline:text.clone(),text,line:1,column:1});}
  self.active=Some(url.into());Ok(())
 }
 pub fn save(&mut self,repo:&dyn AssetRepository,url:&str)->Result<(),String>{
  let d=self.docs.get_mut(url).ok_or("Missing script tab")?;verify(repo,url,&d.uuid)?;
  if d.text.len()>FILE_LIMIT||d.text.contains('\0'){return Err("Draft exceeds text limit".into())}
  if d.dirty(){repo.write_text_checked(url,&d.baseline,&d.text)?;d.baseline=d.text.clone();}
  else if read(repo,url)?!=d.baseline{return Err("Disk source changed; reload explicitly".into())}
  self.undo=None;Ok(())
 }
 pub fn reload(&mut self,repo:&dyn AssetRepository,url:&str,discard:bool)->Result<(),String>{
  let d=self.docs.get_mut(url).ok_or("Missing tab")?;if d.dirty()&&!discard{return Err("Confirm discard first".into())}
  verify(repo,url,&d.uuid)?;let text=read(repo,url)?;d.baseline=text.clone();d.text=text;self.undo=None;self.preview=None;Ok(())
 }
 pub fn close(&mut self,url:&str,discard:bool)->Result<(),String>{
  let d=self.docs.get(url).ok_or("Missing tab")?;if d.dirty()&&!discard{return Err("Save or discard the draft".into())}
  self.docs.remove(url);self.undo=None;self.preview=None;
  if self.active.as_deref()==Some(url){self.active=self.docs.keys().next().cloned();}Ok(())
 }
 pub fn snapshot(&self,repo:&dyn AssetRepository,only_scripts:bool)->Result<Snapshot,String>{
  let entries=repo.scan()?;let mut files=vec![];let mut identities=BTreeMap::new();let mut seen=BTreeSet::new();let mut ids=BTreeSet::new();let mut bytes=0;
  for a in entries.iter().filter(|a|supported(a)){
   let path=source_path(&a.url)?;if only_scripts&&!is_script(path){continue}
   if !seen.insert(path.to_ascii_lowercase())||!ids.insert(a.uuid.clone()){return Err("Ambiguous source paths or IDs".into())}
   if files.len()>=512{return Err("Source snapshot exceeds 512 files".into())}
   let disk=read(repo,&a.url)?;let s=match self.docs.get(&a.url){Some(d)=>{if d.uuid!=a.uuid||d.baseline!=disk{return Err(format!("Disk source changed: {}",a.url))}d.text.clone()},None=>disk};
   bytes+=s.len();if s.len()>FILE_LIMIT||bytes>SNAPSHOT_LIMIT{return Err("Source snapshot too large".into())}
   files.push(Source{path:path.into(),text:s,editable:true});identities.insert(path.into(),a.uuid.clone());
  }
  for d in self.docs.values(){let p=source_path(&d.url)?;if (!only_scripts||is_script(p))&&identities.get(p)!=Some(&d.uuid){return Err("Open script missing or replaced".into())}}
  files.sort_by(|a,b|a.path.cmp(&b.path));Ok(Snapshot{files,identities})
 }
 pub fn replace_preview(&mut self,repo:&dyn AssetRepository,query:&str,replacement:&str,all:bool)->Result<usize,String>{
  if query.is_empty()||query.len()>4096||replacement.len()>4096{return Err("Enter a bounded search string".into())}
  let snapshot=self.snapshot(repo,false)?;let active=self.active.as_deref().and_then(|u|source_path(u).ok());let mut edits=vec![];
  for f in &snapshot.files{if !all&&active!=Some(f.path.as_str()){continue}let count=f.text.matches(query).count();if count>0{let text=f.text.replace(query,replacement);if text.len()>FILE_LIMIT{return Err("Replacement exceeds limit".into())}edits.push(Edit{path:f.path.clone(),text,count});}}
  let n=edits.iter().map(|e|e.count).sum();self.preview=Some(Preview{snapshot,edits,label:"Replace literal".into()});Ok(n)
 }
 pub fn apply_preview(&mut self,repo:&dyn AssetRepository)->Result<usize,String>{
  let p=self.preview.as_ref().ok_or("Prepare a preview first")?;
  let current=self.snapshot(repo,p.label=="Semantic rename")?;
  if current!=p.snapshot{return Err("Source snapshot changed; preview again".into())}
  if p.edits.is_empty(){return Err("No changes".into())}
  let mut next=self.docs.clone();let mut before=vec![];let mut after=vec![];let mut paths=BTreeSet::new();
  for e in &p.edits{
   if !paths.insert(e.path.clone())||e.text.len()>FILE_LIMIT||e.text.contains('\0'){return Err("Invalid preview edit".into())}
   let uuid=current.identities.get(&e.path).ok_or("Edit outside snapshot")?;
   let source=current.files.iter().find(|f|f.path==e.path&&f.editable).ok_or("Edit outside writable source")?;
   let url=format!("db://{}",e.path);
   let old=next.get(&url).cloned().unwrap_or(Document{url:url.clone(),uuid:uuid.clone(),baseline:source.text.clone(),text:source.text.clone(),line:1,column:1});
   let mut new=old.clone();new.text=e.text.clone();before.push(old);after.push(new.clone());next.insert(url,new);
  }
  if next.len()>TAB_LIMIT{return Err("Close tabs to apply all edits".into())}
  let n=after.len();self.docs=next;self.undo=Some((before,after));self.preview=None;Ok(n)
 }
 pub fn undo_preview(&mut self)->Result<(),String>{
  let (before,after)=self.undo.as_ref().ok_or("No draft transaction to undo")?;
  if after.iter().any(|d|self.docs.get(&d.url).is_none_or(|now|now.uuid!=d.uuid||now.baseline!=d.baseline||now.text!=d.text)){return Err("A draft changed after this transaction".into())}
  for d in before{self.docs.insert(d.url.clone(),d.clone());}self.undo=None;Ok(())
 }
}
pub fn utf16_offset(text:&str,line:usize,column:usize)->Option<usize>{
 if line==0||column==0{return None}let mut offset=0;
 for (i,s) in text.split_inclusive('\n').enumerate(){if i+1==line{let content=s.trim_end_matches(['\r','\n']);let mut utf=0;for (j,c) in content.chars().enumerate(){if j+1==column{return Some(offset+utf)}utf+=c.len_utf16();}return (content.chars().count()+1==column).then_some(offset+utf)}offset+=s.encode_utf16().count();}
 (line==text.matches('\n').count()+1&&column==1).then_some(offset)
}
pub fn replace_span(text:&str,start:usize,len:usize,replacement:&str)->Result<String,String>{
 fn byte(s:&str,u:usize)->Option<usize>{let mut p=0;for(i,c)in s.char_indices(){if p==u{return Some(i)}p+=c.len_utf16();if p>u{return None}}(p==u).then_some(s.len())}
 let a=byte(text,start).ok_or("Invalid UTF-16 start")?;let b=byte(text,start.checked_add(len).ok_or("Offset overflow")?).ok_or("Invalid UTF-16 end")?;
 let mut out=text.to_owned();out.replace_range(a..b,replacement);if out.len()>FILE_LIMIT{return Err("Draft exceeds limit".into())}Ok(out)
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn unicode_positions_are_utf16_and_never_split_surrogates(){assert_eq!(utf16_offset("😀ab\nβ",1,2),Some(2));assert_eq!(replace_span("😀abc",2,1,"z").unwrap(),"😀zbc");assert!(replace_span("😀",1,1,"x").is_err());assert_eq!(utf16_offset("x\n",2,1),Some(2));}
}
