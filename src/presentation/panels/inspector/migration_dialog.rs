//! Detached schema diagnostic report. Nothing changes until explicit Apply.
use crate::application::{schema_migration::{kind_label, MigrationPreview, MigrationRequest},EditorContext};
use crate::domain::Value;
use egui::{Id,Ui};
use std::collections::BTreeSet;

fn summary(value: Option<&Value>) -> String {
    let Some(value)=value else{return "<absent>".into()};
    let json=value.to_json().to_string();
    let mut text=json.chars().take(96).collect::<String>();
    if json.chars().count()>96{text.push('…');}
    format!("{} {text}",kind_label(value))
}

#[derive(Default)]
pub(super) struct MigrationDialog {
    preview: Option<MigrationPreview>,
    selected: BTreeSet<usize>,
    error: Option<String>,
    active: bool,
}

impl MigrationDialog {
    pub(super) fn open(&mut self,ctx:&EditorContext,request:MigrationRequest){
        self.selected.clear();self.active=true;
        match MigrationPreview::capture(ctx,request){
            Ok(p)=>{self.preview=Some(p);self.error=None;}
            Err(e)=>{self.preview=None;self.error=Some(e);}
        }
    }

    pub(super) fn ui(&mut self,ui:&Ui,ctx:&mut EditorContext){
        if !self.active{return;}
        let mut open=true;let mut cancel=false;let mut apply=false;
        egui::Window::new("Schema diagnostics & migration").id(Id::new("schema-migration-dialog"))
            .open(&mut open).default_width(680.).resizable(true).show(ui.ctx(),|ui|{
            if let Some(preview)=&self.preview{
                ui.strong(preview.type_id());
                ui.weak("Review authored values against current schema. Only checked safe repairs will change. Unknown or incompatible data is preserved.");
                let available=preview.rows().iter().filter(|r|r.replacement().is_some()).count();
                ui.label(format!("{} diagnostic rows · {available} safe repairs",preview.rows().len()));
                ui.horizontal(|ui|{
                    if ui.add_enabled(available>0,egui::Button::new("Select all safe repairs")).clicked(){
                        self.selected=preview.rows().iter().enumerate().filter_map(|(i,r)|r.replacement().is_some().then_some(i)).collect();
                    }
                    if ui.button("Clear selection").clicked(){self.selected.clear();}
                });
                egui::ScrollArea::vertical().max_height(390.).show(ui,|ui|{
                    for (i,row) in preview.rows().iter().enumerate(){
                        ui.push_id(i,|ui|{
                            ui.separator();ui.weak(row.owner());
                            ui.horizontal(|ui|{
                                if row.replacement().is_some(){
                                    let mut checked=self.selected.contains(&i);
                                    if ui.checkbox(&mut checked,"").changed(){
                                        if checked{self.selected.insert(i);}else{self.selected.remove(&i);}
                                    }
                                }else{ui.weak("Retain");}
                                ui.strong(row.property());
                            });
                            for message in row.messages(){ui.colored_label(egui::Color32::YELLOW,message);}
                            ui.label(format!("Before: {}",summary(row.before())));
                            if let Some(next)=row.replacement(){ui.label(format!("After: {}",summary(Some(next))));}
                        });
                    }
                });
                if preview.rows().is_empty(){ui.label("No property schema issues detected.");}
            }
            if let Some(error)=&self.error{ui.colored_label(egui::Color32::LIGHT_RED,error);}
            ui.horizontal(|ui|{
                let btn=ui.add_enabled(self.preview.is_some()&&!self.selected.is_empty(),egui::Button::new("Apply selected repairs"));
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("migration-apply"),btn.rect));
                apply=btn.clicked();
                let btn=ui.button("Cancel");
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("migration-cancel"),btn.rect));
                cancel=btn.clicked();
            });
        });
        if !open||cancel{self.active=false;self.preview=None;return;}
        if apply{
            if let Some(preview)=&self.preview{
                let selected=self.selected.iter().copied().collect::<Vec<_>>();
                match preview.apply(ctx,&selected){
                    Ok(_)=>{self.active=false;self.preview=None;self.selected.clear();}
                    Err(e)=>self.error=Some(e),
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn migration_dialog_cancel_and_apply_use_explicit_history_boundary(){
    use crate::{application::{EditorContext,profile::EditorProfile},domain::{Component,ComponentId,ComponentSchema,Value,asset::AssetTypeTable},infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
    use egui::{Event,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let root=std::env::temp_dir().join(format!("gd5d-dialog-{}",std::process::id()));
    let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(root.join("assets")).unwrap();
    let paths=ProjectPaths{root:root.clone()};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:AssetTypeTable::default(),max_entries:100}));
    let schema:ComponentSchema=serde_json::from_value(serde_json::json!({"id":"test.Owner","properties":[{"name":"count","kind":"float"}]})).unwrap();
    ctx.schemas.register(schema);
    let n=ctx.scene.create_node(ctx.scene.root,"Node",None).unwrap();let id=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(n).unwrap().components.push(Component{id,type_id:"test.Owner".into(),enabled:true,props:std::collections::BTreeMap::from([("count".into(),Value::Int(3))])});
    ctx.selection.select_node(n);
    let req=MigrationRequest::Component{nodes:vec![n],type_id:"test.Owner".into(),nth:0};
    let gui=egui::Context::default();let mut dialog=MigrationDialog::default();
    let frame=|ctx:&mut EditorContext,d:&mut MigrationDialog,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,850.))),focused:true,events,..Default::default()},|ui|d.ui(ui,ctx));out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,d:&mut MigrationDialog,key:&str|{
        for _ in 0..20{frame(ctx,d,vec![]);}
        let pos=gui.data(|d|d.get_temp::<Rect>(Id::new(key))).unwrap().center();frame(ctx,d,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,d,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
    };
    dialog.open(&ctx,req.clone());assert!(dialog.selected.is_empty());dialog.selected.insert(0);
    click(&mut ctx,&mut dialog,"migration-cancel");assert!(!dialog.active);assert!(ctx.history.is_empty());
    assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props["count"],Value::Int(3));
    dialog.open(&ctx,req);dialog.selected.insert(0);
    click(&mut ctx,&mut dialog,"migration-apply");assert!(!dialog.active);assert_eq!(ctx.history.len(),1);
    assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props["count"],Value::Float(3.));
    ctx.undo();assert_eq!(ctx.scene.node(n).unwrap().component_by_id(id).unwrap().props["count"],Value::Int(3));
    let _=std::fs::remove_dir_all(root);
}
