//! Dockable source workspace. Compiler/indexing and execution are distinct actions.
use std::sync::mpsc::{Receiver,TryRecvError};
use egui::{Color32,FontId,Ui,RichText};
use crate::{application::script_workspace::{self as sw,Snapshot,LanguageRequest,LanguageResult,Location,Preview},extension::api::{Panel,PanelEnv},infrastructure::script_host::{self,ScriptDebug}};
struct Query{snapshot:Snapshot,decls:Vec<sw::Source>,url:String,position:usize,rename:bool,rx:Receiver<Result<LanguageResult,String>>}
struct Answer{snapshot:Snapshot,decls:Vec<sw::Source>,url:String,position:usize,result:LanguageResult}
#[derive(Default)]
pub struct ScriptEditorPanel{
 asset_filter:String,find:String,replacement:String,all:bool,rename:String,status:String,
 pending:Option<Query>,answer:Option<Answer>,goto:Option<(usize,usize)>,confirm:Option<(String,bool)>,
 debug:Option<ScriptDebug>,debug_source:String,debug_url:String,debug_line:usize,trust:bool,
}
fn highlight(ui:&Ui,s:&str,width:f32)->std::sync::Arc<egui::Galley>{
 let mut job=egui::text::LayoutJob::default();job.wrap.max_width=width;
 let font=FontId::monospace(13.);let normal=ui.visuals().text_color();
 let format=|color|egui::TextFormat{font_id:font.clone(),color,..Default::default()};
 let bytes=s.as_bytes();let mut i=0;
 while i<s.len(){let start=i;let c=s[i..].chars().next().unwrap();i+=c.len_utf8();let color;
  if bytes[start..].starts_with(b"//"){i=s[start..].find('\n').map_or(s.len(),|n|start+n);color=Color32::from_rgb(110,167,127);}
  else if bytes[start..].starts_with(b"/*"){i=s[start+2..].find("*/").map_or(s.len(),|n|start+2+n+2);color=Color32::from_rgb(110,167,127);}
  else if matches!(c,'"'|'\''|'`'){let mut escaped=false;while i<s.len(){let t=s[i..].chars().next().unwrap();i+=t.len_utf8();if t==c&&!escaped{break}if t=='\n'&&c!='`'{break}escaped=t=='\\'&&!escaped;}color=Color32::from_rgb(230,190,123);}
  else if c.is_alphabetic()||c=='_'||c=='$'{while i<s.len(){let t=s[i..].chars().next().unwrap();if !t.is_alphanumeric()&&t!='_'&&t!='$'{break}i+=t.len_utf8();}
   color=if matches!(&s[start..i],"class"|"interface"|"type"|"const"|"let"|"var"|"public"|"private"|"protected"|"static"|"readonly"|"export"|"import"|"from"|"extends"|"implements"|"new"|"function"|"return"|"if"|"else"|"switch"|"case"|"for"|"while"|"throw"|"try"|"catch"|"async"|"await"|"this"|"super"|"true"|"false"|"null"|"undefined"){Color32::from_rgb(151,177,255)}else{normal};}
  else if c.is_ascii_digit(){while i<s.len()&&s.as_bytes()[i].is_ascii_digit(){i+=1;}color=Color32::from_rgb(187,220,154);}
  else{color=normal}
  job.append(&s[start..i],0.,format(color));
 }
 ui.fonts_mut(|fonts|fonts.layout_job(job))
}
fn char_index(text:&str,line:usize,column:usize)->usize{
 let mut n=0;for(i,l)in text.split_inclusive('\n').enumerate(){if i+1==line{return n+column.saturating_sub(1).min(l.trim_end_matches(['\r','\n']).chars().count())}n+=l.chars().count();}n
}
fn position(text:&str,index:usize)->(usize,usize){let(mut line,mut col)=(1,1);for c in text.chars().take(index){if c=='\n'{line+=1;col=1}else{col+=1}}(line,col)}
fn column_from_utf16(text:&str,line:usize,u:usize)->usize{let s=text.split('\n').nth(line.saturating_sub(1)).unwrap_or("");let mut n=0;let mut c=1;for ch in s.chars(){if n>=u.saturating_sub(1){break}n+=ch.len_utf16();c+=1;}c}
fn repo_root(repo:&dyn crate::application::ports::AssetRepository)->Option<std::path::PathBuf>{repo.absolute_path("db://assets")?.parent().map(std::path::Path::to_path_buf)}
impl ScriptEditorPanel{
 fn begin(&mut self,ctx:&mut crate::application::EditorContext,rename:bool)->Result<(),String>{
  if self.pending.is_some(){return Err("Language query already running".into())}
  let repo=ctx.script_repo();let w=&ctx.script_workspace;let url=w.active.clone().ok_or("Open a script")?;let d=w.docs.get(&url).ok_or("Missing tab")?;
  let file=sw::source_path(&url)?.to_owned();if !file.to_ascii_lowercase().ends_with(".ts")&&!file.to_ascii_lowercase().ends_with(".js"){return Err("Language service supports TS/JS only".into())}
  let position=sw::utf16_offset(&d.text,d.line,d.column).ok_or("Caret outside source")?;
  let snapshot=w.snapshot(repo.as_ref(),true)?;let decls=repo_root(repo.as_ref()).map(|r|script_host::declarations(&r)).transpose()?.unwrap_or_default();
  let mut files=snapshot.files.clone();files.extend(decls.clone());let req=LanguageRequest{version:1,files,file,position,rename:rename.then(||self.rename.clone())};
  let rx=script_host::analyze(req)?;self.pending=Some(Query{snapshot,decls,url,position,rename,rx});self.status="Analyzing immutable source snapshot…".into();Ok(())
 }
 fn fresh(ctx:&crate::application::EditorContext,snapshot:&Snapshot,decls:&[sw::Source])->Result<(),String>{
  let repo=ctx.script_repo();if ctx.script_workspace.snapshot(repo.as_ref(),true)?!=*snapshot{return Err("Source changed; run Analyze again".into())}
  let now=repo_root(repo.as_ref()).map(|r|script_host::declarations(&r)).transpose()?.unwrap_or_default();
  if now!=decls{return Err("Cocos declarations changed; analyze again".into())}Ok(())
 }
 fn poll(&mut self,ctx:&mut crate::application::EditorContext){
  let Some(q)=self.pending.take()else{return};match q.rx.try_recv(){
   Err(TryRecvError::Empty)=>self.pending=Some(q),Err(TryRecvError::Disconnected)=>self.status="Language worker disconnected".into(),
   Ok(Err(e))=>self.status=e,Ok(Ok(r))=>{
    if let Err(e)=Self::fresh(ctx,&q.snapshot,&q.decls){self.status=e;return}
    if q.rename{if let Some(e)=r.rename_error.as_ref(){self.status=e.clone()}else{ctx.script_workspace.preview=Some(Preview{snapshot:q.snapshot.clone(),edits:r.edits.clone(),label:"Semantic rename".into()});self.status="Review rename draft changes".into();}}
    else{self.status=format!("{} diagnostics, {} symbols",r.diagnostics.len(),r.symbols.len());}
    self.answer=Some(Answer{snapshot:q.snapshot,decls:q.decls,url:q.url,position:q.position,result:r});
   }
  }
 }
 fn navigate(&mut self,ctx:&mut crate::application::EditorContext,l:&Location)->Result<(),String>{
  let answer=self.answer.as_ref().ok_or("Analyze first")?;Self::fresh(ctx,&answer.snapshot,&answer.decls)?;
  let uuid=answer.snapshot.identities.get(&l.path).ok_or("Definition is in read-only declaration; use hover or external IDE")?.clone();let url=format!("db://{}",l.path);
  ctx.open_script_document(&url,&uuid)?;
  let d=ctx.script_workspace.docs.get(&url).ok_or("Missing tab")?;
  self.goto=Some((l.line,column_from_utf16(&d.text,l.line,l.column)));Ok(())
 }
 fn debug_ui(&mut self,ui:&mut Ui,ctx:&mut crate::application::EditorContext){
  ui.separator();ui.strong("Standalone TypeScript Debugger");
  ui.weak("Explicit trusted standalone script only. Cocos component/module debugging requires the runtime module adapter. No Evaluate or watch expressions.");
  if let Some(d)=self.debug.as_mut(){
   if let Err(e)=d.poll(){self.status=e;let _=d.stop();}
   if let Some(r)=d.report(){ui.label(format!("{} · {}",r.state,r.message));for f in &r.frames{ui.monospace(format!("{} :{}:{}",f.name,f.line,f.column));}for v in &r.locals{ui.monospace(format!("{} = {}",v.name,v.value));}
    if let Some(f)=r.frames.first(){if ctx.script_workspace.active.as_deref()==Some(self.debug_url.as_str())&&ctx.script_workspace.docs.get(&self.debug_url).is_some_and(|s|s.text==self.debug_source)&&ui.button("Go to paused source").clicked(){self.goto=Some((f.line,column_from_utf16(&self.debug_source,f.line,f.column)));}}
   }
   let paused=d.report().is_some_and(|r|r.state=="paused")&&!d.pending()&&!d.stopped();
   ui.horizontal(|ui|{if ui.add_enabled(paused,egui::Button::new("Continue")).clicked(){if let Err(e)=d.send("continue"){self.status=e;}}if ui.add_enabled(paused,egui::Button::new("Step over")).clicked(){if let Err(e)=d.send("step"){self.status=e;}}if ui.add_enabled(!d.stopped(),egui::Button::new("Stop")).clicked(){if let Err(e)=d.stop(){self.status=e;}}});
   if !d.stopped(){ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));}
  }
  let idle=self.debug.as_ref().is_none_or(ScriptDebug::stopped);let active=ctx.script_workspace.active.as_ref().and_then(|u|ctx.script_workspace.docs.get(u));
  if let Some(doc)=active{
   if self.debug_line==0{self.debug_line=doc.line.max(1);}
   ui.horizontal(|ui|{ui.label("Source breakpoint line");ui.add(egui::DragValue::new(&mut self.debug_line).range(1..=100000));if ui.button("At caret").clicked(){self.debug_line=doc.line;}});
   ui.checkbox(&mut self.trust,"I trust this script; execute a standalone snapshot");
   if ui.add_enabled(idle&&self.trust&&doc.url.to_ascii_lowercase().ends_with(".ts")&&!ctx.playing&&!ctx.runtime_reserved()&&!ctx.build_busy(),egui::Button::new("Launch breakpoint")).clicked(){
    match ScriptDebug::launch(&doc.text,self.debug_line.max(1)){Ok(d)=>{self.debug_url=doc.url.clone();self.debug_source=doc.text.clone();self.debug=Some(d);self.trust=false;self.status="Starting owned source debugger".into()},Err(e)=>self.status=e}
   }
  }
 }
}
impl Panel for ScriptEditorPanel{
 fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){egui::ScrollArea::vertical().id_salt("script-panel").show(ui,|ui|self.content(ui,env));}
}
impl ScriptEditorPanel{
 fn content(&mut self,ui:&mut Ui,env:&mut PanelEnv){
  let focused=env.focused;let ctx=&mut *env.ctx;let repo=ctx.script_repo();self.poll(ctx);if self.pending.is_some(){ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));}
  ui.heading("Script Editor");ui.horizontal(|ui|{ui.label("Open text asset");ui.text_edit_singleline(&mut self.asset_filter);});
  let filter=self.asset_filter.to_lowercase();
  if !filter.is_empty()||ctx.script_workspace.docs.is_empty(){
   let assets:Vec<_>=ctx.assets.iter().filter(|a|sw::supported(a)&&a.url.to_lowercase().contains(&filter)).take(60).map(|a|(a.url.clone(),a.uuid.clone())).collect();
   egui::ScrollArea::vertical().id_salt("script-assets").max_height(110.).show(ui,|ui|{for(url,id)in assets{if ui.button(url.trim_start_matches("db://assets/")).clicked(){if let Err(e)=ctx.open_script_document(&url,&id){self.status=e;}else{self.asset_filter.clear();}}}});
  }
  let tabs:Vec<_>=ctx.script_workspace.docs.values().map(|d|(d.url.clone(),d.dirty())).collect();
  ui.horizontal_wrapped(|ui|{for(url,dirty)in tabs{let name=url.rsplit('/').next().unwrap_or(&url);if ui.selectable_label(ctx.script_workspace.active.as_deref()==Some(url.as_str()),format!("{name}{}",if dirty{" *"}else{""})).on_hover_text(&url).clicked(){ctx.script_workspace.active=Some(url.clone());self.goto=None;}
   if ui.small_button("x").on_hover_text(format!("Close {name}")).clicked(){if dirty{self.confirm=Some((url,false))}else{let _=ctx.script_workspace.close(&url,false);}}}});
  let Some(url)=ctx.script_workspace.active.clone()else{ui.label(&self.status);self.debug_ui(ui,ctx);return};
  let busy=ctx.playing||ctx.runtime_reserved()||ctx.build_busy()||ctx.packages_busy();
  if focused&&!busy&&ui.input_mut(|i|i.consume_key(egui::Modifiers::CTRL,egui::Key::S)){self.status=ctx.script_workspace.save(repo.as_ref(),&url).err().unwrap_or("Saved exact source".into());}
  ui.horizontal_wrapped(|ui|{
   if ui.add_enabled(!busy,egui::Button::new("Save")).clicked(){self.status=match ctx.script_workspace.save(repo.as_ref(),&url){Ok(())=>"Saved exact source".into(),Err(e)=>e};}
   if ui.button("Reload disk").clicked(){if ctx.script_workspace.docs.get(&url).is_some_and(|d|d.dirty()){self.confirm=Some((url.clone(),true))}else{self.status=ctx.script_workspace.reload(repo.as_ref(),&url,false).err().unwrap_or("Reloaded".into());}}
   if ui.button("Open external IDE").clicked(){if ctx.script_workspace.docs.get(&url).is_some_and(|d|d.dirty()){self.status="Save draft first; external IDE opens disk source".into();}else{ctx.open_in_ide(Some(&url));}}
   if ui.add_enabled(!busy&&self.pending.is_none(),egui::Button::new("Analyze / Complete / Hover")).clicked(){if let Err(e)=self.begin(ctx,false){self.status=e;}}
  });
  if let Some((target,reload))=self.confirm.clone(){ui.group(|ui|{ui.label(format!("Discard unsaved draft? {target}"));ui.horizontal(|ui|{
   if ui.add_enabled(!busy,egui::Button::new("Save")).clicked(){match ctx.script_workspace.save(repo.as_ref(),&target){Ok(())=>{if reload{let _=ctx.script_workspace.reload(repo.as_ref(),&target,false);}else{let _=ctx.script_workspace.close(&target,false);}self.confirm=None},Err(e)=>self.status=e}}
   if ui.button("Discard").clicked(){self.status=if reload{ctx.script_workspace.reload(repo.as_ref(),&target,true)}else{ctx.script_workspace.close(&target,true)}.err().unwrap_or_default();self.confirm=None}
   if ui.button("Cancel").clicked(){self.confirm=None}
  });});}
  if let Some(doc)=ctx.script_workspace.docs.get_mut(&url){
   ui.horizontal(|ui|{ui.monospace(format!("{}:{}  {}",doc.line,doc.column,url));let mut line=doc.line;if ui.add(egui::DragValue::new(&mut line).range(1..=doc.text.lines().count().max(1)+1)).changed(){self.goto=Some((line,1));}});
   let running=self.debug.as_ref().is_some_and(|d|!d.stopped())&&self.debug_url==url;
   egui::ScrollArea::both().id_salt(("source-scroll",&url)).max_height(350.).show(ui,|ui|{ui.horizontal_top(|ui|{
    let lines=doc.text.matches('\n').count()+1;let gutter=(1..=lines).map(|i|format!("{i:>4}")).collect::<Vec<_>>().join("\n");
    ui.add(egui::Label::new(RichText::new(gutter).monospace().size(13.).color(Color32::GRAY)).selectable(false));
    let mut layouter=|ui:&Ui,buf:&dyn egui::TextBuffer,_width:f32|highlight(ui,buf.as_str(),f32::INFINITY);
    let mut out=ui.add_enabled_ui(!busy&&!running,|ui|egui::TextEdit::multiline(&mut doc.text).code_editor().id_salt(("script-draft",&url)).desired_width(ui.available_width().max(450.)).desired_rows(16).char_limit(sw::FILE_LIMIT).layouter(&mut layouter).show(ui)).inner;
    if let Some((line,col))=self.goto.take(){let idx=char_index(&doc.text,line,col);out.state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(idx))));out.state.store(ui.ctx(),out.response.id);out.response.request_focus();(doc.line,doc.column)=position(&doc.text,idx);}
    else if let Some(c)=out.cursor_range{(doc.line,doc.column)=position(&doc.text,c.primary.index.into());}
   });});
  }
  ui.horizontal_wrapped(|ui|{ui.label("Find");ui.text_edit_singleline(&mut self.find);ui.label("Replace");ui.text_edit_singleline(&mut self.replacement);ui.checkbox(&mut self.all,"All text assets");if ui.add_enabled(!busy,egui::Button::new("Preview replace")).clicked(){self.status=match ctx.script_workspace.replace_preview(repo.as_ref(),&self.find,&self.replacement,self.all){Ok(n)=>format!("{n} literal matches"),Err(e)=>e};}
   if ui.button("Find next").clicked(){if let Some(d)=ctx.script_workspace.docs.get(&url){if !self.find.is_empty(){let i=char_index(&d.text,d.line,d.column).saturating_add(1);let byte=d.text.char_indices().nth(i).map_or(d.text.len(),|(b,_)|b);if let Some(p)=d.text[byte..].find(&self.find).map(|p|p+byte).or_else(||d.text.find(&self.find)){self.goto=Some(position(&d.text,d.text[..p].chars().count()));}else{self.status="No match".into();}}}}
  });
  ui.horizontal(|ui|{ui.label("Rename symbol at caret");ui.text_edit_singleline(&mut self.rename);if ui.add_enabled(!busy&&!self.rename.is_empty()&&self.pending.is_none(),egui::Button::new("Preview rename")).clicked(){if let Err(e)=self.begin(ctx,true){self.status=e;}}});
  if let Some(p)=ctx.script_workspace.preview.as_ref(){ui.group(|ui|{ui.strong(format!("{} · {} files",p.label,p.edits.len()));for edit in &p.edits{ui.collapsing(format!("{} · {} changes",edit.path,edit.count),|ui|{let old=p.snapshot.files.iter().find(|f|f.path==edit.path).map_or("",|f|f.text.as_str());ui.label(format!("Before {} bytes → After {} bytes",old.len(),edit.text.len()));egui::ScrollArea::vertical().id_salt((&edit.path,"preview")).max_height(130.).show(ui,|ui|{ui.strong("Before");ui.monospace(old);ui.strong("After");ui.monospace(&edit.text);});});}});}
  ui.horizontal(|ui|{
   if ui.add_enabled(!busy&&ctx.script_workspace.preview.is_some(),egui::Button::new("Apply preview to drafts")).clicked(){
    let fresh=if ctx.script_workspace.preview.as_ref().is_some_and(|p|p.label=="Semantic rename"){self.answer.as_ref().ok_or("Rename result missing".into()).and_then(|a|Self::fresh(ctx,&a.snapshot,&a.decls))}else{Ok(())};
    self.status=match fresh.and_then(|_|ctx.script_workspace.apply_preview(repo.as_ref())){Ok(n)=>format!("{n} drafts changed; explicit Save required"),Err(e)=>e};}
   if ui.button("Cancel preview").clicked(){ctx.script_workspace.preview=None;}
   if ui.add_enabled(!busy,egui::Button::new("Undo last draft transaction")).clicked(){self.status=ctx.script_workspace.undo_preview().err().unwrap_or("Draft transaction undone".into());}
  });
  if let Some(a)=self.answer.as_ref(){
   let same=ctx.script_workspace.active.as_deref()==Some(a.url.as_str())&&ctx.script_workspace.docs.get(&a.url).is_some_and(|d|a.snapshot.files.iter().any(|f|format!("db://{}",f.path)==a.url&&f.text==d.text)&&sw::utf16_offset(&d.text,d.line,d.column)==Some(a.position));
   if !same{ui.weak("Language result describes the previous source/caret. Analyze again before using completions.");}
   let mut jump=None;let mut complete=None;
   ui.collapsing("Hover / Class & symbol help",|ui|{if let Some(h)=&a.result.hover{ui.monospace(&h.kind);ui.label(&h.documentation);}else{ui.label("No semantic hover at analyzed caret.");}});
   ui.collapsing(format!("Completion ({})",a.result.completion.len()),|ui|{egui::ScrollArea::vertical().max_height(130.).show(ui,|ui|{for c in &a.result.completion{if ui.add_enabled(same&&!busy,egui::Button::new(format!("{} · {}",c.name,c.kind))).clicked(){complete=Some(c.clone());}}});});
   ui.collapsing(format!("Diagnostics ({})",a.result.diagnostics.len()),|ui|{for d in &a.result.diagnostics{if ui.button(format!("{} TS{} {}:{} {}",d.category,d.code,d.location.line,d.location.column,d.message)).clicked(){jump=Some(d.location.clone());}}});
   for (label,entries) in [("Outline",&a.result.symbols),("Definitions",&a.result.definitions),("References",&a.result.references)]{ui.collapsing(format!("{label} ({})",entries.len()),|ui|{egui::ScrollArea::vertical().id_salt(label).max_height(150.).show(ui,|ui|{for l in entries{if ui.button(format!("{} {}:{} {}",l.path,l.line,l.column,l.label)).clicked(){jump=Some(l.clone());}}});});}
   if let Some(c)=complete{self.status=match Self::fresh(ctx,&a.snapshot,&a.decls).and_then(|_|{let d=ctx.script_workspace.docs.get_mut(&a.url).ok_or("Missing tab")?;d.text=sw::replace_span(&d.text,c.start,c.length,&c.insert)?;Ok(())}){Ok(())=>"Completion inserted".into(),Err(e)=>e};}
   if let Some(l)=jump{if let Err(e)=self.navigate(ctx,&l){self.status=e;}}
  }
  self.debug_ui(ui,ctx);ui.label(&self.status);
 }
}
