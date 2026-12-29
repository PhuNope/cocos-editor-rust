//! Search reusable saved scenes and prefabs, inspect dependencies, and
//! explicitly open/insert. Variant draft override actions stay in the stage.
use crate::{application::{EditorContext,context::{DependencyKind,ReusableContentReport}},
    domain::{asset::AssetInfo,prefab::OverrideRow},extension::api::{Panel,PanelEnv}};
use egui::{RichText,Ui};
use serde_json::json;

#[derive(Default)]
pub struct ReusableContentPanel{
    search:String,
    filter:u8,
    assets:Vec<AssetInfo>,
    initialized:bool,
    selected:Option<(String,String)>,
    report:Option<Result<ReusableContentReport,String>>,
    status:String,
    override_stamp:Option<(u64,u64)>,
    overrides:Option<Result<Vec<OverrideRow>,String>>,
}

impl ReusableContentPanel{
    fn refresh(&mut self,ctx:&EditorContext){
        match ctx.assets_repo().scan(){
            Ok(assets)=>{
                self.assets=assets.into_iter().filter(|a|!a.is_dir&&matches!(a.asset_type.as_str(),"scene"|"prefab")).collect();
                self.assets.sort_by(|a,b|a.url.cmp(&b.url));
                self.selected=self.selected.take().filter(|(url,uuid)|self.assets.iter().any(|a|&a.url==url&&&a.uuid==uuid));
                self.status=format!("{} reusable assets",self.assets.len());
                self.report=None;
            }
            Err(e)=>{self.status=e;self.assets.clear();self.selected=None;self.report=None;}
        }
        self.initialized=true;
    }
    fn action(ui:&mut Ui,ctx:&mut EditorContext,asset:&AssetInfo,enabled:bool,label:&str,action:&str){
        let response=ui.add_enabled(enabled,egui::Button::new(label));
        #[cfg(test)]
        ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("reusable-action",action)),response.rect));
        if response.clicked(){
            ctx.post("reusable-content-action",json!({"epoch":ctx.scene_document_epoch(),"url":asset.url,"uuid":asset.uuid,"action":action}));
        }
    }

    fn inherited(&mut self,ui:&mut Ui,ctx:&mut EditorContext){
        if !ctx.stage_is_variant(){self.override_stamp=None;self.overrides=None;return;}
        ui.separator();
        ui.heading("Variant Stage · Draft Overrides");
        let inherited=ctx.scene.nodes().filter(|node|ctx.stage_node_inherited(node.id)).count();
        ui.label(format!("{inherited} inherited nodes · {} local nodes",ctx.scene.len()-inherited));
        ui.label("Revert affects the current draft and one Undo. Save writes the variant only, not its base.");
        let stamp=(ctx.scene_document_epoch(),ctx.history.version());
        if self.override_stamp!=Some(stamp){
            self.overrides=Some(ctx.stage_override_rows());self.override_stamp=Some(stamp);
        }
        let Some(result)=&self.overrides else{return};
        match result{
            Err(error)=>{ui.colored_label(egui::Color32::LIGHT_RED,error);}
            Ok(rows)=>{
                ui.strong(format!("{} override(s)",rows.len()));
                let mut revert=None;
                egui::ScrollArea::vertical().id_salt("reusable-draft-overrides").max_height(200.).show(ui,|ui|{
                    for (i,row) in rows.iter().take(256).enumerate(){
                        ui.horizontal_wrapped(|ui|{
                            ui.label(RichText::new(&row.node).strong());
                            ui.label(&row.component);ui.label(&row.field);
                            if !row.detail.is_empty(){ui.label(RichText::new(&row.detail).weak());}
                            let b=ui.add_enabled(!ctx.editor_has_locks(),egui::Button::new("Revert Draft").small());
                            #[cfg(test)]
                            ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("reusable-revert",i)),b.rect));
                            if b.clicked(){revert=Some(row.target.clone());}
                        });
                    }
                    if rows.len()>256{ui.label("Showing first 256 overrides.");}
                });
                if let Some(target)=revert{
                    self.status=if ctx.revert_stage_override(&target){"Override reverted in draft".into()}else{"Revert rejected; inspect Console".into()};
                    self.override_stamp=None;
                }
            }
        }
    }
}

impl Panel for ReusableContentPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        if !self.initialized{self.refresh(ctx);}
        ui.heading("Reusable Content");
        ui.label("Open a saved scene, edit a prefab stage, insert an independent scene copy, or instantiate a prefab.");
        ui.horizontal_wrapped(|ui|{
            if ui.button("Refresh").clicked(){self.refresh(ctx);}
            ui.selectable_value(&mut self.filter,0,"All");
            ui.selectable_value(&mut self.filter,1,"Scenes");
            ui.selectable_value(&mut self.filter,2,"Prefabs / Variants");
        });
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search by name or path"));
        let search=self.search.to_lowercase();
        let candidates:Vec<_>=self.assets.iter().filter(|a|match self.filter{1=>a.asset_type=="scene",2=>a.asset_type=="prefab",_=>true})
            .filter(|a|a.url.to_lowercase().contains(&search)).take(200).cloned().collect();
        egui::ScrollArea::vertical().id_salt("reusable-assets").max_height(185.).show(ui,|ui|{
            for a in candidates{
                let key=(a.url.clone(),a.uuid.clone());
                let selected=self.selected.as_ref()==Some(&key);
                let row=ui.selectable_label(selected,format!("{} · {}",a.asset_type,a.url.trim_start_matches("db://assets/")));
                #[cfg(test)]
                ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("reusable-asset",a.url.as_str())),row.rect));
                if row.clicked(){self.selected=Some(key);self.report=None;}
            }
        });
        if !self.status.is_empty(){ui.label(RichText::new(&self.status).weak());}
        if let Some(asset)=self.selected.as_ref().and_then(|(url,uuid)|self.assets.iter().find(|a|&a.url==url&&&a.uuid==uuid)).cloned(){
            ui.separator();
            ui.strong(&asset.name);
            let switch=ctx.scene_document_switch_reason().is_none();
            let idle=!ctx.playing&&!ctx.runtime_reserved()&&!ctx.build_busy()&&!ctx.packages_busy();
            ui.horizontal_wrapped(|ui|{
                let b=ui.button("Inspect Dependencies");
                #[cfg(test)]
                ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("reusable-inspect"),b.rect));
                if b.clicked(){self.report=Some(ctx.reusable_content_report(&asset.url));}
                if asset.asset_type=="scene"{
                    Self::action(ui,ctx,&asset,switch,"Open Scene","open");
                    Self::action(ui,ctx,&asset,idle,"Insert Scene Copy","insert");
                }else{
                    Self::action(ui,ctx,&asset,switch,"Edit Prefab","edit");
                    Self::action(ui,ctx,&asset,idle,"Instantiate","instantiate");
                    Self::action(ui,ctx,&asset,switch,"Create Variant","variant");
                }
            });
            if let Some(report)=&self.report{
                match report{
                    Ok(report)=>{
                        ui.label(format!("{} · {} dependency edge(s)",report.kind,report.edges.len()));
                        egui::ScrollArea::vertical().id_salt("reusable-dependencies").max_height(160.).show(ui,|ui|{
                            for edge in report.edges.iter().take(200){
                                ui.label(format!("{} → {} [{}]",edge.from.trim_start_matches("db://assets/"),
                                    edge.to.trim_start_matches("db://assets/"),match edge.kind{DependencyKind::Base=>"base",DependencyKind::NestedPrefab=>"nested"}));
                            }
                        });
                    }
                    Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,e);}
                }
            }
        }
        self.inherited(ui,ctx);
    }
}

#[cfg(test)]
#[test]
fn reusable_browser_routes_saved_scene_copy_without_switch_and_remaps_refs(){
    use crate::{application::messages::{MessageRouter,register_builtin},
        domain::{Scene,Component,ComponentId,NodeId,Value},
        infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL}};
    use egui::{Event,PointerButton,RawInput,Rect,Pos2,Modifiers,Id};
    use std::collections::BTreeMap;
    let fixture=LayoutSaveFixture::new();
    let mut source=Scene::new("Reusable");
    let a=source.create_node(source.root,"A",None).unwrap();
    let b=source.create_node(source.root,"B",None).unwrap();
    let id=ComponentId(source.alloc_id());
    let source_root=source.root;
    source.node_mut(a).unwrap().components.push(Component{id,type_id:"Ref".into(),enabled:true,
        props:BTreeMap::from([("target".into(),Value::Node(Some(b))),("shell".into(),Value::Node(Some(source_root)))])});
    let bytes=serde_json::to_vec_pretty(&source).unwrap();
    let source_path=fixture.root().join("assets/scenes/reusable.scene");
    std::fs::write(&source_path,&bytes).unwrap();
    let mut ctx=fixture.open();
    let owner=ctx.active_scene_document_id();
    let before=ctx.scene.clone();
    let mut router=MessageRouter::default();register_builtin(&mut router);
    let gui=egui::Context::default();let mut panel=ReusableContentPanel::default();
    let reg=crate::extension::registry::Registries::default();
    let frame=|ctx:&mut EditorContext,panel:&mut ReusableContentPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(950.,850.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));
        out.textures_delta.clear();router.pump(ctx);
    };
    let click=|ctx:&mut EditorContext,panel:&mut ReusableContentPanel,id:Id|{
        frame(ctx,panel,vec![]);frame(ctx,panel,vec![]);
        let pos=gui.data(|d|d.get_temp::<Rect>(id)).unwrap().center();
        frame(ctx,panel,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
        frame(ctx,panel,vec![]);
    };
    const URL:&str="db://assets/scenes/reusable.scene";
    click(&mut ctx,&mut panel,Id::new(("reusable-asset",URL)));
    assert_eq!(ctx.scene,before); // Browsing doesn't insert.
    click(&mut ctx,&mut panel,Id::new("reusable-inspect"));
    assert!(panel.report.as_ref().unwrap().as_ref().unwrap().edges.is_empty());
    assert_eq!(ctx.scene,before);
    assert!(!ctx.reusable_content_action(URL,"not-the-current-uuid","insert"));
    click(&mut ctx,&mut panel,Id::new(("reusable-action","insert")));
    assert_eq!(ctx.active_scene_document_id(),owner);
    assert_eq!(ctx.scene_url.as_deref(),Some(SCENE_URL));
    let wrapper=ctx.selection.nodes()[0];
    let n=ctx.scene.node(wrapper).unwrap();
    assert_eq!(n.name,"Reusable");
    assert_ne!(n.children[0],a);
    assert_eq!(ctx.scene.node(n.children[0]).unwrap().components[0].props["target"],Value::Node(Some(n.children[1])));
    assert_eq!(ctx.scene.node(n.children[0]).unwrap().components[0].props["shell"],Value::Node(Some(wrapper)));
    assert_eq!(std::fs::read(&source_path).unwrap(),bytes);
    ctx.undo();
    assert!(!ctx.scene.contains(wrapper));
    assert_eq!(ctx.scene.node(NodeId(4)).unwrap(),before.node(NodeId(4)).unwrap());
}
