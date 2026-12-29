//! Signals-style single-source authoring. Editing stays in the detached draft
//! until Apply; selection/search/argument input never executes a game method.
use egui::{ComboBox,RichText,Ui};
use crate::{application::{context::EditorContext,signal_edit::SignalEdit},
    domain::{Value,NodeId,ComponentId,signals::{self,Action,Binding}},
    extension::api::{Panel,PanelEnv}};

#[derive(Default)]
pub struct SignalsPanel {
    draft:Option<SignalEdit>, search:String, status:String,
}

impl SignalsPanel {
    fn load(&mut self,ctx:&EditorContext,owner:NodeId,source:ComponentId){
        match SignalEdit::open(ctx,owner,source){
            Ok(d)=>{self.draft=Some(d);self.status.clear();},
            Err(e)=>{self.status=e;}
        }
    }
    fn add(draft:&mut SignalEdit)->Result<(),String>{
        if draft.bindings.len()>=signals::MAX_BINDINGS{return Err("Maximum 64 bindings".into())}
        let mut entropy=[0u8;16];
        getrandom::fill(&mut entropy).map_err(|_|"Unable to allocate listener identity")?;
        let id=entropy.iter().map(|b|format!("{b:02x}")).collect::<String>();
        if draft.bindings.iter().any(|b|b.id==id){return Err("Listener ID collision".into())}
        draft.bindings.push(Binding{id,enabled:false,target:None,action:Action::LabelText,arg:Action::LabelText.default_arg()});
        Ok(())
    }
    fn row(ui:&mut Ui,ctx:&EditorContext,binding:&mut Binding,search:&str){
        ui.checkbox(&mut binding.enabled,"Enabled");
        let before=binding.action;
        ComboBox::from_id_salt("method").selected_text(binding.action.label()).show_ui(ui,|ui|{
            for a in Action::ALL{ui.selectable_value(&mut binding.action,a,a.label());}
        });
        if binding.action!=before{
            binding.arg=binding.action.default_arg();
            if signals::resolve(&ctx.scene,binding).is_err(){binding.target=None;}
        }
        let class=binding.action.class();
        let text=match binding.target{
            Some(id)=>ctx.scene.node(id).map(|n|format!("{} · #{}",n.name,id.0)).unwrap_or_else(||format!("Missing #{}",id.0)),
            None=>"Select target component".into(),
        };
        ComboBox::from_id_salt("target").selected_text(text).show_ui(ui,|ui|{
            ui.selectable_value(&mut binding.target,None,"None");
            for n in ctx.scene.nodes().filter(|n|n.name.to_lowercase().contains(search)).filter(|n|{
                n.components.iter().filter(|c|c.type_id==class).count()==1
            }).take(200){
                let c=n.components.iter().find(|c|c.type_id==class).expect("unique");
                ui.selectable_value(&mut binding.target,Some(n.id),format!("{} · node #{} · {} #{}",n.name,n.id.0,c.type_id,c.id.0));
            }
        });
        ui.horizontal(|ui|{
            ui.label("Constant argument");
            match &mut binding.arg{
                Value::Bool(v)=>{ui.checkbox(v,"bool");},
                Value::String(v)=>{ui.add(egui::TextEdit::singleline(v).char_limit(1024).hint_text("string"));},
                Value::Float(v)=>{ui.add(egui::DragValue::new(v).range(1.0..=512.0).speed(1.0).suffix(" px"));},
                _=>{ui.label("Unsupported argument");},
            }
        });
        match signals::resolve(&ctx.scene,binding){
            Ok(id)=>{ui.label(RichText::new(format!("Connected to {} #{}",binding.action.class(),id.0)).weak());},
            Err(e)=>{ui.colored_label(if binding.enabled{egui::Color32::LIGHT_RED}else{egui::Color32::YELLOW},e);},
        }
    }
}
impl Panel for SignalsPanel {
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        ui.heading("Signals · Button Click");
        ui.label("Select a Button, connect typed constant methods, then Apply. No edit-mode invocation.");
        let selected=ctx.selection.nodes();
        if selected.len()==1{
            let node=selected[0];
            if let Some(n)=ctx.scene.node(node){
                let sources=n.components.iter().filter(|c|c.type_id=="cc.Button").map(|c|c.id).collect::<Vec<_>>();
                let name=n.name.clone();
                for source in sources{
                    let b=ui.add_enabled(self.draft.as_ref().is_none_or(|d|!d.changed()),egui::Button::new(format!("Load {name} · Button #{}",source.0)));
                    #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("signals-load",source.0)),b.rect));
                    if b.clicked(){self.load(ctx,node,source);}
                }
                ui.collapsing("Incoming connections (authored values)",|ui|{
                    let mut count=0usize;
                    for n in ctx.scene.nodes(){
                        for c in n.components.iter().filter(|c|c.type_id=="cc.Button"){
                            if let Ok(rows)=signals::decode(c.get(signals::PROPERTY)){
                                for b in rows.iter().filter(|b|b.target==Some(node)){
                                    count+=1;
                                    if count<=100{
                                        ui.label(format!("{} #{} · Click → {} [{}]",n.name,c.id.0,b.action.label(),if b.enabled{"enabled"}else{"disabled"}));
                                    }
                                }
                            }
                        }
                    }
                    ui.label(format!("{count} connection(s)"));
                });
            }
        }else{ui.label("Select one source node in Hierarchy.");}
        let Some(draft)=&mut self.draft else{
            if !self.status.is_empty(){ui.colored_label(egui::Color32::LIGHT_RED,&self.status);}
            return
        };
        ui.separator();
        ui.strong(format!("Source: node #{} · Button #{}",draft.owner.0,draft.source.0));
        if !draft.current(ctx){ui.colored_label(egui::Color32::LIGHT_RED,"Draft stale. Cancel and reload the current source.");}
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Filter target node names"));
        let search=self.search.to_lowercase();
        let mut remove=None;let mut move_row=None;
        egui::ScrollArea::vertical().id_salt("signals-rows").max_height(390.).show(ui,|ui|{
            let len=draft.bindings.len();
            for (index,binding) in draft.bindings.iter_mut().enumerate(){
                ui.push_id(binding.id.clone(),|ui|{
                    ui.group(|ui|{
                        ui.horizontal(|ui|{
                            ui.strong(format!("Connection {}",index+1));
                            if ui.add_enabled(index>0,egui::Button::new("↑")).clicked(){move_row=Some((index,index-1));}
                            if ui.add_enabled(index+1<len,egui::Button::new("↓")).clicked(){move_row=Some((index,index+1));}
                            if ui.small_button("Remove").clicked(){remove=Some(index);}
                        });
                        Self::row(ui,ctx,binding,&search);
                    });
                });
            }
        });
        if let Some((a,b))=move_row{draft.bindings.swap(a,b);}
        if let Some(i)=remove{draft.bindings.remove(i);}
        let add=ui.add_enabled(draft.bindings.len()<signals::MAX_BINDINGS,egui::Button::new("+ Connection"));
        #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("signals-add"),add.rect));
        if add.clicked(){if let Err(e)=Self::add(draft){self.status=e;}}
        let mut applied=false;
        let mut cancel=false;
        ui.horizontal(|ui|{
            let valid=signals::validate(&ctx.scene,&draft.bindings);
            let button=ui.add_enabled(draft.changed()&&draft.current(ctx)&&valid.is_ok(),egui::Button::new("Apply Connections"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("signals-apply"),button.rect));
            if button.clicked(){match draft.apply(ctx){
                Ok(())=>{applied=true;self.status="Connections applied · one Undo".into();},
                Err(e)=>self.status=e,
            }}
            if ui.button("Cancel / Close Draft").clicked(){cancel=true;}
            if let Err(e)=valid{ui.colored_label(egui::Color32::LIGHT_RED,e);}
        });
        if applied{
            self.draft=SignalEdit::open(ctx,draft.owner,draft.source).ok();
        }else if cancel{self.draft=None;self.status.clear();}
        if !self.status.is_empty(){ui.label(&self.status);}
    }
}

#[cfg(test)]
#[test]
fn signals_panel_pointer_load_add_apply_creates_disabled_binding_and_undo(){
    use crate::{domain::Component,infrastructure::layout_save_fixture::LayoutSaveFixture};
    use egui::{Event,Id,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let fixture=LayoutSaveFixture::new();
    let mut ctx=fixture.open();
    let owner=ctx.scene.create_node(ctx.scene.root,"SignalSource",None).unwrap();
    let source=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(owner).unwrap().components.push(Component{id:source,type_id:"cc.Button".into(),enabled:true,props:Default::default()});
    ctx.selection.select_node(owner);
    let gui=egui::Context::default();let mut panel=SignalsPanel::default();
    let reg=crate::extension::registry::Registries::default();
    let frame=|ctx:&mut EditorContext,panel:&mut SignalsPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,900.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));
        out.textures_delta.clear();
    };
    let click=|ctx:&mut EditorContext,panel:&mut SignalsPanel,id:Id|{
        frame(ctx,panel,vec![]);frame(ctx,panel,vec![]);
        let pos=gui.data(|d|d.get_temp::<Rect>(id)).unwrap().center();
        frame(ctx,panel,vec![Event::PointerMoved(pos)]);
        for pressed in [true,false]{frame(ctx,panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
        frame(ctx,panel,vec![]);
    };
    click(&mut ctx,&mut panel,Id::new(("signals-load",source.0)));
    assert!(panel.draft.is_some());
    click(&mut ctx,&mut panel,Id::new("signals-add"));
    assert_eq!(panel.draft.as_ref().unwrap().bindings.len(),1);
    assert!(ctx.scene.node(owner).unwrap().component_by_id(source).unwrap().get(signals::PROPERTY).is_none());
    click(&mut ctx,&mut panel,Id::new("signals-apply"));
    let list=signals::decode(ctx.scene.node(owner).unwrap().component_by_id(source).unwrap().get(signals::PROPERTY)).unwrap();
    assert_eq!(list.len(),1);assert!(!list[0].enabled);
    ctx.undo();
    assert!(ctx.scene.node(owner).unwrap().component_by_id(source).unwrap().get(signals::PROPERTY).is_none());
}
