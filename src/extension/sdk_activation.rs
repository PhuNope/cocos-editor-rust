//! Host side of GD16: validated package activation, isolated contributions,
//! persisted approval and exact removal. No external executable code.
use std::rc::Rc;
use crate::{application::{EditorContext,keymap::KeyBinding,messages::MessageRouter},domain::{Value,Vec3},infrastructure::plugin_catalog::{Document,Store},presentation::workbench::Workbench};
use super::{api::{PropertyDrawer,DrawEnv,SceneDrawer,SceneDraw,SceneDrawer3d,SceneGizmo3d,GizmoLine3d},data_driven::{DataComponentEditor,DataAssetInspector,SimplePanel},registry::{ExtensionHost,ExtensionInfo,Registries,summarize},sdk::{self,Manifest,Change,Gizmo,GizmoView}};
fn preflight(m:&Manifest,reg:&Registries,router:&MessageRouter,ctx:&EditorContext)->Result<(),String>{
    m.validate()?;
    if reg.extensions.iter().any(|e|e.name==m.name){return Err("Plugin already active".into())}
    let c=&m.contributions;
    if m.panels.keys().any(|k|reg.panel(&m.panel_id(k)).is_some())||c.components.iter().any(|s|ctx.schemas.get(&s.id).is_some())||
        c.templates.iter().any(|t|ctx.templates.get(&t.id).is_some())||c.messages.keys().any(|n|router.has(n))||c.drawers.iter().any(|d|reg.drawers_by_ui.contains_key(&d.id)){
        return Err("Plugin contribution conflicts with an active owner".into())
    }
    if c.component_inspectors.keys().chain(c.gizmos.iter().map(|g|&g.component)).chain(c.build_rules.iter().map(|r|&r.component)).any(|id|(id.starts_with("sdk.")&&!m.owns(id))||(ctx.schemas.get(id).is_none()&&m.schema(id).is_none())){
        return Err("SDK component target unavailable".into())
    }
    if c.asset_inspectors.keys().chain(c.import_rules.iter().map(|r|&r.asset_type)).any(|id|ctx.asset_types.decl(id).is_none()){
        return Err("SDK asset type target unavailable".into())
    }
    let existing:Vec<_>=ctx.keymap.bindings().into_iter().map(|(_,b)|b).collect();
    let mut claimed:Vec<KeyBinding>=vec![];
    for s in &c.shortcuts{
        let b=KeyBinding{message:s.message.clone(),args:s.args.clone(),key:s.win.clone(),when:s.when.clone(),owner:m.name.clone()};
        if existing.iter().chain(&claimed).any(|e|b.clashes_with(e)){return Err(format!("Plugin shortcut conflicts: {}",s.win))}
        claimed.push(b);
    }
    Ok(())
}
fn activate(m:&Manifest,reg:&mut Registries,router:&mut MessageRouter,ctx:&mut EditorContext){
    let c=&m.contributions;
    let mut host=ExtensionHost{owner:m.name.clone(),reg,router,ctx,contributed:vec![]};
    for s in &c.components{host.register_component(s.clone())}
    for t in &c.templates{host.register_template(t.clone())}
    for (k,v) in &c.store{host.ctx.store_set(k,v.clone());}
    let shared=Rc::new(m.clone());
    for (name,actions) in &c.messages{
        let actions=actions.clone();let shared=shared.clone();
        host.on_message(name,move|ctx,_|{if let Err(e)=sdk::run_message(ctx,&shared,&actions){ctx.console.warn(e);}});
    }
    for (id,l) in &c.component_inspectors{host.register_component_editor(id,Rc::new(DataComponentEditor{layout:l.clone()}));}
    for (id,l) in &c.asset_inspectors{host.register_asset_inspector(id,Rc::new(DataAssetInspector{layout:l.clone()}));}
    for d in &c.drawers{host.register_drawer(&d.id,Rc::new(Range));}
    for g in &c.gizmos{
        match g.view{GizmoView::TwoD=>host.register_scene_drawer(&g.component,Rc::new(BoxGizmo(g.clone()))),GizmoView::ThreeD=>host.register_scene_drawer3d(&g.component,Rc::new(BoxGizmo(g.clone())))}
    }
    for (key,panel) in &m.panels{
        let id=m.panel_id(key);let widgets=Rc::new(panel.layout.clone());
        host.register_panel(&id,&panel.title,panel.dock,Rc::new(move||Box::new(SimplePanel::new(widgets.clone()))));
        host.add_menu(super::model::MenuItem{path:"Panel".into(),label:panel.title.clone(),message:"open-panel".into(),args:serde_json::json!({"panel":id}),order:180,separator:false,owner:String::new()});
    }
    for item in &c.menu{host.add_menu(item.clone());}
    for shortcut in &c.shortcuts{host.add_shortcut(shortcut.clone());}
    for rule in &c.import_rules{host.ctx.plugin_hooks.import.push((m.name.clone(),rule.clone()));host.contributed.push(("import guard".into(),rule.asset_type.clone()));}
    for rule in &c.build_rules{host.ctx.plugin_hooks.build.push((m.name.clone(),rule.clone()));host.contributed.push(("build guard".into(),rule.component.clone()));}
    for key in c.store.keys(){host.contributed.push(("session store".into(),key.clone()));}
    let items=host.contributed.clone();
    host.reg.extensions.push(ExtensionInfo{name:m.name.clone(),title:m.title.clone(),version:m.version.clone(),description:m.description.clone(),origin:"Reviewed user-local SDK v1".into(),items:items.clone(),summary:summarize(&items),..Default::default()});
    host.ctx.plugin_ui.active.insert(m.name.clone());
}
fn deactivate(owner:&str,reg:&mut Registries,router:&mut MessageRouter,ctx:&mut EditorContext,workbench:&mut Workbench){
    let ids:Vec<_>=reg.panels.iter().filter(|p|p.owner==owner).map(|p|p.id.clone()).collect();
    ctx.purge_plugin_messages(owner,&ids);workbench.unload_panels(&ids);
    reg.remove_owner(owner);router.remove_owner(owner);ctx.schemas.remove_where(|s|s.source==owner);
    ctx.templates.remove_owner(owner);ctx.keymap.remove_owner(owner);
    ctx.store.retain(|k,_|!k.starts_with(&format!("{owner}.")));
    ctx.plugin_hooks.remove(owner);ctx.plugin_ui.active.remove(owner);
}
struct Range;
impl PropertyDrawer for Range{
    fn ui(&self,ui:&mut egui::Ui,p:&crate::domain::PropertySchema,value:&mut Value,_:&DrawEnv)->bool{
        let (Some(min),Some(max))=(p.min,p.max)else{return false};
        if !min.is_finite()||!max.is_finite()||min>max{return false}
        match value{
            Value::Float(v)=>ui.add(egui::Slider::new(v,min..=max).text(p.label())).changed(),
            Value::Int(v)=>{let lo=min.ceil() as i64;let hi=max.floor() as i64;if lo>hi{return false}ui.add(egui::Slider::new(v,lo..=hi).text(p.label())).changed()},
            _=>false
        }
    }
}
struct BoxGizmo(Gizmo);
fn color(g:&Gizmo)->egui::Color32{let [r,gc,b,a]=g.color;egui::Color32::from_rgba_unmultiplied(r,gc,b,a)}
impl SceneDrawer for BoxGizmo{
    fn only_when_selected(&self)->bool{true}
    fn editor_only(&self)->bool{true}
    fn draw(&self,p:&egui::Painter,d:&SceneDraw){
        if !d.selected{return}
        let r=self.0.size/2.;let pts=[(-r,-r),(r,-r),(r,r),(-r,r)].map(|(x,y)|(d.to_screen)(d.world.apply(crate::domain::Vec2::new(x,y))));
        if pts.iter().all(|p|p.x.is_finite()&&p.y.is_finite()){
            p.add(egui::Shape::closed_line(pts.to_vec(),egui::Stroke::new(1.5,color(&self.0))));
        }
    }
}
impl SceneDrawer3d for BoxGizmo{
    fn lines(&self,d:&SceneGizmo3d)->Vec<GizmoLine3d>{
        if !d.selected{return vec![]}
        let r=self.0.size/2.;
        let p=[(-r,-r,-r),(r,-r,-r),(r,r,-r),(-r,r,-r),(-r,-r,r),(r,-r,r),(r,r,r),(-r,r,r)].map(|(x,y,z)|(d.world)(Vec3::new(x,y,z)));
        [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)].into_iter().filter_map(|(a,b)|{
            [p[a],p[b]].iter().all(|v|v.x.is_finite()&&v.y.is_finite()&&v.z.is_finite()).then(||GizmoLine3d{a:p[a],b:p[b],color:color(&self.0)})
        }).collect()
    }
}
pub(crate) struct Manager{store:Store,document:Option<Document>}
impl Manager{
    pub fn new(store:Store,reg:&mut Registries,router:&mut MessageRouter,ctx:&mut EditorContext)->Self{
        // Legacy preferences may contain old session store keys; no package
        // can inherit them before its approved activation.
        ctx.store.retain(|k,_|!k.starts_with("sdk."));
        let document=match store.load(){
            Ok(d)=>{
                ctx.plugin_ui.catalog=d.catalog.clone();ctx.plugin_ui.ready=true;
                for (id,p) in &d.catalog.packages{
                    if p.enabled{
                        match p.manifest().and_then(|m|{preflight(&m,reg,router,ctx)?;Ok(m)}){
                            Ok(m)=>activate(&m,reg,router,ctx),
                            Err(e)=>{ctx.plugin_ui.errors.insert(id.clone(),e);}
                        }
                    }
                }
                Some(d)
            }
            Err(e)=>{ctx.plugin_ui.status=e;None}
        };
        Self{store,document}
    }
    pub fn pump(&mut self,reg:&mut Registries,router:&mut MessageRouter,ctx:&mut EditorContext,workbench:&mut Workbench){
        let Some(change)=ctx.plugin_ui.pending.take()else{return};
        let result=self.change(change,reg,router,ctx,workbench);
        match result{Ok(message)=>{ctx.plugin_ui.status=message.clone();ctx.console.info(message);},Err(e)=>{ctx.plugin_ui.status=e.clone();ctx.console.warn(e);}}
    }
    fn change(&mut self,change:Change,reg:&mut Registries,router:&mut MessageRouter,ctx:&mut EditorContext,workbench:&mut Workbench)->Result<String,String>{
        if ctx.asset_identity_busy()||ctx.close_confirmation_pending()||ctx.prefab_edit_url().is_some(){return Err("Exit runtime/build/Prefab Stage before plugin changes".into())}
        let doc=self.document.as_ref().ok_or("Plugin catalog unavailable; restart after repairing it")?;
        let mut next=doc.catalog.clone();
        let (id,enable,message)=match change{
            Change::Install{mut package,expected}=>{
                let m=package.manifest()?;
                if next.packages.get(&m.name).map(|p|p.sha256.clone())!=expected{return Err("Plugin changed since review".into())}
                if let Some(old)=next.packages.get(&m.name){if old.sha256==package.sha256||old.manifest()?.version==m.version{return Err("Update needs a different version and digest".into())}}
                // Install/update is always disabled until explicit enable.
                package.enabled=false;let id=m.name.clone();next.packages.insert(id.clone(),package);
                (id,None,"Reviewed package installed disabled".to_owned())
            }
            Change::Enable{name,sha}=>{
                let p=next.packages.get_mut(&name).filter(|p|p.sha256==sha).ok_or("Reviewed package no longer matches")?;
                if ctx.plugin_ui.active.contains(&name){return Err("Plugin already active".into())}
                let m=p.manifest()?;preflight(&m,reg,router,ctx)?;p.enabled=true;
                (name,Some(m),"Plugin enabled".into())
            }
            Change::Disable{name,sha}=>{
                let p=next.packages.get_mut(&name).filter(|p|p.sha256==sha).ok_or("Plugin changed")?;p.enabled=false;
                (name,None,"Plugin disabled; scene data preserved".into())
            }
            Change::Remove{name,sha}=>{
                if next.packages.get(&name).is_none_or(|p|p.sha256!=sha){return Err("Plugin changed since removal review".into())}
                next.packages.remove(&name);(name,None,"Plugin removed; scene data preserved".into())
            }
        };
        let saved=self.store.save(doc,next)?;
        // All mutations above were detached. After checked publication, the
        // host only applies prevalidated data and owned registry removal.
        if ctx.plugin_ui.active.contains(&id){deactivate(&id,reg,router,ctx,workbench);}
        if let Some(m)=enable{activate(&m,reg,router,ctx);}
        ctx.plugin_ui.errors.remove(&id);ctx.plugin_ui.catalog=saved.catalog.clone();self.document=Some(saved);
        ctx.store_set("__messages",serde_json::to_value(router.listing()).unwrap_or_default());
        Ok(format!("{id}: {message}"))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{application::{profile::EditorProfile,asset_import::{ImportJob,ImportPreset}},domain::{asset::{AssetTypeTable,AssetTypeDecl,uuid_for_url},Value},infrastructure::{fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository},asset_import::{ImportService,ImportQueue}}};
    use std::{fs,time::{Instant,Duration}};
    const EXAMPLE:&str=include_str!("../../extensions/sdk-example/package.json");
    fn setup(root:&std::path::Path)->(EditorContext,Registries,MessageRouter,Workbench){
        fs::create_dir_all(root.join("assets")).unwrap();let paths=ProjectPaths{root:root.to_path_buf()};
        let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"texture".into(),label:"Texture".into(),extensions:vec!["png".into()],icon:String::new(),color:None}]};
        let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:types.clone(),max_entries:100}));
        ctx.asset_types=types;ctx.refresh_assets();
        (ctx,Registries::default(),MessageRouter::default(),Workbench::new(crate::infrastructure::loader::load_layout()))
    }
    #[test]
    fn gd16_live_lifecycle_scoped_undo_import_build_and_remove(){
        let root=sdk::TestRoot::create().unwrap();let project=root.0.join("project");let user=root.0.join("user");
        let (mut ctx,mut reg,mut router,mut wb)=setup(&project);
        let store=Store::for_project(&user,&project);let mut manager=Manager::new(store,&mut reg,&mut router,&mut ctx);
        // Make the import rule tiny enough to reject actual fixture bytes; build
        // guard rejects any marker. This is a reviewed explicit test manifest.
        let mut raw:serde_json::Value=serde_json::from_str(EXAMPLE).unwrap();
        raw["contributions"]["import_rules"][0]["max_bytes"]=serde_json::json!(1);
        raw["contributions"]["build_rules"][0]["maximum"]=serde_json::json!(0);
        let p=sdk::Package::review(raw.to_string()).unwrap();let id="sdk.level-tools".to_owned();let sha=p.sha256.clone();
        let change=|mgr:&mut Manager,ctx:&mut EditorContext,reg:&mut Registries,router:&mut MessageRouter,wb:&mut Workbench,ch|mgr.change(ch,reg,router,ctx,wb).unwrap();
        change(&mut manager,&mut ctx,&mut reg,&mut router,&mut wb,Change::Install{package:p,expected:None});
        assert!(!router.has("sdk.level-tools.spawn"));assert!(reg.panel(&id).is_none());
        assert!(manager.change(Change::Enable{name:id.clone(),sha:"bad".into()},&mut reg,&mut router,&mut ctx,&mut wb).is_err());
        change(&mut manager,&mut ctx,&mut reg,&mut router,&mut wb,Change::Enable{name:id.clone(),sha:sha.clone()});
        assert!(reg.panel(&id).is_some());assert!(reg.drawers_by_ui.contains_key("sdk.level-tools.range"));
        assert_eq!(reg.editors_for("sdk.level-tools.Marker").len(),1);
        assert_eq!(reg.scene_drawers["sdk.level-tools.Marker"].len(),1);assert_eq!(reg.scene_drawers3d["sdk.level-tools.Marker"].len(),1);
        assert!(ctx.keymap.bindings().iter().any(|(_,b)|b.owner==id));
        ctx.post("sdk.level-tools.spawn",serde_json::Value::Null);router.pump(&mut ctx);let node=ctx.selection.nodes()[0];
        let c=ctx.scene.node(node).unwrap().component("sdk.level-tools.Marker").unwrap().id;
        ctx.execute(Box::new(crate::application::commands::SetProperty::new(node,c,"radius",Value::Float(77.))));
        ctx.post("sdk.level-tools.reset",serde_json::Value::Null);router.pump(&mut ctx);
        assert_eq!(ctx.scene.node(node).unwrap().component_by_id(c).unwrap().get("radius"),Some(&Value::Float(32.)));
        ctx.undo();assert_eq!(ctx.scene.node(node).unwrap().component_by_id(c).unwrap().get("radius"),Some(&Value::Float(77.)));
        assert!(ctx.plugin_hooks.check_build(&ctx.scene).is_err());
        assert!(ctx.build(&Default::default()).is_none());assert!(ctx.last_build.as_ref().unwrap().as_ref().unwrap_err().contains("Plugin sdk.level-tools"));
        // Actual supported PNG import worker must reject rule before cache.
        image::RgbaImage::from_pixel(8,8,image::Rgba([3,4,5,255])).save(project.join("assets/test.png")).unwrap();
        let mut q=ImportQueue::start(ImportService::new(project.clone(),ctx.asset_types.clone()).with_plugin_hooks(ctx.plugin_hooks.clone()),vec![ImportJob{uuid:uuid_for_url("db://assets/test.png"),url:"db://assets/test.png".into(),preset:ImportPreset::Small,force:true}]).unwrap();
        let deadline=Instant::now()+Duration::from_secs(10);let mut results=vec![];
        while !q.is_finished(){results.extend(q.drain());assert!(Instant::now()<deadline);std::thread::sleep(Duration::from_millis(5));}
        results.extend(q.drain());assert_eq!(results.len(),1);assert!(results[0].result.as_ref().err().unwrap().contains("Plugin sdk.level-tools"));
        // Instantiate actual native egui dock and then remove its instance.
        ctx.ui_requests.push(crate::application::UiRequest::OpenPanel(id.clone()));wb.handle_requests(&mut ctx,&reg);assert!(wb.is_open(&id));
        let gui=egui::Context::default();
        let mut frame=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1200.,800.))),..Default::default()},|ui|wb.show(ui,&mut ctx,&reg));frame.textures_delta.clear();
        assert!(wb.has_instance(&id));
        let authored=ctx.scene.clone();let history=ctx.history.len();
        ctx.post("sdk.level-tools.spawn",serde_json::Value::Null); // stale event
        change(&mut manager,&mut ctx,&mut reg,&mut router,&mut wb,Change::Disable{name:id.clone(),sha:sha.clone()});
        router.pump(&mut ctx);assert_eq!(ctx.scene,authored);assert_eq!(ctx.history.len(),history);
        assert!(!wb.is_open(&id));assert!(!wb.has_instance(&id));assert!(reg.panel(&id).is_none());assert!(!router.has("sdk.level-tools.spawn"));
        assert!(ctx.schemas.get("sdk.level-tools.Marker").is_none());assert!(ctx.templates.get("sdk.level-tools.marker").is_none());
        assert!(!reg.drawers_by_ui.contains_key("sdk.level-tools.range"));assert!(reg.editors_for("sdk.level-tools.Marker").is_empty());assert!(reg.scene_drawers["sdk.level-tools.Marker"].is_empty());assert!(reg.scene_drawers3d["sdk.level-tools.Marker"].is_empty());
        assert!(!ctx.store.contains_key("sdk.level-tools.preview"));assert!(ctx.plugin_hooks.check_build(&ctx.scene).is_ok());assert!(ctx.plugin_hooks.check_import("texture",100).is_ok());
        assert!(!ctx.keymap.bindings().iter().any(|(_,b)|b.owner==id));
        // Re-open persisted disabled catalog; update must match old digest.
        drop(manager);
        let mut manager=Manager::new(Store::for_project(&user,&project),&mut reg,&mut router,&mut ctx);assert!(!ctx.plugin_ui.active.contains(&id));
        raw["version"]=serde_json::json!("1.1.0");let update=sdk::Package::review(raw.to_string()).unwrap();let sha2=update.sha256.clone();
        assert!(manager.change(Change::Install{package:update.clone(),expected:Some("wrong".into())},&mut reg,&mut router,&mut ctx,&mut wb).is_err());
        change(&mut manager,&mut ctx,&mut reg,&mut router,&mut wb,Change::Install{package:update,expected:Some(sha)});
        change(&mut manager,&mut ctx,&mut reg,&mut router,&mut wb,Change::Enable{name:id.clone(),sha:sha2.clone()});
        assert_eq!(ctx.scene,authored);assert!(ctx.schemas.get("sdk.level-tools.Marker").is_some());
        change(&mut manager,&mut ctx,&mut reg,&mut router,&mut wb,Change::Remove{name:id.clone(),sha:sha2});
        assert!(ctx.plugin_ui.catalog.packages.is_empty());assert_eq!(ctx.scene,authored);
        assert!(Store::for_project(&user,&project).load().unwrap().catalog.packages.is_empty());
        println!("GD16 actual native dock, scoped edit/Undo, worker guard, disable, checked update and removal passed");
    }
}
