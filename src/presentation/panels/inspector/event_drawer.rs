//! EV4: shared detached picker for all event values (including nested ones).
use crate::{application::EditorContext,domain::{semantic::{SemanticIndex,ExternalKind,managed_document::OwnerScope},
    signals::{serializable_event as ev,callable_catalog::{Callable,CallableCatalog},event_authoring as model}},
    presentation::panels::{hierarchy::NodeDrag,assets::AssetDrag}};
use egui::{Ui,Id};
#[derive(Clone,Debug,PartialEq,Eq)]
struct Choice{target:ev::Target,class:String,label:String,filter:String}
fn choices(ctx:&EditorContext,index:&SemanticIndex,catalog:&CallableCatalog,host:&str,scope:OwnerScope,static_only:bool)->Vec<Choice>{
    let mut out=Vec::new();
    let mut add=|kind,id:String,class:String,label:String,filter:String|{
        if !catalog.candidates(&class,kind).is_empty(){out.push(Choice{target:ev::Target{kind,id},class,label,filter});}
    };
    if static_only{
        for c in &catalog.wire().types{add(ev::TargetKind::Static,c.id.clone(),c.id.clone(),format!("Static · {}",c.name),c.id.clone());}
    }else{
        let kind=if scope==OwnerScope::Asset{ev::TargetKind::Scriptable}else{ev::TargetKind::Component};
        add(kind,"self".into(),host.into(),format!("Self · {host}"),"self".into());
        if scope==OwnerScope::Scene{
            for n in ctx.scene.nodes(){for c in &n.components{
                add(ev::TargetKind::Component,format!("component:{}",c.id.0),c.type_id.clone(),
                    format!("{} / {} · #{}",n.name,c.type_id,c.id.0),format!("node:{} component:{}",n.id.0,c.id.0));
            }}
        }
        // Scan once, and only enable exact unique UUIDs returned by the existing
        // resource identity port. Scope permits SO assets in both contexts.
        let valid=crate::application::managed_inspector::external_choices(ctx,index,ExternalKind::Scriptable,"ScriptableObject",scope)
            .into_iter().map(|(r,_)|r.id).collect::<std::collections::BTreeSet<_>>();
        if let Ok(assets)=ctx.assets_repo().scan(){for a in assets{
            if valid.contains(&a.uuid){if let Some(class)=a.sub_type.as_ref(){
                add(ev::TargetKind::Scriptable,a.uuid.clone(),class.clone(),format!("{} · {class}",a.url),a.uuid.clone());
            }}
        }}
    }
    out.sort_by(|a,b|a.label.cmp(&b.label).then(a.target.id.cmp(&b.target.id)));out
}
fn filter(ui:&mut Ui,id:Id,hint:&str)->String{
    let mut query=ui.ctx().data(|d|d.get_temp::<String>(id)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut query).hint_text(hint).char_limit(128));ui.ctx().data_mut(|d|d.insert_temp(id,query.clone()));query
}
fn signature(m:&Callable)->String{
    let name=if matches!(m.member,crate::domain::signals::callable_catalog::Member::Setter){format!("set {}",m.name)}else{m.name.clone()};
    format!("{name}({})",m.parameter_names.iter().zip(&m.method.parameters).map(|(n,p)|format!("{n}: {:?}",p.scalar_type)).collect::<Vec<_>>().join(", "))
}
fn matches(q:&str,text:&str)->bool{text.to_lowercase().contains(&q.trim().to_lowercase())}
fn picker(ui:&mut Ui,catalog:&CallableCatalog,all:&[Choice],initial:Option<&ev::Binding>)->Option<(ev::Target,Callable)>{
    let mut selected=ui.ctx().data(|d|d.get_temp::<ev::Target>(ui.id().with("selected-target")))
        .or_else(||initial.map(|r|r.target.clone()));
    let qid=ui.id().with("target-query");
    let mut query=filter(ui,qid,"Search target / node / exact ID");
    let drop=ui.add(egui::Button::new("Drop Hierarchy node / ScriptableObject here").sense(egui::Sense::click()));
    if let Some(n)=crate::presentation::dnd::released::<NodeDrag>(&drop){query=format!("node:{}",n.0.0);selected=None;}
    if let Some(a)=crate::presentation::dnd::released::<AssetDrag>(&drop){query=a.0.clone();selected=None;}
    ui.ctx().data_mut(|d|d.insert_temp(qid,query.clone()));
    let filtered=all.iter().filter(|c|if query.starts_with("node:")||query.starts_with("component:"){c.filter.split_whitespace().any(|id|id==query)}else{matches(&query,&format!("{} {} {}",c.label,c.filter,c.target.id))}).collect::<Vec<_>>();
    let current=selected.as_ref().and_then(|t|all.iter().find(|c|&c.target==t));
    egui::ComboBox::from_id_salt("exact-target").selected_text(current.map_or("Select exact target",|c|c.label.as_str())).show_ui(ui,|ui|{
        for c in filtered.iter().take(250){ui.selectable_value(&mut selected,Some(c.target.clone()),&c.label);}
        if filtered.len()>250{ui.weak("Refine filter to see remaining targets.");}
    });
    // A unique filtered target from drag or search still requires explicit
    // method selection, but is safe to preselect (no first-component guessing).
    if selected.is_none()&&filtered.len()==1{selected=Some(filtered[0].target.clone());}
    if let Some(t)=&selected{ui.ctx().data_mut(|d|d.insert_temp(ui.id().with("selected-target"),t.clone()));}
    else{ui.ctx().data_mut(|d|d.remove::<ev::Target>(ui.id().with("selected-target")));}
    let Some(target)=selected.as_ref().and_then(|t|all.iter().find(|c|&c.target==t))else{return None};
    let query=filter(ui,ui.id().with("method-query"),"Search method / class / signature");
    let mut methods=catalog.candidates(&target.class,target.target.kind);
    methods.sort_by(|a,b|a.class_name.cmp(&b.class_name).then(a.name.cmp(&b.name)).then(a.method.id.cmp(&b.method.id)));
    let mut picked=None;
    let method_response=egui::ComboBox::from_id_salt("method-picker").selected_text("Choose callable…").show_ui(ui,|ui|{
        let mut group=String::new();
        for method in methods.into_iter().filter(|m|matches(&query,&format!("{} {} {}",m.class_name,signature(m),m.method.id))).take(250){
            if group!=method.class_name{group=method.class_name.clone();ui.strong(&group);}
            let response=ui.selectable_label(false,signature(method)).on_hover_text(format!("{} · {}",method.method.id,method.file));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new(("ev4-method-row",&method.method.id)),response.rect));
            if response.clicked(){
                picked=Some((target.target.clone(),method.clone()));
            }
        }
    });
    #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("ev4-method-picker"),method_response.response.rect));
    let _=method_response; picked
}
fn arg_label(a:&ev::Argument)->String{match a{
    ev::Argument::Constant{..}=>"Constant".into(),
    ev::Argument::Event{event_parameter_id,..}=>format!("Dynamic · {event_parameter_id}"),
    ev::Argument::Converted{event_parameter_id,converter_id,..}=>format!("Convert · {event_parameter_id} → {converter_id}")
}}
fn arguments(ui:&mut Ui,catalog:&CallableCatalog,decl:&ev::Declaration,row:&mut ev::Binding){
    for arg in &mut row.arguments{
        let parameter_id=match arg{ev::Argument::Constant{parameter_id,..}|ev::Argument::Event{parameter_id,..}|ev::Argument::Converted{parameter_id,..}=>parameter_id.clone()};
        let Some((i,p))=row.method.parameters.iter().enumerate().find(|(_,p)|p.id==parameter_id)else{continue};
        ui.push_id(&p.id,|ui|{
            ui.horizontal_wrapped(|ui|{
                let name=catalog.method(&row.method.id).and_then(|m|m.parameter_names.get(i)).map_or(p.id.as_str(),String::as_str);
                ui.label(format!("{name}: {:?}",p.scalar_type));
                let options=model::argument_choices(catalog,decl,p);
                let same_source=|a:&ev::Argument,b:&ev::Argument|match (a,b){(ev::Argument::Constant{..},ev::Argument::Constant{..})=>true,_=>a==b};
                let title=options.iter().find(|(_,a)|same_source(a,arg)).map(|(title,_)|title.clone()).unwrap_or_else(||arg_label(arg));
                egui::ComboBox::from_id_salt("argument-source").selected_text(title).show_ui(ui,|ui|{
                    for (title,option) in options{if ui.selectable_label(same_source(&option,arg),title).clicked()&&!same_source(&option,arg){*arg=option;}}
                });
                if let ev::Argument::Constant{value,..}=arg{match value{
                    ev::Scalar::Boolean(v)=>{ui.checkbox(v,"Value");},
                    ev::Scalar::Number(v)=>{ui.add(egui::DragValue::new(v).speed(0.1));},
                    ev::Scalar::String(v)=>{ui.add(egui::TextEdit::singleline(v).char_limit(4096));},
                }}
            });
        });
    }
}
fn search_uses(ctx:&EditorContext,method:&str)->String{
    use crate::domain::{signals::event_usage,semantic::managed_authoring::SLOT,Value};
    let mut rows=Vec::new();let mut skipped=0;
    for n in ctx.scene.nodes(){for c in &n.components{
        if let Some(Value::String(raw))=c.props.get(SLOT){
            match event_usage::draft_usage(raw,&format!("Current document · {} / {} #{}",n.name,c.type_id,c.id.0),method){Ok(r)=>rows.extend(r),Err(_)=>skipped+=1}
        }
    }}
    if let Ok(assets)=ctx.assets_repo().scan(){
        let mut bytes=0u64;
        for a in assets.into_iter().filter(|a|!a.is_dir&&!a.editor_only&&(a.asset_type=="scene"||a.asset_type=="prefab"||a.asset_type=="scriptable")).take(4096){
            if a.size>16*1024*1024||bytes.saturating_add(a.size)>32*1024*1024{skipped+=1;continue}
            bytes=bytes.saturating_add(a.size);
            match ctx.assets_repo().read_dependency_text(&a.url,16*1024*1024).and_then(|raw|event_usage::authored_usage(&raw,&a.url,method)){
                Ok(r)=>rows.extend(r),Err(_)=>skipped+=1
            }
            if rows.len()>=10_000{skipped+=1;break}
        }
    }else{skipped+=1;}
    let mut result=format!("{} saved/current use(s); {} unreadable or bounded entries.
",rows.len(),skipped);
    for r in rows.iter().take(200){result.push_str(&format!("{} · {} · {} [{}]
",r.owner,r.field,r.listener,if r.enabled{"enabled"}else{"disabled"}));}
    if rows.len()>200{result.push_str("First 200 uses displayed.
");}
    result
}
pub(super) fn draw(ui:&mut Ui,doc:&mut ev::Document,host:&str,index:&SemanticIndex,ctx:&EditorContext,scope:OwnerScope,error:&mut Option<String>){
    let Some(catalog)=index.event_catalog()else{ui.colored_label(egui::Color32::YELLOW,"Refresh exact callable metadata.");return};
    ui.label(format!("SerializableEvent · {} listener(s)",doc.bindings.len()));
    ui.horizontal_wrapped(|ui|{ ui.monospace(&doc.declaration.event_id); if ui.small_button("Copy event ID").clicked(){ui.ctx().copy_text(doc.declaration.event_id.clone());} });
    let mut operation=None;
    let n=doc.bindings.len();
    let mut cache_instance=None;let mut cache_static=None;
    for i in 0..n{
        let mut row=doc.bindings[i].clone();
        ui.push_id(&row.listener_id.clone(),|ui|{ui.group(|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.checkbox(&mut row.enabled,"Enabled");
                let display=catalog.method(&row.method.id).map(signature).unwrap_or_else(||format!("Missing method {}",row.method.id));
                ui.strong(display);ui.weak(format!("{:?} · {}",row.target.kind,row.target.id));
                if ui.add_enabled(i>0,egui::Button::new("Up")).clicked(){operation=Some((i,0));}
                if ui.add_enabled(i+1<n,egui::Button::new("Down")).clicked(){operation=Some((i,1));}
                if ui.small_button("Remove").clicked(){operation=Some((i,2));}
            });
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("{} / {}",row.listener_id,row.method.id));
                if ui.small_button("Copy listener ID").clicked(){ui.ctx().copy_text(row.listener_id.clone());}
            });
            let usage_id=ui.id().with(("ev5-uses",&row.method.id));
            if ui.small_button("Find stored uses (current + project assets)").clicked(){
                let report=search_uses(ctx,&row.method.id);
                ui.ctx().data_mut(|d|d.insert_temp(usage_id,report));
            }
            if let Some(report)=ui.ctx().data(|d|d.get_temp::<String>(usage_id)){
                ui.collapsing("Usage report",|ui|{
                    if ui.button("Copy report").clicked(){ui.ctx().copy_text(report.clone());}
                    egui::ScrollArea::vertical().max_height(140.).show(ui,|ui|{ui.label(report);});
                });
            }
            if catalog.method(&row.method.id).is_none(){
                if let Some(alias)=catalog.repair_alias(&row.method.id){
                    ui.colored_label(egui::Color32::YELLOW,format!("Explicit alias repair available: {} · {}",alias.class_name,signature(alias)));
                    if ui.button("Repair alias (reset arguments; review before Apply)").clicked(){
                        let static_only=row.target.kind==ev::TargetKind::Static;
                        let all=if static_only{cache_static.get_or_insert_with(||choices(ctx,index,catalog,host,scope,true))}else{cache_instance.get_or_insert_with(||choices(ctx,index,catalog,host,scope,false))};
                        let compatible=all.iter().any(|c|c.target==row.target&&catalog.candidates(&c.class,c.target.kind).iter().any(|m|m.method.id==alias.method.id));
                        if compatible{match model::replacement(catalog,doc,Some(&row),row.target.clone(),alias){Ok(r)=>row=r,Err(e)=>*error=Some(e)}}
                        else{*error=Some("Alias target unavailable or incompatible; use the explicit target picker".into());}
                    }
                }
            }
            ui.collapsing("Retarget / change method (explicit)",|ui|{
                let mode_id=ui.id().with("retarget-static");
                let mut static_only=ui.ctx().data(|d|d.get_temp::<bool>(mode_id)).unwrap_or(row.target.kind==ev::TargetKind::Static);
                ui.checkbox(&mut static_only,"Static method");
                ui.ctx().data_mut(|d|d.insert_temp(mode_id,static_only));
                let all=if static_only{cache_static.get_or_insert_with(||choices(ctx,index,catalog,host,scope,true))}else{cache_instance.get_or_insert_with(||choices(ctx,index,catalog,host,scope,false))};
                if let Some((target,m))=picker(ui,catalog,all,Some(&row)){
                    match model::replacement(catalog,doc,Some(&row),target,&m){Ok(r)=>row=r,Err(e)=>*error=Some(e)}
                }
            });
            arguments(ui,catalog,&doc.declaration,&mut row);
        });});
        doc.bindings[i]=row;
    }
    if let Some((i,op))=operation{match op{0=>doc.bindings.swap(i,i-1),1=>doc.bindings.swap(i,i+1),_=>{doc.bindings.remove(i);}}}
    for static_only in [false,true]{
        ui.push_id(static_only,|ui|{
            let label=if static_only{"+ Static listener"}else{"+ Instance listener"};
            let add=ui.collapsing(label,|ui|{
                if doc.bindings.len()>=ev::MAX_BINDINGS{ui.weak("Maximum 64 listeners");return}
                let all=if static_only{cache_static.get_or_insert_with(||choices(ctx,index,catalog,host,scope,true))}else{cache_instance.get_or_insert_with(||choices(ctx,index,catalog,host,scope,false))};
                if let Some((target,m))=picker(ui,catalog,all,None){
                    match model::replacement(catalog,doc,None,target,&m){Ok(row)=>doc.bindings.push(row),Err(e)=>*error=Some(e)}
                }
            });
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new(("ev4-add",static_only)),add.header_response.rect));
            let _=add;
        });
    }
    if let Err(e)=catalog.validate_document(doc){ui.colored_label(egui::Color32::YELLOW,e);}
    ui.weak("Detached draft. Apply is one Undo; callable methods never execute in Inspector.");
}

#[cfg(test)]
#[test]
fn ev4_pointer_method_selection_and_owner_apply_undo(){
    use crate::{application::managed_inspector::{Capture,Request},domain::{Component,ComponentId,NodeId,Value,semantic::{SemanticDocument,managed_authoring::SLOT,managed_document::WireValue}},
        infrastructure::layout_save_fixture::LayoutSaveFixture};
    use serde_json::json;
    let mut metadata:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap();
    let button=model::builtin_declarations("cc.Button").unwrap();
    metadata["classes"].as_array_mut().unwrap().push(json!({"classId":"cc.Button","name":"Button","file":model::BUILTIN_SOURCE,"abstract":false,"category":"component","serializable":false,"managedEligible":false,"baseClassIds":[],"interfaces":[],"fields":button.iter().map(|(name,declaration)|json!({"name":name,"schema":{"kind":"event","declaration":declaration}})).collect::<Vec<_>>() }));
    metadata["eventArtifacts"]=json!({"catalog":{"version":1,"typescript":"5.8.3","types":[{"id":"EV4.Service","kind":"plain","file":"assets/service.ts","name":"Service","baseIds":[]}],"methods":[{"method":{"id":"ev4-test","declaringTypeId":"EV4.Service","signatureId":"test-signature","parameters":[]},"kind":"static","aliases":[],"file":"assets/service.ts","className":"Service","name":"Visit","member":"method","access":"public","exposure":"public","returnType":"void","parameterNames":[]}],"converters":[]},"overlays":[],"registry":{"file":"temp/generated/event-callables.ts","source":"// fixture"}});
    let index=SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(metadata).unwrap()).unwrap();
    let fixture=LayoutSaveFixture::new();let mut ctx=fixture.open();
    let manifest:serde_json::Value=serde_json::from_str(include_str!("../../../../data/builtin/package.json")).unwrap();
    ctx.schemas.register(serde_json::from_value(manifest["contributions"]["components"].as_array().unwrap().iter().find(|s|s["id"]=="cc.Button").unwrap().clone()).unwrap());
    let node=NodeId(4);let id=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(node).unwrap().components.push(Component{id,type_id:"cc.Button".into(),enabled:true,props:std::collections::BTreeMap::from([("interactable".into(),Value::Bool(true))])});
    let capture=Capture::begin(&ctx,Request::Components(vec![(node,id)])).unwrap();
    let mut draft=capture.draft(&index).unwrap();
    let WireValue::Event(doc)=draft.document.props.get_mut("clickEvent").unwrap()else{panic!()};
    let gui=egui::Context::default();gui.global_style_mut(|s|s.animation_time=0.0);
    let frame=|doc:&mut ev::Document,events:Vec<egui::Event>|{
        let mut output=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1200.,900.))),focused:true,events,..Default::default()},|ui|{
            let mut error=None;draw(ui,doc,"cc.Button",&index,&ctx,OwnerScope::Scene,&mut error);assert!(error.is_none(),"{error:?}");
        });output.textures_delta.clear();
    };
    let click=|doc:&mut ev::Document,id:Id|{
        let pos=gui.data(|d|d.get_temp::<egui::Rect>(id)).expect("control drawn").center();
        frame(doc,vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(doc,vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:egui::Modifiers::NONE}]);}
        frame(doc,vec![]);
    };
    frame(doc,vec![]);frame(doc,vec![]);
    click(doc,Id::new(("ev4-add",true)));
    // Collapsing animation completes in subsequent rendered frames.
    for _ in 0..20{frame(doc,vec![]);}
    click(doc,Id::new("ev4-method-picker"));
    frame(doc,vec![]);click(doc,Id::new(("ev4-method-row","ev4-test")));
    assert_eq!(doc.bindings.len(),1);
    assert!(ctx.scene.node(node).unwrap().component_by_id(id).unwrap().get(SLOT).is_none());
    let history=ctx.history.len();assert!(capture.apply(&mut ctx,&index,&draft).unwrap());assert_eq!(ctx.history.len(),history+1);
    assert!(ctx.scene.node(node).unwrap().component_by_id(id).unwrap().get(SLOT).is_some());
    ctx.undo();assert!(ctx.scene.node(node).unwrap().component_by_id(id).unwrap().get(SLOT).is_none());
}
