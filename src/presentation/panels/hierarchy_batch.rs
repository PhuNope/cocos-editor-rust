//! Detached previews for hierarchy actions; no authored changes on typing.
use crate::{application::{EditorContext,hierarchy_edit::{HierarchyEditPlan,HierarchyOperation,HierarchyDestination,RenameSpec}},
    domain::NodeId,extension::api::{Panel,PanelEnv}};
use egui::{RichText,Ui};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
enum Mode{#[default] Rename,Duplicate,Reparent}

pub struct HierarchyBatchPanel {
    mode:Mode,
    rename:RenameSpec,
    copies:usize,
    first:bool,
    parent:Option<NodeId>,
    search:String,
    plan:Option<HierarchyEditPlan>,
    status:String,
}
impl Default for HierarchyBatchPanel{
    fn default()->Self{Self{mode:Mode::Rename,rename:Default::default(),copies:1,first:false,parent:None,
        search:String::new(),plan:None,status:String::new()}}
}
impl HierarchyBatchPanel{
    fn operation(&self,ctx:&EditorContext)->Result<HierarchyOperation,String>{
        Ok(match self.mode{
            Mode::Rename=>HierarchyOperation::Rename(self.rename.clone()),
            Mode::Duplicate=>HierarchyOperation::Duplicate{copies:self.copies},
            Mode::Reparent=>{
                let parent=self.parent.unwrap_or(ctx.scene.root);
                let length=ctx.scene.node(parent).ok_or("Destination disappeared")?.children.len();
                HierarchyOperation::Reparent(HierarchyDestination{parent,index:if self.first{0}else{length}})
            }
        })
    }

    fn invalidate(&mut self){
        self.plan=None;
        self.status.clear();
    }
}

impl Panel for HierarchyBatchPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        ui.heading("Batch Hierarchy Edit");
        ui.label(format!("{} selected · active stage only",ctx.selection.nodes().len()));
        if self.plan.as_ref().is_some_and(|plan|!plan.is_current(ctx)){
            self.plan=None;
            self.status="Stage, selection, graph or editor flags changed. Preview again.".into();
        }
        let mut changed=false;
        ui.horizontal_wrapped(|ui|{
            for (mode,label) in [(Mode::Rename,"Rename"),(Mode::Duplicate,"Duplicate"),(Mode::Reparent,"Reparent")]{
                changed|=ui.selectable_value(&mut self.mode,mode,label).changed();
            }
        });
        ui.separator();
        match self.mode{
            Mode::Rename=>{
                ui.label("Pattern: {name} and {n}. Numbering follows hierarchy order.");
                changed|=ui.text_edit_singleline(&mut self.rename.pattern).changed();
                ui.horizontal(|ui|{
                    ui.label("Find");changed|=ui.text_edit_singleline(&mut self.rename.find).changed();
                });
                ui.horizontal(|ui|{
                    ui.label("Replace");changed|=ui.text_edit_singleline(&mut self.rename.replace).changed();
                });
                ui.horizontal(|ui|{
                    ui.label("Start");changed|=ui.add(egui::DragValue::new(&mut self.rename.start).range(0..=999_999)).changed();
                    ui.label("Padding");changed|=ui.add(egui::DragValue::new(&mut self.rename.padding).range(1..=6)).changed();
                });
            }
            Mode::Duplicate=>{
                ui.label("Copy selected branches next to the originals. Fresh IDs and typed references are remapped per group.");
                ui.horizontal(|ui|{
                    ui.label("Copy groups");
                    changed|=ui.add(egui::DragValue::new(&mut self.copies).range(1..=10)).changed();
                });
            }
            Mode::Reparent=>{
                ui.label("Move branches in hierarchy order. Keeps local transforms; world placement can change under another parent.");
                ui.horizontal(|ui|{
                    changed|=ui.selectable_value(&mut self.first,true,"First Child").changed();
                    changed|=ui.selectable_value(&mut self.first,false,"Last Child").changed();
                });
                ui.label("Destination parent (search by name or #ID)");
                ui.text_edit_singleline(&mut self.search);
                let search=self.search.to_lowercase();
                let selected=self.parent.unwrap_or(ctx.scene.root);
                if !ctx.scene.contains(selected){
                    self.parent=None;changed=true;
                }
                let label=ctx.scene.node(selected).map(|n|format!("{} #{}",n.name,n.id.0)).unwrap_or_else(||"Scene root".into());
                ui.label(RichText::new(format!("Parent: {label}")).strong());
                egui::ScrollArea::vertical().id_salt("batch-reparent-parents").max_height(130.).show(ui,|ui|{
                    let mut count=0;
                    for id in ctx.scene.descendants(ctx.scene.root){
                        let Some(node)=ctx.scene.node(id)else{continue};
                        let row=format!("{} #{}",node.name,id.0);
                        if !row.to_lowercase().contains(&search){continue;}
                        if count>=100{ui.label("Refine search for more parents");break;}
                        count+=1;
                        let blocked=ctx.editor_node_locked(id)||ctx.selection.nodes().iter().any(|n|*n==id||ctx.scene.is_ancestor(*n,id));
                        if ui.add_enabled(!blocked,egui::Button::selectable(id==selected,row)).clicked(){
                            self.parent=Some(id);changed=true;
                        }
                    }
                });
            }
        }
        if changed{self.invalidate();}
        ui.horizontal_wrapped(|ui|{
            let preview=ui.button("Preview");
            #[cfg(test)]
            ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("hierarchy-batch-preview"),preview.rect));
            if preview.clicked(){
                self.plan=None;
                match self.operation(ctx).and_then(|op|HierarchyEditPlan::prepare(ctx,op)){
                    Ok(plan)=>{self.status=format!("{} change(s). Apply to commit one Undo step.",plan.rows().len());self.plan=Some(plan);}
                    Err(error)=>self.status=error,
                }
            }
            let apply=ui.add_enabled(self.plan.as_ref().is_some_and(|p|p.is_current(ctx)&&!p.rows().is_empty()),egui::Button::new("Apply"));
            #[cfg(test)]
            ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("hierarchy-batch-apply"),apply.rect));
            if apply.clicked()&&let Some(plan)=self.plan.take(){
                self.status=match plan.apply(ctx){Ok(count)=>format!("Applied {count} change(s). Ctrl+Z to undo."),Err(e)=>e};
            }
            if ui.button("Cancel Preview").clicked(){self.invalidate();}
        });
        if !self.status.is_empty(){ui.label(&self.status);}
        if let Some(plan)=&self.plan{
            let refs=plan.reference_stats();
            if refs.remapped+refs.retained+refs.cleared+refs.detached_prefab_links>0{
                ui.label(RichText::new(format!("References: {} remapped · {} kept · {} cleared · {} detached partial prefab links",
                    refs.remapped,refs.retained,refs.cleared,refs.detached_prefab_links)).small());
            }
            egui::ScrollArea::vertical().id_salt("hierarchy-batch-preview-rows").max_height(260.).show(ui,|ui|{
                egui::Grid::new("batch-hierarchy-changes").striped(true).show(ui,|ui|{
                    for h in ["Node","Before","After / Node","Parent"]{ui.strong(h);}ui.end_row();
                    for row in plan.rows().iter().take(256){
                        ui.label(format!("#{}",row.node.0));ui.label(&row.before);
                        ui.label(&row.after);ui.label(&row.destination);ui.end_row();
                    }
                });
                if plan.rows().len()>256{ui.label(format!("{} additional changes",plan.rows().len()-256));}
            });
        }
    }
}

#[cfg(test)]
#[test]
fn hierarchy_batch_panel_preview_apply_cancel_and_stage_staleness(){
    use crate::{application::{Selection,messages::{MessageRouter,register_builtin}},
        extension::registry::Registries,infrastructure::layout_save_fixture::LayoutSaveFixture};
    use egui::{RawInput,Rect,Pos2,Event,PointerButton,Modifiers,Id};
    let fixture=LayoutSaveFixture::new();
    let mut ctx=fixture.open();
    let original=ctx.scene.clone();
    let mut panel=HierarchyBatchPanel::default();
    let reg=Registries::default();let gui=egui::Context::default();
    let mut router=MessageRouter::default();register_builtin(&mut router);
    ctx.selection.set(Selection::Nodes(vec![NodeId(6),NodeId(4)]));
    ctx.post("rename-node",serde_json::json!({}));
    router.pump(&mut ctx);
    assert!(ctx.ui_requests.contains(&crate::application::UiRequest::OpenPanel("hierarchy-batch".into())));
    let frame=|ctx:&mut EditorContext,panel:&mut HierarchyBatchPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(900.,780.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));
        out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,panel:&mut HierarchyBatchPanel,id:&str|{
        frame(ctx,panel,vec![]);frame(ctx,panel,vec![]);
        let pos=gui.data(|d|d.get_temp::<Rect>(Id::new(id))).unwrap().center();
        frame(ctx,panel,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
        frame(ctx,panel,vec![]);
    };
    click(&mut ctx,&mut panel,"hierarchy-batch-preview");
    assert_eq!(panel.plan.as_ref().unwrap().rows().len(),2);
    assert_eq!(ctx.scene,original);
    panel.invalidate();
    assert!(panel.plan.is_none());assert_eq!(ctx.scene,original);
    click(&mut ctx,&mut panel,"hierarchy-batch-preview");
    click(&mut ctx,&mut panel,"hierarchy-batch-apply");
    assert_eq!(ctx.scene.node(NodeId(4)).unwrap().name,"Left_01");
    assert_eq!(ctx.scene.node(NodeId(6)).unwrap().name,"Center_02");
    assert_eq!(ctx.history.len(),1);
    ctx.undo();assert_eq!(ctx.scene,original);
    ctx.selection.set(Selection::Nodes(vec![NodeId(4),NodeId(6)]));
    click(&mut ctx,&mut panel,"hierarchy-batch-preview");
    assert!(panel.plan.is_some());
    ctx.set_editor_node_locked(NodeId(6),true);
    frame(&mut ctx,&mut panel,vec![]);
    assert!(panel.plan.is_none());
    assert_eq!(ctx.scene,original);
}
