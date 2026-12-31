//! Generic schema view shared by filtered single and multi-selection Inspector.
//! Custom component UI remains available in unfiltered single view.
use super::{InspectorPanel,gesture,schema};
use crate::{application::{EditorContext,commands::{Batch,Command,NodeField,SetNodeField,SetComponentEnabled},
    inspector_properties::{PropertyQuery,component_snapshot,apply_component,EditMode,combine_axes,simple_kind,validate_value}},
    domain::{NodeId,Value,ValueKind,Vec3},domain::schema::EnumItem,extension::api::{DrawEnv,PanelEnv}};
use egui::{Ui,RichText};

fn node_value(n:&crate::domain::Node,field:&str)->Value{
    match field{"position"=>Value::Vec3(n.position),"rotation"=>Value::Vec3(n.rotation),"scale"=>Value::Vec3(n.scale),
        "active"=>Value::Bool(n.active),"layer"=>Value::Enum(n.layer),"tag"=>Value::String(n.tag.clone()),_=>Value::String(n.name.clone())}
}
fn node_field(name:&str,v:Value)->Option<NodeField>{
    match(name,v){("position",Value::Vec3(v))=>Some(NodeField::Position(v)),("rotation",Value::Vec3(v))=>Some(NodeField::Rotation(v)),
        ("scale",Value::Vec3(v))=>Some(NodeField::Scale(v)),("active",Value::Bool(v))=>Some(NodeField::Active(v)),
        ("layer",Value::Enum(v))=>Some(NodeField::Layer(v)),("tag",Value::String(v))=>Some(NodeField::Tag(v)),("name",Value::String(v))=>Some(NodeField::Name(v)),_=>None}
}
fn draw_env<'a>(ctx:&'a EditorContext,reg:&'a crate::extension::registry::Registries)->DrawEnv<'a>{
    DrawEnv{assets:&ctx.assets,asset_types:&ctx.asset_types,scene:&ctx.scene,label_width:ctx.profile.theme.label_width,schemas:&ctx.schemas,reg,emphasis:false}
}
fn mixed_label(ui:&mut Ui,mixed:bool){if mixed{ui.label(RichText::new("Mixed values · editing changes all selected targets").small().color(egui::Color32::YELLOW));}}
impl InspectorPanel{
    pub(super) fn schema_node_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv,nodes:&[NodeId]){
        let query=PropertyQuery::new(&self.property_filter);
        if env.ctx.asset_identity_busy(){ui.weak("Inspector read-only while runtime/build/package is busy.");return}
        if nodes.iter().any(|id|*id==env.ctx.scene.root&&env.ctx.prefab_edit_url().is_none()){ui.weak("Scene root cannot be edited in a batch.");return}
        ui.strong(format!("{} selected · common typed properties",nodes.len()));
        if !query.is_empty(){ui.weak("Search view: clear filter for custom inspectors and prefab-specific actions.");}
        let fields=[("name",ValueKind::String,Value::String(String::new())),("active",ValueKind::Bool,Value::Bool(true)),
            ("position",ValueKind::Vec3,Value::Vec3(Vec3::ZERO)),("rotation",ValueKind::Vec3,Value::Vec3(Vec3::ZERO)),
            ("scale",ValueKind::Vec3,Value::Vec3(Vec3::ONE)),("layer",ValueKind::Enum,Value::Enum(0)),("tag",ValueKind::String,Value::String(String::new()))];
        if fields.iter().any(|(name,kind,_)|query.matches("Node",&schema(name,*kind))){
            egui::CollapsingHeader::new("Node").id_salt("schema-node").default_open(true).open(self.fold_command).show(ui,|ui|{
                for (field,kind,default) in fields{
                    if field=="name"&&nodes.len()>1{continue}
                    let mut p=schema(field,kind);
                    if field=="layer"{p.enum_list=env.ctx.profile.project.layers.iter().map(|l|EnumItem{name:l.name.clone(),value:l.value}).collect();}
                    if !query.matches("Node",&p){continue}
                    let values:Vec<_>=nodes.iter().filter_map(|id|env.ctx.scene.node(*id).map(|n|node_value(n,field))).collect();
                    if values.len()!=nodes.len(){continue}
                    let first=values[0].clone();let mixed=values.iter().any(|v|v!=&first);mixed_label(ui,mixed);
                    let mut next=first.clone();let mut mode=EditMode::ChangedAxes;
                    let changed=if field=="tag"{
                        let mut tag=next.as_str().unwrap_or("").to_owned();
                        let old=tag.clone();
                        egui::ComboBox::from_id_salt("schema-tag").selected_text(if mixed{"Mixed".into()}else if tag.is_empty(){"Untagged".into()}else{tag.clone()}).show_ui(ui,|ui|{
                            ui.selectable_value(&mut tag,String::new(),"Untagged");
                            for t in &env.ctx.profile.project.tags{ui.selectable_value(&mut tag,t.clone(),t);}
                        });next=Value::String(tag.clone());tag!=old
                    }else{env.reg.draw_property(ui,&p,&mut next,&draw_env(env.ctx,env.reg))};
                    let mut apply=changed;
                    let mut reset_clicked=false;let mut unify_clicked=false;
                    ui.horizontal(|ui|{
                        if mixed&&ui.small_button("Use first on all").clicked(){unify_clicked=true;}
                        if field!="name"&&values.iter().any(|v|v!=&default)&&validate_value(env.ctx,&p,&default).is_ok()&&ui.small_button("Reset Default").clicked(){reset_clicked=true;}
                    });
                    if unify_clicked{next=first.clone();mode=EditMode::Replace;apply=true;}
                    if reset_clicked{next=default;mode=EditMode::Replace;apply=true;}
                    if apply&&validate_value(env.ctx,&p,&next).is_ok(){
                        let mut cmds=Vec::<Box<dyn Command>>::new();let mut any=false;
                        for (&id,old) in nodes.iter().zip(&values){
                            let value=combine_axes(&first,&next,old,mode);any|=value!=*old;
                            if let Some(f)=node_field(field,value){cmds.push(Box::new(SetNodeField::new(id,f)));}
                        }
                        if any&&cmds.len()==nodes.len(){env.ctx.execute_inspector_gesture(Box::new(Batch::new("Edit node fields",cmds)),if reset_clicked||unify_clicked{None}else{Some(gesture(("schema-node",field,nodes)))});}
                    }
                }
            });
        }
        let first=env.ctx.scene.node(nodes[0]).unwrap().components.clone();
        for (index,component) in first.iter().enumerate(){
            let nth=first[..index].iter().filter(|c|c.type_id==component.type_id).count();
            let targets:Vec<_>=nodes.iter().filter_map(|id|env.ctx.scene.node(*id).and_then(|n|n.components.iter().filter(|c|c.type_id==component.type_id).nth(nth)).map(|c|(*id,c.id,c.enabled))).collect();
            if targets.len()!=nodes.len(){continue}
            let any_managed=targets.iter().any(|(n,id,_)|env.ctx.scene.node(*n).and_then(|node|node.component_by_id(*id)).is_some_and(|c|c.props.contains_key(crate::domain::semantic::managed_authoring::SLOT)));
            if super::managed_dialog::eligible(env.ctx,&component.type_id,&component.props)||any_managed{
                ui.strong(&component.type_id);
                if ui.button("Managed Graph…").clicked(){self.managed_dialog.open(env.ctx,crate::application::managed_inspector::Request::Components(targets.iter().map(|(n,id,_)|(*n,*id)).collect()));}
            }
            if any_managed{ui.weak("Managed fields only via compatible owner graph editor.");continue}
            let Some(mut schema)=env.ctx.schemas.get(&component.type_id).cloned()else{
                if query.matches_text(&component.type_id){
                    ui.weak(format!("{} · missing schema, read-only",component.type_id));
                    if ui.small_button("Schema Diagnostics…").clicked(){
                        self.migration_dialog.open(env.ctx,crate::application::schema_migration::MigrationRequest::Component{nodes:nodes.to_vec(),type_id:component.type_id.clone(),nth});
                    }
                }continue
            };
            let matrix=env.ctx.physics_backend.as_ref().ok().and_then(Option::as_ref).and_then(|b|b.collision_matrix.as_ref());
            crate::application::physics_inspection::project_group_choices(&mut schema,&env.ctx.profile.project.physics_group_names,matrix);
            let title=format!("{} · {}",schema.label(),schema.id);
            if !query.matches_text(&title)&&!schema.properties.iter().any(|p|query.matches(&title,p)){continue}
            egui::CollapsingHeader::new(&title).id_salt(("schema-component",component.id.0)).default_open(true).open(self.fold_command).show(ui,|ui|{
                let mixed=targets.iter().any(|t|t.2!=targets[0].2);let mut enabled=targets[0].2;
                mixed_label(ui,mixed);let r=ui.checkbox(&mut enabled,"Component enabled");
                let unify=mixed&&ui.small_button("Use first enabled state").clicked();
                if r.changed()||unify{
                    let edits:Vec<Box<dyn Command>>=targets.iter().filter(|t|t.2!=enabled).map(|t|Box::new(SetComponentEnabled{node:t.0,component:t.1,enabled}) as Box<dyn Command>).collect();
                    if !edits.is_empty(){env.ctx.execute(Box::new(Batch::new("Set component enabled",edits)));}
                }
                if ui.small_button("Schema Diagnostics…").clicked(){
                    self.migration_dialog.open(env.ctx,crate::application::schema_migration::MigrationRequest::Component{nodes:nodes.to_vec(),type_id:schema.id.clone(),nth});
                }
                for p in schema.ordered_properties(){
                    if !query.matches(&title,p){continue}
                    if targets.iter().any(|(node,cid,_)|env.ctx.scene.node(*node).and_then(|n|n.component_by_id(*cid)).and_then(|c|c.props.get(&p.name)).is_some_and(|v|!crate::application::schema_migration::kind_matches(p,v))){
                        ui.colored_label(egui::Color32::YELLOW,format!("{}: stored type differs from schema. Open Schema Diagnostics.",p.label()));
                        continue;
                    }
                    ui.push_id(&p.name,|ui|{
                        if p.readonly||!simple_kind(p){
                            let mut read=p.clone();read.readonly=false;
                            if let Ok(snapshot)=component_snapshot(env.ctx,nodes,&schema,nth,&read){
                                mixed_label(ui,snapshot.mixed);
                                ui.label(format!("{} · {}",p.label(),if p.readonly{"read-only"}else{"complex draft"}));
                                if !p.readonly&&!simple_kind(p)&&ui.small_button("Edit Draft…").clicked(){
                                    super::complex_dialog::request(ui,crate::application::complex_properties::ComplexRequest::Component{nodes:nodes.to_vec(),type_id:schema.id.clone(),nth,property:p.name.clone()});
                                }
                            }
                            return;
                        }
                        let Ok(snap)=component_snapshot(env.ctx,nodes,&schema,nth,p)else{return};
                        if let Some(g)=&p.group{ui.weak(g);}
                        crate::extension::api::draw_attributes(ui,p);mixed_label(ui,snap.mixed);
                        let mut next=snap.first.clone();
                        let changed=env.reg.draw_property(ui,p,&mut next,&draw_env(env.ctx,env.reg));
                        let mut apply=changed;let mut mode=EditMode::ChangedAxes;let mut explicit=false;
                        ui.horizontal(|ui|{
                            if snap.mixed&&ui.small_button("Use first on all").clicked(){next=snap.first.clone();mode=EditMode::Replace;apply=true;explicit=true;}
                            if p.kind==ValueKind::Asset&&ui.small_button("Resource…").clicked(){
                                super::resource_dialog::request(ui,crate::application::resource_picker::ResourceRequest::Component{nodes:nodes.to_vec(),type_id:schema.id.clone(),nth,property:p.name.clone()});
                            }
                            let default=p.default_value();
                            if (snap.mixed||snap.first!=default)&&validate_value(env.ctx,p,&default).is_ok(){
                                let reset=ui.small_button("Reset Default");
                                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(format!("schema-reset-{}",p.name)),reset.rect));
                                if reset.clicked(){next=default;mode=EditMode::Replace;apply=true;explicit=true;}
                            }
                        });
                        if apply{
                            let key=(!explicit).then(||gesture(("schema-prop",component.id,&p.name,nodes)));
                            if let Err(e)=apply_component(env.ctx,&snap,p,next,mode,key){env.ctx.console.warn(e);}
                        }
                    });
                }
            });
        }
        if query.is_empty(){
            ui.menu_button("Add Component",|ui|{self.add_component_menu(ui,env.ctx,nodes);});
        }
    }
}
