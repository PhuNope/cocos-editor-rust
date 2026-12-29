//! Local draft window. Apply is the only mutation; close/Cancel is inert.
use crate::{application::{EditorContext,complex_properties::{ComplexDraft,ComplexRequest}},extension::registry::Registries};
use egui::{Id,Ui};
const EVENT:&str="inspector-complex-request";
pub(crate) fn request(ui:&Ui,request:ComplexRequest){ui.ctx().data_mut(|d|d.insert_temp(Id::new(EVENT),Some(request)));}
pub(super) fn take(ui:&Ui)->Option<ComplexRequest>{ui.ctx().data_mut(|d|d.get_temp_mut_or_default::<Option<ComplexRequest>>(Id::new(EVENT)).take())}
#[derive(Default)]
pub(super) struct ComplexDialog{draft:Option<ComplexDraft>,error:String}
impl ComplexDialog{
    pub(super) fn open(&mut self,ctx:&mut EditorContext,request:ComplexRequest){
        match ComplexDraft::capture(ctx,request){Ok(d)=>{self.draft=Some(d);self.error.clear();},Err(e)=>{self.draft=None;ctx.console.warn(e);}}
    }
    pub(super) fn ui(&mut self,ui:&Ui,ctx:&mut EditorContext,reg:&Registries){
        let Some(draft)=self.draft.as_mut()else{return};
        let mut open=true;let mut apply=false;let mut cancel=false;
        egui::Window::new("Complex property draft").id(Id::new("complex-property-draft")).open(&mut open).default_width(640.).resizable(true).show(ui.ctx(),|ui|{
            ui.strong(draft.prop.label());ui.weak("Draft only. Apply creates one undo step; Cancel changes nothing.");
            if draft.mixed{
                ui.colored_label(egui::Color32::YELLOW,"Mixed values: explicit replacement uses the edited first value. Unknown incompatible data is rejected.");
                ui.checkbox(&mut draft.replace_all,"Replace all selected values with draft");
            }
            let enabled=!draft.mixed||draft.replace_all;
            let draw=crate::extension::api::DrawEnv{assets:&ctx.assets,asset_types:&ctx.asset_types,scene:&ctx.scene,label_width:ctx.profile.theme.label_width,schemas:&ctx.schemas,reg,emphasis:false};
            egui::ScrollArea::vertical().max_height(400.).show(ui,|ui|{
                ui.add_enabled_ui(enabled,|ui|{reg.draw_property(ui,&draft.prop,&mut draft.value,&draw);});
            });
            if ui.add_enabled(enabled,egui::Button::new("Reset Draft to Default")).clicked(){draft.value=draft.prop.default_value();}
            if !self.error.is_empty(){ui.colored_label(egui::Color32::LIGHT_RED,&self.error);}
            ui.horizontal(|ui|{
                let btn=ui.add_enabled(enabled&&(draft.mixed||draft.value!=draft.original),egui::Button::new("Apply Draft"));
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("complex-apply"),btn.rect));
                apply=btn.clicked();
                let btn=ui.button("Cancel");
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("complex-cancel"),btn.rect));
                cancel=btn.clicked();
            });
        });
        if !open||cancel{self.draft=None;return}
        if apply{match draft.apply(ctx){Ok(_)=>{self.draft=None;},Err(e)=>self.error=e}}
    }
}

#[cfg(test)]
#[test]
fn complex_draft_window_cancel_and_apply_are_explicit_history_boundaries(){
    use crate::{application::{EditorContext,profile::EditorProfile},domain::{Component,ComponentId,ComponentSchema,Value,asset::AssetTypeTable},
        infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
    use egui::{Event,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let root=std::env::temp_dir().join(format!("gd5c-dialog-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(root.join("assets")).unwrap();
    let paths=ProjectPaths{root:root.clone()};let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100}));
    let s:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"test.Owner","properties":[{"name":"items","kind":"array","element_kind":"int"}]})).unwrap();ctx.schemas.register(s);
    let n=ctx.scene.create_node(ctx.scene.root,"Node",None).unwrap();let id=ComponentId(ctx.scene.alloc_id());
    let original=Value::Array(vec![Value::Int(3)]);
    ctx.scene.node_mut(n).unwrap().components.push(Component{id,type_id:"test.Owner".into(),enabled:true,props:std::collections::BTreeMap::from([("items".into(),original.clone())])});ctx.selection.select_node(n);
    let req=ComplexRequest::Component{nodes:vec![n],type_id:"test.Owner".into(),nth:0,property:"items".into()};
    let gui=egui::Context::default();let mut dialog=ComplexDialog::default();let reg=Registries::default();
    let frame=|ctx:&mut EditorContext,d:&mut ComplexDialog,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,900.))),focused:true,events,..Default::default()},|ui|d.ui(ui,ctx,&reg));out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,d:&mut ComplexDialog,key:&str|{
        for _ in 0..20{frame(ctx,d,vec![]);}
        let pos=gui.data(|d|d.get_temp::<Rect>(Id::new(key))).unwrap().center();frame(ctx,d,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,d,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
    };
    dialog.open(&mut ctx,req.clone());dialog.draft.as_mut().unwrap().value=Value::Array(vec![Value::Int(7)]);
    click(&mut ctx,&mut dialog,"complex-cancel");assert!(dialog.draft.is_none());assert!(ctx.history.is_empty());
    assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props["items"],original);
    dialog.open(&mut ctx,req);dialog.draft.as_mut().unwrap().value=Value::Array(vec![Value::Int(7)]);
    click(&mut ctx,&mut dialog,"complex-apply");assert!(dialog.draft.is_none());assert_eq!(ctx.history.len(),1);
    assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props["items"],Value::Array(vec![Value::Int(7)]));
    ctx.undo();assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props["items"],original);
    let _=std::fs::remove_dir_all(root);
}
