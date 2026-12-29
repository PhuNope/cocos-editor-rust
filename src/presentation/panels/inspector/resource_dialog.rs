//! Inspector-owned detached Resource window. It posts no mutation until an
//! explicit action, and all commits go through the typed ResourceSlot.
use crate::{application::{EditorContext,resource_picker::{ResourceSlot,ResourceRequest,ResourceAction,candidates}},domain::asset::AssetInfo};
use egui::{Id,Ui};
const EVENT:&str="inspector-resource-request";
pub(crate) fn request(ui:&Ui,request:ResourceRequest){
    ui.ctx().data_mut(|d|d.insert_temp(Id::new(EVENT),Some(request)));
}
pub(super) fn take(ui:&Ui)->Option<ResourceRequest>{ui.ctx().data_mut(|d|d.get_temp_mut_or_default::<Option<ResourceRequest>>(Id::new(EVENT)).take())}

#[derive(Default)]
pub(super) struct ResourceDialog{
    slot:Option<ResourceSlot>,search:String,chosen:Option<(String,String)>,effect:Option<(String,String)>,
    folder:String,stem:String,class:String,message:String
}
impl ResourceDialog{
    pub(super) fn open(&mut self,ctx:&mut EditorContext,request:ResourceRequest){
        match ResourceSlot::capture(ctx,request){
            Ok(slot)=>{
                self.folder="db://assets".into();self.stem="NewResource".into();self.search.clear();
                self.class=slot.wanted.as_deref().and_then(|w|w.strip_prefix("so:")).unwrap_or_default().into();
                self.chosen=slot.first.as_deref().and_then(|id|ctx.assets.iter().find(|a|a.uuid==id)).map(|a|(a.uuid.clone(),a.url.clone()));
                self.effect=None;self.message.clear();self.slot=Some(slot);
            }
            Err(e)=>{ctx.console.warn(e.clone());self.slot=None;self.message=e;}
        }
    }
    pub(super) fn ui(&mut self,ui:&Ui,ctx:&mut EditorContext){
        let Some(slot)=self.slot.clone()else{return};
        let mut open=true;
        let mut action=None;let mut refresh=false;
        egui::Window::new("Typed Resource Picker").id(Id::new("typed-resource-picker")).open(&mut open).resizable(true).default_width(620.0).show(ui.ctx(),|ui|{
            ui.strong(format!("Expected: {}",slot.wanted.as_deref().unwrap_or("Any resource")));
            if slot.mixed{ui.weak("Mixed references. Apply assigns the selected resource to all common targets.");}
            if let Some(id)=&slot.first{
                match ctx.assets.iter().find(|a|a.uuid==*id&&a.matches(slot.wanted.as_deref())&&!a.editor_only){
                    Some(a)=>{ui.label(format!("Current: {}",a.url));ui.weak(id);},
                    None=>{ui.colored_label(egui::Color32::YELLOW,format!("Missing/incompatible UUID: {id}"));ui.weak("Select an explicit replacement. No name-based automatic repair.");}
                }
            }else{ui.weak("Current: None");}
            ui.horizontal(|ui|{
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Name / path / UUID / t:type").desired_width(360.0));
                if ui.button("Refresh candidates").clicked(){refresh=true;}
            });
            let choices=candidates(&ctx.assets,slot.wanted.as_deref(),&self.search);
            egui::ScrollArea::vertical().id_salt("resource-matches").max_height(220.).show(ui,|ui|{
                for a in choices.iter().take(500){
                    let selected=self.chosen.as_ref().is_some_and(|(id,url)|id==&a.uuid&&url==&a.url);
                    let row=ui.selectable_label(selected,format!("{} · {}",a.asset_type,a.url));
                    #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new(format!("resource-pick-{}",a.uuid)),row.rect));
                    if row.clicked(){self.chosen=Some((a.uuid.clone(),a.url.clone()));}
                    ui.weak(&a.uuid);
                }
                if choices.len()>500{ui.weak("Refine search to see remaining matches.");}
                if choices.is_empty(){ui.weak("No compatible resource matches.");}
            });
            let chosen=self.chosen.as_ref().and_then(|(id,url)|ctx.assets.iter().find(|a|a.uuid==*id&&a.url==*url));
            ui.horizontal_wrapped(|ui|{
                let assign=ui.add_enabled(chosen.is_some(),egui::Button::new("Assign / Repair"));
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("resource-assign"),assign.rect));
                if assign.clicked(){let (uuid,url)=self.chosen.clone().unwrap();action=Some(ResourceAction::Assign{uuid,url});}
                if ui.button("Clear Reference").clicked(){action=Some(ResourceAction::Clear);}
                if let Some(a)=chosen&&ui.button("Locate").clicked(){crate::presentation::ping::ping_asset(ui.ctx(),&a.url);}
            });
            ui.separator();
            ui.strong("Create / Duplicate / Make Unique");
            ui.weak("New files are retained when reference changes are undone. Dependencies stay shared; no deep copy.");
            egui::ComboBox::from_id_salt("resource-folder").selected_text(&self.folder).show_ui(ui,|ui|{
                for a in ctx.assets.iter().filter(|a|a.is_dir&&!a.editor_only).take(500){ui.selectable_value(&mut self.folder,a.url.clone(),&a.url);}
            });
            ui.add(egui::TextEdit::singleline(&mut self.stem).hint_text("New file name (without extension)"));
            let wanted=slot.wanted.as_deref();
            if wanted.is_none()||wanted==Some("scriptable")||wanted.is_some_and(|w|w.starts_with("so:")){
                let classes:Vec<_>=ctx.schemas.scriptables().filter(|s|wanted.is_none_or(|w|w=="scriptable"||w==format!("so:{}",s.id))).map(|s|s.id.clone()).collect();
                egui::ComboBox::from_id_salt("resource-scriptable-class").selected_text(if self.class.is_empty(){"ScriptableObject class"}else{&self.class}).show_ui(ui,|ui|{
                    for c in &classes{ui.selectable_value(&mut self.class,c.clone(),c);}
                });
                if ui.add_enabled(classes.contains(&self.class),egui::Button::new("Create Data & Assign")).clicked(){action=Some(ResourceAction::CreateScriptable{folder:self.folder.clone(),stem:self.stem.clone(),class:self.class.clone()});}
            }
            if wanted.is_none()||wanted==Some("material"){
                egui::ComboBox::from_id_salt("resource-effect").selected_text(self.effect.as_ref().map_or("Choose Effect",|(_,url)|url.as_str())).show_ui(ui,|ui|{
                    for a in candidates(&ctx.assets,Some("effect"),"").iter().take(500){ui.selectable_value(&mut self.effect,Some((a.uuid.clone(),a.url.clone())),&a.url);}
                });
                if ui.add_enabled(self.effect.is_some(),egui::Button::new("Create Material & Assign")).clicked(){let(effect_uuid,effect_url)=self.effect.clone().unwrap();action=Some(ResourceAction::CreateMaterial{folder:self.folder.clone(),stem:self.stem.clone(),effect_uuid,effect_url});}
            }
            if matches!(&slot.request,ResourceRequest::CameraRenderer{..})&&ui.button("Create Renderer from inline stack & Assign").clicked(){action=Some(ResourceAction::CreateRenderer{folder:self.folder.clone(),stem:self.stem.clone()});}
            if ui.add_enabled(chosen.is_some_and(copy_supported),egui::Button::new("Duplicate selected resource & Assign")).clicked(){
                let(uuid,url)=self.chosen.clone().unwrap();action=Some(ResourceAction::Duplicate{uuid,url,folder:self.folder.clone(),stem:self.stem.clone()});
            }
            let unique=!slot.mixed&&!matches!(&slot.request,ResourceRequest::Component{nodes,..} if nodes.len()!=1)&&slot.first.as_ref().and_then(|id|ctx.assets.iter().find(|a|a.uuid==*id)).is_some_and(copy_supported);
            if ui.add_enabled(unique,egui::Button::new("Make current unique & Assign")).clicked(){action=Some(ResourceAction::MakeUnique{folder:self.folder.clone(),stem:self.stem.clone()});}
            if !self.message.is_empty(){ui.colored_label(egui::Color32::YELLOW,&self.message);}
        });
        if refresh{ctx.refresh_assets();}
        if let Some(action)=action{
            match slot.apply(ctx,action){
                Ok(result)=>{if let Some(url)=result.created{ctx.console.info(format!("Created {url}; Undo restores the reference, not the file."));}self.slot=None;return;}
                Err(e)=>self.message=e
            }
        }
        if !open{self.slot=None;}
    }
}
fn copy_supported(a:&AssetInfo)->bool{
    let ext=a.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!((a.asset_type.as_str(),ext.as_str()),("scriptable","asset")|("material","mtl")|("renderer","renderer")|("model","mesh")|("texture","png"|"jpg"|"jpeg")|("audio","wav"))
}
#[cfg(test)]
#[test]
fn resource_dialog_pointer_repairs_only_explicit_typed_candidate(){
    use crate::{application::{EditorContext,profile::EditorProfile},domain::{ComponentSchema,Component,ComponentId,Value,asset::{AssetTypeTable,AssetTypeDecl}},
        infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
    use egui::{Event,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let root=std::env::temp_dir().join(format!("gd5b-dialog-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("assets/A.png"),b"texture").unwrap();
    let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"texture".into(),label:"Texture".into(),extensions:vec!["png".into()],icon:String::new(),color:None}]};
    let paths=ProjectPaths{root:root.clone()};let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types,max_entries:100}));ctx.refresh_assets();
    let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"game.Test","properties":[{"name":"source","kind":"asset","asset_type":"texture"}]})).unwrap();ctx.schemas.register(schema);
    let n=ctx.scene.create_node(ctx.scene.root,"Node",None).unwrap();let cid=ComponentId(ctx.scene.alloc_id());let old="missing".to_owned();
    ctx.scene.node_mut(n).unwrap().components.push(Component{id:cid,type_id:"game.Test".into(),enabled:true,props:std::collections::BTreeMap::from([("source".into(),Value::Asset(Some(old.clone())))])});ctx.selection.select_node(n);
    let target=ctx.asset("db://assets/A.png").unwrap().uuid.clone();
    let gui=egui::Context::default();let mut dialog=ResourceDialog::default();dialog.open(&mut ctx,ResourceRequest::Component{nodes:vec![n],type_id:"game.Test".into(),nth:0,property:"source".into()});
    let frame=|ctx:&mut EditorContext,d:&mut ResourceDialog,events:Vec<Event>|{
        let mut output=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,900.))),focused:true,events,..Default::default()},|ui|d.ui(ui,ctx));output.textures_delta.clear();
    };
    for _ in 0..20{frame(&mut ctx,&mut dialog,vec![]);}
    let click=|ctx:&mut EditorContext,d:&mut ResourceDialog,id:Id|{
        let pos=gui.data(|d|d.get_temp::<Rect>(id)).unwrap().center();frame(ctx,d,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,d,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
        frame(ctx,d,vec![]);
    };
    click(&mut ctx,&mut dialog,Id::new(format!("resource-pick-{target}")));
    assert!(ctx.history.is_empty());
    click(&mut ctx,&mut dialog,Id::new("resource-assign"));
    assert_eq!(ctx.scene.node(n).unwrap().component_by_id(cid).unwrap().props["source"],Value::Asset(Some(target)));
    assert_eq!(ctx.history.len(),1);ctx.undo();assert_eq!(ctx.scene.node(n).unwrap().component_by_id(cid).unwrap().props["source"],Value::Asset(Some(old)));
    let _=std::fs::remove_dir_all(root);
}
