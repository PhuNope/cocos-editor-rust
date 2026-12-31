//! S4 native egui detached editor for exact owner-local semantic graphs.
use crate::{application::{EditorContext,build::BuildControl,managed_inspector::{self as app,Capture,Request},semantic_generation::GeneratedSemanticSnapshot},domain::semantic::{SemanticIndex,SemanticSchema as S,managed_authoring::{self as model,GraphDraft,SLOT},managed_migration,managed_document::{WireValue as W,MapEntry,RecordEntry,OwnerScope}}};
use egui::Ui;
use std::sync::mpsc::{self,Receiver,TryRecvError};

enum Outcome{Loaded(Result<GeneratedSemanticSnapshot,String>),Verified(Result<bool,String>)}
struct Pending{rx:Receiver<Outcome>,control:BuildControl}
#[derive(Default)]
pub struct ManagedDialog{
    open:bool,capture:Option<Capture>,snapshot:Option<GeneratedSemanticSnapshot>,draft:Option<GraphDraft>,pending:Option<Pending>,
    selected:Option<String>,status:String,repair:bool,raw:String
}
impl Drop for ManagedDialog{fn drop(&mut self){if let Some(p)=&self.pending{p.control.cancel();}}}
impl ManagedDialog{
    pub fn open(&mut self,ctx:&EditorContext,request:Request){
        if let Some(p)=self.pending.take(){p.control.cancel();}
        self.open=true;self.capture=None;self.snapshot=None;self.draft=None;self.selected=None;self.raw.clear();self.repair=false;
        match Capture::begin(ctx,request){Ok(c)=>{self.raw=c.raw().unwrap_or("").to_string();self.capture=Some(c);self.refresh(ctx);},Err(e)=>self.status=e}
    }
    fn refresh(&mut self,ctx:&EditorContext){
        if self.pending.is_some(){return}
        let Some(c)=&self.capture else{return};
        let Some(host)=ctx.managed_semantic_host.clone()else{self.status="Configure trusted semantic compiler in Editor launch environment".into();return};
        let c=match c.refresh_source(ctx){Ok(c)=>c,Err(e)=>{self.status=e;return}};
        let root=c.root.clone();self.capture=Some(c);let control=BuildControl::default();let worker=control.clone();let (tx,rx)=mpsc::channel();
        self.snapshot=None; // retain detached data across metadata re-generation
        match std::thread::Builder::new().name("managed-inspector-metadata".into()).spawn(move||{let _=tx.send(Outcome::Loaded(host.generate(&root,&worker)));}){
            Ok(_)=>{self.pending=Some(Pending{rx,control});self.status="Generating binding-ready semantic metadata…".into();},
            Err(e)=>self.status=e.to_string()
        }
    }
    fn apply(&mut self,ctx:&EditorContext){
        if self.pending.is_some(){return}
        let (Some(c),Some(d),Some(s))=(&self.capture,&self.draft,&self.snapshot)else{return};
        if !c.current(ctx){self.status="Owner changed; close and reopen Inspector".into();return}
        if let Err(e)=d.checked(&s.index,c.scope){self.status=e;return}
        let Some(host)=ctx.managed_semantic_host.clone()else{return};
        let root=c.root.clone();let fp=s.fingerprint.clone();let control=BuildControl::default();let worker=control.clone();let(tx,rx)=mpsc::channel();
        match std::thread::Builder::new().name("managed-inspector-verify".into()).spawn(move||{let _=tx.send(Outcome::Verified(host.verify(&root,&fp,&worker)));}){
            Ok(_)=>{self.pending=Some(Pending{rx,control});self.status="Rechecking exact semantic inputs before one Undo…".into();},Err(e)=>self.status=e.to_string()
        }
    }
    fn poll(&mut self,ctx:&mut EditorContext){
        let result=match &self.pending{Some(p)=>match p.rx.try_recv(){Ok(r)=>Some(r),Err(TryRecvError::Disconnected)=>{self.pending=None;self.status="Semantic worker stopped".into();None},Err(TryRecvError::Empty)=>None},None=>None};
        let Some(r)=result else{return};let cancelled=self.pending.take().is_some_and(|p|p.control.is_cancelled());if cancelled{self.status="Cancelled".into();return}
        match r{
            Outcome::Loaded(Ok(s))=>{
                if let Some(c)=&self.capture{if c.current(ctx){if self.draft.is_some(){self.status="Metadata refreshed · detached draft retained; review schema changes".into();}
                        else{match c.draft(&s.index){Ok(d)=>{self.draft=Some(d);self.status="Detached draft · no owner changes yet".into();},Err(e)=>{self.status=e;self.repair=true;}}}self.snapshot=Some(s);}else{self.status="Owner changed during generation; close and reopen".into();}}
            },
            Outcome::Verified(Ok(true))=>{
                if let (Some(c),Some(d),Some(s))=(&self.capture,&self.draft,&self.snapshot){match c.apply(ctx,&s.index,d){Ok(_)=>{self.open=false;self.status="Managed graph applied".into();},Err(e)=>self.status=e,}}
            },
            Outcome::Verified(Ok(false))=>{self.snapshot=None;self.status="Semantic scripts/config changed. Draft retained; refresh metadata and review.".into();},
            Outcome::Loaded(Err(e))|Outcome::Verified(Err(e))=>self.status=e,
        }
    }
    pub fn ui(&mut self,ui:&mut Ui,ctx:&mut EditorContext){
        self.poll(ctx);if !self.open{return}
        let mut opened=true;let gui=ui.ctx().clone();
        egui::Window::new("Managed Graph · SerializeReference / Record / Map").id(egui::Id::new("s4-managed-inspector")).open(&mut opened).resizable(true).default_width(680.).default_height(610.).show(&gui,|ui|{
            if let Some(c)=&self.capture{ui.strong(format!("{} · {:?}",c.host,c.scope));ui.weak(&c.source);}
            ui.label("Owner-local graph · explicit Apply (one Undo). Prefab/Variant authoring · use S6 Native export + generated runtime; legacy Game View is not supported.");
            ui.horizontal_wrapped(|ui|{
                if self.pending.is_none()&&ui.button("Refresh schema (keep draft)").clicked(){self.refresh(ctx);}
                if ui.button("Copy stored raw").clicked(){if let Some(c)=&self.capture{ui.ctx().copy_text(c.raw().unwrap_or("").to_owned());}}
                if let Some(d)=&self.draft{if ui.button("Copy draft JSON").clicked(){if let Ok(raw)=serde_json::to_string_pretty(d){ui.ctx().copy_text(raw);}}}
                ui.checkbox(&mut self.repair,"Recovery / import explicit draft");
                if let Some(p)=&self.pending{if ui.button("Cancel worker").clicked(){p.control.cancel();}}
            });
            if !self.status.is_empty(){ui.colored_label(egui::Color32::YELLOW,&self.status);}
            if self.pending.is_some(){ui.spinner();ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));return}
            if self.repair{
                if self.capture.as_ref().is_some_and(|c|c.raw().is_none())&&self.snapshot.is_some()&&ui.button("Start explicit typed replacement (keep legacy values)").clicked(){
                    if let (Some(c),Some(s))=(&self.capture,&self.snapshot){match GraphDraft::initialize(&s.index,&c.host,&c.source,c.scope,&std::collections::BTreeMap::new()){Ok(d)=>{self.draft=Some(d);self.status="Explicit replacement draft; legacy props stay unchanged for recovery".into();},Err(e)=>self.status=e}}
                }
                ui.weak("Stored bytes remain unchanged. Paste a complete owner-envelope JSON to repair a missing or invalid graph; Apply validates exact current schema.");
                ui.add(egui::TextEdit::multiline(&mut self.raw).desired_rows(5).desired_width(f32::INFINITY));
                if self.raw.len()>model::MAX_OWNER_BYTES{ui.colored_label(egui::Color32::RED,"Recovery input too large");}
                else if ui.button("Review imported draft").clicked(){if let Some(c)=&self.capture{match GraphDraft::parse_unbound(&self.raw).and_then(|d|if d.host==c.host{Ok(d)}else{Err("Imported host class differs".into())}){Ok(d)=>{self.draft=Some(d);self.status="Imported detached draft; not saved".into();},Err(e)=>self.status=e}}}
            }
            if let (Some(c),Some(s),Some(d))=(&self.capture,&self.snapshot,&mut self.draft){
                let scope=c.scope;let index=&s.index;
                if d.source!=c.source{
                    ui.colored_label(egui::Color32::YELLOW,format!("Script moved: {} → {}",d.source,c.source));
                    if ui.button("Explicitly rebind same declared class to current script").clicked(){match d.rebind_source(index,&c.source,c.scope){Ok(())=>self.status="Source rebound in detached draft; validate and Apply".into(),Err(e)=>self.status=e}}
                }
                ui.collapsing("Schema migration (detached review)",|ui|{
                    if ui.button("Add missing schema defaults (including inline)").clicked(){match managed_migration::add_missing(d,index){Ok(n)=>self.status=format!("Prepared {n} field(s); review before Apply"),Err(e)=>self.status=e}}
                    let rows=match managed_migration::review(d,index){Ok(rows)=>rows,Err(e)=>{ui.colored_label(egui::Color32::YELLOW,e);return;}};
                    ui.label(format!("{} missing/obsolete field(s)",rows.len()));
                    for i in page(ui,"migration",rows.len()){
                        let row=&rows[i];
                        ui.push_id(i,|ui|{
                            ui.label(format!("{}: {}",if row.missing{"Missing"}else{"Obsolete"},row.label()));
                            if !row.missing{
                                let candidates=managed_migration::candidates(d,index,row);
                                ui.horizontal_wrapped(|ui|{
                                    egui::ComboBox::from_id_salt("rename-obsolete").selected_text("Rename into missing field").show_ui(ui,|ui|{for new in candidates{if ui.selectable_label(false,&new).clicked(){if let Err(e)=managed_migration::resolve(d,index,row,Some(&new)){self.status=e}}}});
                                    if ui.small_button("Explicitly discard obsolete field").clicked(){if let Err(e)=managed_migration::resolve(d,index,row,None){self.status=e}}
                                });
                            }
                        });
                    }
                    ui.weak("Old bytes remain unchanged until validated Apply; Undo restores them. Unknown classes require recovery.");
                });
                ui.separator();let mut error=None;
                egui::ScrollArea::vertical().id_salt("s4-owner-fields").max_height(425.).show(ui,|ui|{
                    if let Some(host)=index.class(&d.host){
                        ui.heading("Owner fields");for f in &host.fields{
                            let Some(mut v)=d.document.props.get(&f.name).cloned()else{ui.colored_label(egui::Color32::YELLOW,format!("Missing field {} — use schema migration",f.name));continue;};
                            ui.push_id(("host",&f.name),|ui|{draw(ui,&f.name,&f.schema,&mut v,d,index,ctx,scope,&mut error,0);});
                            d.document.props.insert(f.name.clone(),v);
                        }
                    }else{ui.colored_label(egui::Color32::RED,"Host type missing; preserve/copy raw, restore script");}
                    let counts=d.ref_counts();ui.separator();ui.heading(format!("Shared object table ({})",d.document.managed_objects.len()));
                    let q=search(ui,"object-filter");let objs=d.document.managed_objects.iter().filter(|(id,o)|matches_query(&q,id,&o.type_id)).take(200).map(|(id,o)|(id.clone(),o.type_id.clone())).collect::<Vec<_>>();
                    ui.weak("Filter to locate shared object IDs or class names.");
                    egui::ComboBox::from_id_salt("s4-object-table").selected_text(self.selected.as_deref().unwrap_or("Select shared object")).show_ui(ui,|ui|{
                        for (id,class) in objs{let label=format!("{id} · {class} · {} ref(s)",counts.get(&id).copied().unwrap_or(0));ui.selectable_value(&mut self.selected,Some(id),label);}
                    });
                    if let Some(id)=self.selected.clone(){if let Some(mut object)=d.document.managed_objects.get(&id).cloned(){
                        if let Some(class)=index.class(&object.type_id){ui.strong(format!("{id} · {}",object.type_id));for f in &class.fields{
                            let Some(mut v)=object.fields.get(&f.name).cloned()else{ui.colored_label(egui::Color32::YELLOW,format!("Missing field {} — use schema migration",f.name));continue;};
                            ui.push_id((&id,&f.name),|ui|draw(ui,&f.name,&f.schema,&mut v,d,index,ctx,scope,&mut error,0));object.fields.insert(f.name.clone(),v);
                        }d.document.managed_objects.insert(id,object);}else{ui.colored_label(egui::Color32::RED,format!("Missing type {} — object preserved; restore class or explicitly clear unreachable",object.type_id));}
                    }}
                    let orphan=d.unreachable();
                    if !orphan.is_empty(){ui.colored_label(egui::Color32::YELLOW,format!("Unreachable: {}",orphan.iter().take(20).cloned().collect::<Vec<_>>().join(", ")));
                        if ui.button(format!("Explicitly remove {} unreachable object(s)",orphan.len())).clicked(){d.prune_unreachable();}}
                });
                if let Some(e)=error{self.status=e;}
                let checked=d.checked(index,scope);let valid=checked.is_ok()&&c.current(ctx)&&d.source==c.source;
                if let Err(e)=&checked{ui.colored_label(egui::Color32::YELLOW,e);}
                else if !valid{ui.colored_label(egui::Color32::YELLOW,"Owner changed; close/reopen.");}
                ui.horizontal(|ui|{
                    let button=ui.add_enabled(valid,egui::Button::new("Apply managed graph (one Undo)"));
                    #[cfg(test)] ui.ctx().data_mut(|m|m.insert_temp(egui::Id::new("s4-apply-rect"),button.rect));
                    if button.clicked(){self.apply(ctx);}
                    if ui.button("Cancel draft").clicked(){self.open=false;}
                });
            }
        });
        if !opened{self.open=false;if let Some(p)=self.pending.take(){p.control.cancel();}}
    }
}
pub fn slot_raw(props:&std::collections::BTreeMap<String,crate::domain::Value>)->Option<&str>{props.get(SLOT).and_then(crate::domain::Value::as_str)}
pub fn eligible(ctx:&EditorContext,kind:&str,props:&std::collections::BTreeMap<String,crate::domain::Value>)->bool{props.contains_key(SLOT)||ctx.schemas.get(kind).is_some_and(|s|s.source.starts_with("script:db://assets/"))}
fn nonnull(rule:&S)->S{let mut r=rule.clone();match &mut r{S::Boolean{nullable}|S::Number{nullable}|S::String{nullable}|S::Array{nullable,..}|S::ManagedReference{nullable,..}|S::ExternalReference{nullable,..}|S::Object{nullable,..}|S::Record{nullable,..}|S::Map{nullable,..}|S::Event{nullable,..}=>*nullable=false,_=>{}}r}
fn label(v:&W)->String{match v{W::Null=>"null".into(),W::Bool(b)=>b.to_string(),W::Int(n)|W::Float(n)=>n.to_string(),W::String(s)=>format!("{:?}",s.chars().take(100).collect::<String>()),W::ManagedRef(id)=>format!("↪ {id}"),W::ExternalRef(r)=>r.id.clone(),W::Object(o)=>o.type_id.clone(),W::Array(a)=>format!("Array [{}]",a.len()),W::Record(a)=>format!("Record [{}]",a.len()),W::Map(a)=>format!("Map [{}]",a.len()),W::Event(e)=>format!("Event [{}]",e.bindings.len())}}
fn matches_query(q:&str,a:&str,b:&str)->bool{q.is_empty()||a.to_lowercase().contains(q)||b.to_lowercase().contains(q)}
fn search(ui:&mut Ui,salt:&str)->String{
    let id=ui.make_persistent_id(salt);let mut query=ui.ctx().data(|m|m.get_temp::<String>(id)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut query).hint_text("Filter IDs / types").desired_width(160.).char_limit(128));
    ui.ctx().data_mut(|m|m.insert_temp(id,query.clone()));query.to_lowercase()
}
fn page(ui:&mut Ui,salt:&str,len:usize)->std::ops::Range<usize>{
    const SIZE:usize=32;
    let id=ui.make_persistent_id(("s7-page",salt));
    let pages=len.saturating_sub(1)/SIZE+1;
    let mut at=ui.ctx().data(|d|d.get_temp::<usize>(id)).unwrap_or(0).min(pages-1);
    if pages>1{ui.horizontal(|ui|{
        if ui.add_enabled(at>0,egui::Button::new("Previous")).clicked(){at-=1;}
        ui.label(format!("Page {}/{} · {} rows",at+1,pages,len));
        if ui.add_enabled(at+1<pages,egui::Button::new("Next")).clicked(){at+=1;}
    });}
    ui.ctx().data_mut(|d|d.insert_temp(id,at));at*SIZE..((at+1)*SIZE).min(len)
}
#[allow(clippy::too_many_arguments)]
fn draw(ui:&mut Ui,name:&str,rule:&S,v:&mut W,d:&mut GraphDraft,index:&SemanticIndex,ctx:&EditorContext,scope:OwnerScope,error:&mut Option<String>,depth:usize){
    if depth>16{ui.weak("Nested UI limit; copy/import exact draft JSON");return}
    ui.group(|ui|{
        ui.horizontal_wrapped(|ui|{
            ui.label(name);ui.weak(label(v));
            if model::nullable(rule)&&!matches!(v,W::Null)&&ui.small_button("Clear").clicked(){*v=W::Null;}
            if matches!(v,W::Null)&&!matches!(rule,S::ManagedReference{..}|S::ExternalReference{..})&&ui.small_button("Create value").clicked(){*v=model::draft_value(&nonnull(rule),index,0);}
        });
        match rule{
            S::ManagedReference{..}=>{
                let q=search(ui,"reference-filter");
                let candidates=rule.constraint().map(|c|index.managed_candidates(c)).unwrap_or_default();
                ui.horizontal_wrapped(|ui|{
                    egui::ComboBox::from_id_salt("reuse").selected_text("Reuse shared ID").show_ui(ui,|ui|{
                        for (id,o) in d.document.managed_objects.iter().filter(|(id,o)|model::compatible(index,&o.type_id,rule)&&matches_query(&q,id,&o.type_id)).take(200){
                            if ui.selectable_label(matches!(v,W::ManagedRef(r) if r==id),format!("{id} · {}",o.type_id)).clicked(){*v=W::ManagedRef(id.clone());}
                        }
                    });
                    ui.menu_button("Create / replace subtype",|ui|{for c in candidates.iter().filter(|c|matches_query(&q,&c.class_id,c.name.as_deref().unwrap_or(""))).take(200){if ui.button(&c.class_id).clicked(){match d.create_object(index,rule,&c.class_id){Ok(id)=>*v=W::ManagedRef(id),Err(e)=>*error=Some(e)}ui.close();}}});
                });
                if let W::ManagedRef(id)=v{ui.weak(format!("Shared link {id} · edit it once in Object table"));}
            }
            S::ExternalReference{reference_kind,class_id,..}=>{
                let q=search(ui,"external-filter");
                egui::ComboBox::from_id_salt("external").selected_text(format!("Select typed {class_id} reference")).show_ui(ui,|ui|{
                    for (r,text) in app::external_choices(ctx,index,*reference_kind,class_id,scope).into_iter().filter(|(r,text)|matches_query(&q,&r.id,text)).take(200){
                        if ui.selectable_label(matches!(v,W::ExternalRef(old) if old==&r),text).clicked(){*v=W::ExternalRef(r);}
                    }
                });
            }
            S::LiteralKeys{values}=>{
                egui::ComboBox::from_id_salt("literal").selected_text(label(v)).show_ui(ui,|ui|for k in values{let choice=model::literal(k);ui.selectable_value(v,choice.clone(),label(&choice));});
            }
            _=>match (rule,&mut *v){
                (S::Boolean{..},W::Bool(b))=>{ui.checkbox(b,"Value");},
                (S::Number{..},W::Int(n)|W::Float(n))=>{let mut val=*n;if ui.add(egui::DragValue::new(&mut val).speed(0.1)).changed(){*v=model::number(val);}},
                (S::String{..},W::String(s))=>{ui.text_edit_singleline(s);},
                (S::Event{..},W::Event(document))=>{
                    ui.label(format!("SerializableEvent · {} listener(s)",document.bindings.len()));
                    let mut operation=None;
                    let length=document.bindings.len();
                    for (i,row) in document.bindings.iter_mut().enumerate().take(64){
                        ui.push_id(&row.listener_id,|ui|{
                            ui.horizontal(|ui|{
                                ui.checkbox(&mut row.enabled,"Enabled");
                                ui.label(format!("{:?} · {}",row.target.kind,row.method.id));
                                if ui.add_enabled(i>0,egui::Button::new("Up")).clicked(){operation=Some((i,0));}
                                if ui.add_enabled(i+1<length,egui::Button::new("Down")).clicked(){operation=Some((i,1));}
                                if ui.small_button("Remove").clicked(){operation=Some((i,2));}
                            });
                            for arg in &mut row.arguments{
                                use crate::domain::signals::serializable_event::{Argument,Scalar};
                                if let Argument::Constant{parameter_id,value}=arg{ui.horizontal(|ui|{
                                    ui.label(parameter_id.as_str());
                                    match value{
                                        Scalar::Boolean(v)=>{ui.checkbox(v,"Value");},
                                        Scalar::Number(v)=>{ui.add(egui::DragValue::new(v).speed(0.1));},
                                        Scalar::String(v)=>{ui.text_edit_singleline(v);},
                                    }
                                });}
                            }
                        });
                    }
                    if let Some((i,op))=operation{match op{0=>document.bindings.swap(i,i-1),1=>document.bindings.swap(i,i+1),_=>{document.bindings.remove(i);}}}
                    ui.weak("Method and exact target picker follows EV4; changes are detached until Apply.");
                },
                (S::Array{element,..},W::Array(a))=>{
                    let mut remove=None;for i in page(ui,"array",a.len()){ui.push_id(i,|ui|{if ui.small_button("Remove item").clicked(){remove=Some(i);}draw(ui,&format!("[{i}]"),element,&mut a[i],d,index,ctx,scope,error,depth+1);});}
                    if let Some(i)=remove{a.remove(i);}if a.len()<10_000&&ui.button("Add item (end)").clicked(){a.push(model::draft_value(element,index,0));}
                },
                (S::Object{class_id,..},W::Object(o)) if &o.type_id==class_id=>{
                    if let Some(c)=index.class(class_id){for f in &c.fields{let Some(mut x)=o.fields.get(&f.name).cloned()else{ui.colored_label(egui::Color32::YELLOW,format!("Missing inline field {} — review migration",f.name));continue;};ui.push_id(&f.name,|ui|draw(ui,&f.name,&f.schema,&mut x,d,index,ctx,scope,error,depth+1));o.fields.insert(f.name.clone(),x);}}
                    else{ui.colored_label(egui::Color32::YELLOW,"Inline class missing; preserved");}
                },
                (S::Record{key,value,partial,..},W::Record(entries))=>{
                    let mut remove=None;for i in page(ui,"record",entries.len()){ui.push_id(i,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            if let S::LiteralKeys{values}=key.as_ref(){
                                egui::ComboBox::from_id_salt("record-key").selected_text(&entries[i].key).show_ui(ui,|ui|for k in values{let k=model::literal_record(k);ui.selectable_value(&mut entries[i].key,k.clone(),k);});
                            }else{ui.label("Key");ui.text_edit_singleline(&mut entries[i].key);}
                            if ui.add_enabled(*partial||!matches!(key.as_ref(),S::LiteralKeys{..}),egui::Button::new("Remove row")).clicked(){remove=Some(i);}
                        });
                        draw(ui,"Value",value,&mut entries[i].value,d,index,ctx,scope,error,depth+1);
                    });}if let Some(i)=remove{entries.remove(i);}
                    if entries.len()<10_000&&ui.button("Add record row (end)").clicked(){
                        let used=|k:&str|entries.iter().any(|e|e.key==k);
                        let next=if let S::LiteralKeys{values}=key.as_ref(){values.iter().map(model::literal_record).find(|v|!used(v))}
                            else{(0..entries.len()+1000).map(|n|if matches!(key.as_ref(),S::Number{..}){n.to_string()}else{format!("key{n}")}).find(|v|!used(v))};
                        if let Some(key)=next{entries.push(RecordEntry{key,value:model::draft_value(value,index,0)});}
                    }
                },
                (S::Map{key,value,..},W::Map(entries))=>{
                    let mut remove=None;for i in page(ui,"map",entries.len()){ui.push_id(i,|ui|{
                        if ui.small_button("Remove entry").clicked(){remove=Some(i);}
                        draw(ui,"Typed key",key,&mut entries[i].key,d,index,ctx,scope,error,depth+1);
                        draw(ui,"Value",value,&mut entries[i].value,d,index,ctx,scope,error,depth+1);
                    });}if let Some(i)=remove{entries.remove(i);}
                    if entries.len()<10_000&&ui.button("Add map entry (end)").clicked(){entries.push(MapEntry{key:model::draft_value(key,index,0),value:model::draft_value(value,index,0)});}
                },
                (_,W::Null)=>{ui.weak("Requires value before Apply");},
                _=>{ui.colored_label(egui::Color32::YELLOW,"Stored type mismatches metadata. No implicit conversion.");if ui.small_button("Explicitly replace with typed default").clicked(){*v=model::draft_value(rule,index,0);}}
            }
        }
    });
}

#[cfg(test)]
#[test]fn s4_native_managed_graph_review_apply_button_one_undo(){
    use crate::{application::{managed_inspector::{SemanticHost,tests},semantic_generation::GeneratedSemanticSnapshot},domain::NodeId,infrastructure::layout_save_fixture::LayoutSaveFixture};
    use std::path::Path;
    struct Host;
    impl SemanticHost for Host{
        fn generate(&self,_:&Path,_:&BuildControl)->Result<GeneratedSemanticSnapshot,String>{Ok(GeneratedSemanticSnapshot{index:tests::index(false),bindings_source:String::new(),fingerprint:"a".repeat(64)})}
        fn verify(&self,_:&Path,f:&str,_:&BuildControl)->Result<bool,String>{Ok(f=="a".repeat(64))}
    }
    let fixture=LayoutSaveFixture::new();let mut ctx=fixture.open();tests::setup(&mut ctx,false);let id=tests::owner(&mut ctx,NodeId(4));
    ctx.managed_semantic_host=Some(std::sync::Arc::new(Host));let mut panel=ManagedDialog::default();
    panel.open(&ctx,Request::Components(vec![(NodeId(4),id)]));
    let gui=egui::Context::default();let frame=|ctx:&mut EditorContext,panel:&mut ManagedDialog,events:Vec<egui::Event>|{
        let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1400.,1000.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,ctx));out.textures_delta.clear();
    };
    let end=std::time::Instant::now()+std::time::Duration::from_secs(5);
    while panel.pending.is_some(){frame(&mut ctx,&mut panel,vec![]);assert!(std::time::Instant::now()<end);std::thread::sleep(std::time::Duration::from_millis(10));}
    let c=panel.capture.clone().unwrap();panel.draft=Some(tests::populated(&c,&tests::index(false)));
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    let pos=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("s4-apply-rect"))).unwrap().center();
    frame(&mut ctx,&mut panel,vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);}
    let end=std::time::Instant::now()+std::time::Duration::from_secs(5);
    while panel.pending.is_some(){frame(&mut ctx,&mut panel,vec![]);assert!(std::time::Instant::now()<end);std::thread::sleep(std::time::Duration::from_millis(10));}
    assert_eq!(ctx.history.len(),1,"{}",panel.status);assert!(ctx.scene.node(NodeId(4)).unwrap().component_by_id(id).unwrap().get(SLOT).is_some());
    ctx.undo();assert!(ctx.scene.node(NodeId(4)).unwrap().component_by_id(id).unwrap().get(SLOT).is_none());
}
