//! Real Scene 3D V2 capture consumer. Navigation is an absolute, bounded
//! Editor-camera pose; never routes Game input or rebuilds the snapshot.
use egui::{Color32,Rect,Ui,PointerButton,Sense,Key,pos2,Pos2,Stroke};
use crate::{application::{UiRequest,scene3d::{Projection,Stamp},scene_navigation::{Axis,Navigation},managed_game_lifecycle::{GameRuntimePhase,GameSessionId}},domain::{Vec3,NodeId},extension::api::{Panel,PanelEnv}};
use crate::application::scene3d_edit::{self as edit,Tool,Space,Transform,Viewport,Affine3};
struct Texture{session:GameSessionId,pixels:std::sync::Weak<Vec<u8>>,handle:egui::TextureHandle}
use super::{assets::AssetDrag,scene3d_gizmos::{self as gizmos,Mode as GizmoMode},scene3d_placement as placement};
pub struct Scene3dPanel{texture:Option<Texture>,blocked_until_release:bool,tool:Tool,space:Space,snap:bool,drag:Option<Drag>,pick_press:Option<PickPress>,
    outline:bool,gizmos:GizmoMode,material:Option<String>,ground_only:bool,placement:Option<placement::Source>}
impl Default for Scene3dPanel{
    fn default()->Self{Self{texture:None,blocked_until_release:false,tool:Tool::default(),space:Space::default(),snap:false,drag:None,pick_press:None,outline:true,gizmos:GizmoMode::default(),material:None,ground_only:false,placement:None}}
}
#[derive(Clone,Copy)]
struct PickPress{session:u64,revision:u64,rect:Rect,view:Viewport,ctrl:bool,origin:Pos2}
#[derive(Clone,Copy)]
struct Drag{
    id:NodeId,session:u64,view:Viewport,rect:Rect,tool:Tool,space:Space,axis:usize,
    start:Transform,next:Transform,parent:Affine3,origin:Pos2,tangent:egui::Vec2,units:f64,snap:bool,
}
#[derive(Clone,Copy)]
struct Segment{axis:usize,a:Pos2,b:Pos2,units:f64}
fn screen(view:Viewport,rect:Rect,p:Vec3)->Option<Pos2>{
    let [x,y]=view.project(p)?;
    let point=pos2(rect.left()+rect.width()*x as f32,rect.top()+rect.height()*y as f32);
    (point.x.is_finite()&&point.y.is_finite()).then_some(point)
}
fn world_line(painter:&egui::Painter,view:Viewport,rect:Rect,[a,b]:[Vec3;2],stroke:Stroke){
    if let Some([a,b])=edit::project_segment(view,a,b){
        let p=|x:[f64;2]|pos2(rect.left()+rect.width()*x[0] as f32,rect.top()+rect.height()*x[1] as f32);
        painter.line_segment([p(a),p(b)],stroke);
    }
}
fn normalized(rect:Rect,p:Pos2)->Option<[f64;2]>{
    if !rect.is_positive()||!rect.contains(p){return None}
    Some([f64::from((p.x-rect.left())/rect.width()),f64::from((p.y-rect.top())/rect.height())])
}
fn color(i:usize)->Color32{[Color32::from_rgb(244,90,90),Color32::from_rgb(103,222,117),Color32::from_rgb(93,151,255)][i]}
fn segments(view:Viewport,rect:Rect,parent:Affine3,t:Transform,tool:Tool,space:Space)->Vec<Segment>{
    let mut out=vec![];
    let pivot=parent.point(t.position);let Some(p)=screen(view,rect,pivot)else{return out};
    if !rect.contains(p){return out}
    let depth=if view.nav.projection==Projection::Perspective{
        let b=view.nav.basis().2;let d=edit::sub(view.nav.position(),pivot);
        (b.x*d.x+b.y*d.y+b.z*d.z)*(crate::application::scene_navigation::FOV/2.).to_radians().tan()
    }else{view.nav.ortho_height};
    let length=depth*2.*68./f64::from(rect.height().max(1.));
    if !length.is_finite()||length<=0.{return out}
    for i in 0..3{
        if !edit::owner_handles(parent,t,tool,space,i){continue}
        if tool==Tool::Rotate{
            let (Some(a),Some(b))=(edit::world_direction(parent,t,(i+1)%3,space),edit::world_direction(parent,t,(i+2)%3,space))else{continue};
            // Project a circle in the selected world/local axis plane. Every
            // segment records radians per screen length at its actual location.
            for j in 0..48{
                let point=|k:usize|{let angle=k as f64*std::f64::consts::TAU/48.;
                    screen(view,rect,edit::add(pivot,edit::mul(edit::add(edit::mul(a,angle.cos()),edit::mul(b,angle.sin())),length)))};
                if let (Some(a),Some(b))=(point(j),point(j+1)){
                    let pixels=(b-a).length();
                    if pixels>2.{out.push(Segment{axis:i,a,b,units:7.5/f64::from(pixels)});}
                }
            }
        }else if tool!=Tool::Select{
            let Some(axis)=edit::world_direction(parent,t,i,space)else{continue};
            let Some(end)=screen(view,rect,edit::add(pivot,edit::mul(axis,length)))else{continue};
            let pixels=(end-p).length();if pixels<12.{continue}
            let a=p+(end-p)*0.23;
            out.push(Segment{axis:i,a,b:end,units:if tool==Tool::Move{length/f64::from(pixels)}else{1./f64::from(pixels)}});
        }
    }out
}
fn closest(segments:&[Segment],p:Pos2)->Option<Segment>{
    segments.iter().copied().filter_map(|s|{
        let d=s.b-s.a;let l=d.length_sq();if l<1.{return None}
        let at=((p-s.a).dot(d)/l).clamp(0.,1.);let dist=(p-(s.a+d*at)).length();
        (dist<=7.).then_some((s,dist))
    }).min_by(|a,b|a.1.total_cmp(&b.1)).map(|(s,_)|s)
}
impl Scene3dPanel{
    fn navigation(&mut self,ui:&Ui,resp:&egui::Response,target:Rect,focused:bool,current:Navigation)->Option<Navigation>{
        let cancel=ui.input(|i|!i.focused||i.key_pressed(Key::Escape)||i.events.iter().any(|e|matches!(e,egui::Event::PointerGone)));
        let any=ui.input(|i|i.pointer.any_down());
        if cancel{self.blocked_until_release=true;return None}
        if !any{self.blocked_until_release=false;}
        if self.blocked_until_release||!focused||ui.ctx().egui_wants_keyboard_input(){return None}
        let (origin,delta,alt,middle,right,primary,scroll,dt,fast,axes)=ui.input(|i|{
            let axis=|a:Key,b:Key|f64::from(u8::from(i.key_down(a)))-f64::from(u8::from(i.key_down(b)));
            (i.pointer.press_origin(),i.pointer.delta(),i.modifiers.alt,i.pointer.button_down(PointerButton::Middle),
                i.pointer.button_down(PointerButton::Secondary),i.pointer.primary_down(),i.smooth_scroll_delta.y,i.stable_dt,i.modifiers.shift,
                Vec3::new(axis(Key::D,Key::A),axis(Key::E,Key::Q),axis(Key::W,Key::S)))
        });
        let origin_inside=origin.is_some_and(|p|target.contains(p));
        let hover=resp.hovered()&&ui.ctx().pointer_hover_pos().is_some_and(|p|target.contains(p));
        let dx=f64::from(delta.x);let dy=f64::from(delta.y);
        let mut next=current;
        if origin_inside&&right{
            if resp.dragged_by(PointerButton::Secondary)&&(dx!=0.||dy!=0.){next=next.fly_look(dx,dy).unwrap_or(next);}
            if axes!=Vec3::ZERO{
                next=next.fly_move(axes,f64::from(dt),fast).unwrap_or(next);ui.ctx().request_repaint();
            }
        }else if origin_inside&&middle&&(dx!=0.||dy!=0.){
            next=next.pan(dx,dy,f64::from(target.height())).unwrap_or(next);
        }else if origin_inside&&alt&&primary&&(dx!=0.||dy!=0.){
            next=next.orbit(dx,dy).unwrap_or(next);
        }
        if hover&&scroll!=0.{next=next.zoom(f64::from(scroll)).unwrap_or(next);}
        (next!=current).then_some(next)
    }
}
impl Panel for Scene3dPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        ui.heading("Scene 3D · Engine V2");
        ui.weak("Alt+LMB orbit · MMB pan · RMB + WASD/QE fly · Shift accelerate · Scroll zoom · F selection · Esc release");
        let mut pending=None;
        let mut nav=None;
        if let Some(s)=&ctx.scene3d{
            let (id,phase,projection,owners,omitted,stale)=(s.session,s.phase,s.navigation.projection,s.capture.owners,s.capture.omitted,s.stale);
            nav=Some(s.navigation);
            let active=s.accepted_frame(ctx).is_some()&&s.input.is_some()&&s.preview.is_none()&&self.drag.is_none();
            let initial=s.capture.initial;let all=s.capture.all_bounds().unwrap_or(s.navigation.scene);let selection=s.capture.selection_bounds(ctx.selection.nodes());let current=s.navigation;
            ui.horizontal_wrapped(|ui|{
                ui.strong(projection.label());
                ui.label(format!("{owners} mesh owners · {omitted} components omitted"));
                ui.label(if stale{"Stale / stopping"}else{match phase{GameRuntimePhase::Building=>"Preparing snapshot…",GameRuntimePhase::Starting=>"Starting Engine…",GameRuntimePhase::Running=>"Live Engine frame",GameRuntimePhase::Stopping=>"Stopping…"}});
                if ui.add_enabled(phase!=GameRuntimePhase::Stopping,egui::Button::new("Stop Scene 3D")).clicked(){ctx.ui_requests.push(UiRequest::StopScene3d(id));}
            });
            ui.add_enabled_ui(active,|ui|{
                ui.horizontal_wrapped(|ui|{
                    for p in [Projection::Perspective,Projection::Orthographic]{
                        if ui.selectable_label(current.projection==p,p.label()).clicked(){pending=current.switch(p);}
                    }
                    for (a,label) in [(Axis::Front,"Front"),(Axis::Back,"Back"),(Axis::Left,"Left"),(Axis::Right,"Right"),(Axis::Top,"Top"),(Axis::Bottom,"Bottom")]{
                        if ui.small_button(label).clicked(){pending=current.axis(a);}
                    }
                });
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(selection.is_some(),egui::Button::new("Frame Selection (F)")).clicked(){pending=selection.and_then(|b|current.frame(b));}
                    if ui.button("Frame All").clicked(){pending=current.frame(all);}
                    if ui.button("Reset View").clicked(){pending=Some(initial);}
                });
                if env.focused&&ui.input(|i|i.focused&&i.key_pressed(Key::F)&&i.modifiers.is_none())&&!ui.ctx().egui_wants_keyboard_input(){
                    pending=current.frame(selection.unwrap_or(all));
                }
            });
        }else{
            self.blocked_until_release=false;self.drag=None;self.pick_press=None;self.placement=None;
            let ready=!ctx.runtime_reserved()&&!ctx.playing&&ctx.prefab_edit_url().is_none();
            ui.horizontal_wrapped(|ui|{
                for (p,label) in [(Projection::Perspective,"Start Perspective"),(Projection::Orthographic,"Start Orthographic")]{
                    if ui.add_enabled(ready,egui::Button::new(label)).clicked(){ctx.ui_requests.push(UiRequest::StartScene3d(p,Stamp::capture(ctx)));}
                }
            });
            if !ready{ui.weak("Stop other runtime work and exit Prefab Stage before starting.");}
        }
        if ctx.scene3d.is_some(){
            ui.horizontal_wrapped(|ui|{
                for (tool,label) in [(Tool::Select,"Select"),(Tool::Move,"Move"),(Tool::Rotate,"Rotate"),(Tool::Scale,"Scale")]{
                    ui.selectable_value(&mut self.tool,tool,label);
                }
                ui.selectable_value(&mut self.space,Space::World,"World");ui.selectable_value(&mut self.space,Space::Local,"Local");
                ui.checkbox(&mut self.snap,"Snap (0.5 / 15° / 0.1)");
            });
            ui.horizontal_wrapped(|ui|{
                ui.checkbox(&mut self.outline,"Selection outline (X-ray)");
                ui.label("Component gizmos:");
                for (mode,label) in [(GizmoMode::Off,"Off"),(GizmoMode::Selected,"Selected"),(GizmoMode::All,"All")]{ui.selectable_value(&mut self.gizmos,mode,label);}
            });
            ui.horizontal_wrapped(|ui|{
                let mut mats=ctx.assets.iter().filter(|a|a.asset_type=="material"&&!a.is_dir&&!a.editor_only&&a.url.to_ascii_lowercase().ends_with(".mtl")).collect::<Vec<_>>();
                mats.sort_by(|a,b|a.url.cmp(&b.url));
                if self.material.as_deref().is_none_or(|id|!mats.iter().any(|a|a.uuid==id)){self.material=mats.first().map(|a|a.uuid.clone());}
                let label=mats.iter().find(|a|Some(a.uuid.as_str())==self.material.as_deref()).map_or("Choose opaque .mtl",|a|a.name.as_str());
                ui.label("Drop mesh:");
                egui::ComboBox::from_id_salt("scene3d-placement-material").selected_text(label).show_ui(ui,|ui|{
                    for a in mats.iter().take(128){ui.selectable_value(&mut self.material,Some(a.uuid.clone()),&a.url);}
                });
                ui.checkbox(&mut self.ground_only,"XZ ground only");
            });
            ui.weak("Click/box select · XYZ live preview · drag .mesh from Assets · drop rebuilds scene once");
        }
        if let Some(s)=&ctx.scene3d_status{ui.label(s);}
        let Some(frame)=ctx.scene3d.as_ref().and_then(|s|s.accepted_frame(ctx))else{
            self.texture=None;self.drag=None;self.pick_press=None;self.placement=None;if ctx.scene3d.is_some(){ui.spinner();}return
        };
        let [w,h]=frame.size;if w==0||h==0||w>4096||h>4096||w.checked_mul(h).and_then(|n|n.checked_mul(4))!=Some(frame.rgba.len()){self.texture=None;ui.label("Invalid Engine frame dimensions");return}
        let pixels=std::sync::Arc::downgrade(&frame.rgba);
        let image=||egui::ColorImage::from_rgba_unmultiplied(frame.size,frame.rgba.as_slice());
        let options=egui::TextureOptions::LINEAR;
        let texture=match &mut self.texture{
            Some(cache) if cache.session==frame.session=>{if !cache.pixels.ptr_eq(&pixels){cache.handle.set(image(),options);cache.pixels=pixels;}&cache.handle}
            slot=>&slot.insert(Texture{session:frame.session,pixels,handle:ui.ctx().load_texture("scene3d-v2",image(),options)}).handle,
        };
        let revision=ctx.scene3d.as_ref().map(|s|s.revision).unwrap_or(0);
        let acknowledged=frame.scene_pose_revision.unwrap_or(0);
        ui.monospace(format!("Frame {} · {}×{} · state {}/{}",frame.director_frame,w,h,acknowledged,revision));
        let (area,resp)=ui.allocate_exact_size(ui.available_size(),Sense::click_and_drag());let size=texture.size_vec2();
        let scale=(area.width()/size.x).min(area.height()/size.y).max(0.);
        let target=Rect::from_center_size(area.center(),size*scale);
        ui.painter().rect_filled(area,0.,Color32::from_rgb(14,20,30));
        if target.is_positive(){ui.painter().image(texture.id(),target,Rect::from_min_max(pos2(0.,0.),pos2(1.,1.)),Color32::WHITE);}
        #[cfg(test)]
        ui.ctx().data_mut(|data|{
            data.insert_temp(egui::Id::unique("scene3d-painted"),(frame.session.get(),frame.director_frame,texture.id(),texture.size(),target.is_positive()));
            data.insert_temp(egui::Id::unique("scene3d-target"),target);
        });
        let mut commit=None;
        let mut update=None;
        let mut placement_commit=None;
        let mut placement_error=None;
        let mut cancel=false;
        let mut box_selection=None;
        let mut selection=None;
        let mut editing=self.drag.is_some()||ctx.scene3d.as_ref().is_some_and(|s|s.preview.is_some());
        if let Some(s)=ctx.scene3d.as_ref(){
            let ready=s.pick_ready(ctx)&&target.is_positive()&&pending.is_none();
            let view=Viewport::new(s.navigation,frame.size);
            let session=s.session.get();
            let input=ui.input(|i|(i.focused,i.key_pressed(Key::Escape),i.events.iter().any(|e|matches!(e,egui::Event::PointerGone)),
                i.pointer.primary_pressed(),i.pointer.primary_down(),i.pointer.primary_released(),i.pointer.interact_pos(),i.modifiers.alt,
                i.modifiers.ctrl,i.pointer.button_down(PointerButton::Secondary)||i.pointer.button_down(PointerButton::Middle)));
            let (focused,escape,gone,pressed,down,released,point,alt,ctrl,other)=input;
            let painter=ui.painter().with_clip_rect(target);
            // All independent overlays use the exact acknowledged pose, never
            // a pending requested camera or a letterbox coordinate.
            if ready&&let Some(view)=view{
                if self.outline{
                    let mut remaining=8192usize;
                    for o in s.capture.geometry.iter().filter(|o|ctx.selection.nodes().iter().any(|id|*id==o.id||ctx.scene.is_ancestor(*id,o.id))){
                        for edge in edit::outline(o,view,o.transform).into_iter().take(remaining){
                            world_line(&painter,view,target,edge,Stroke::new(2.,Color32::from_rgb(255,185,83)));remaining-=1;
                        }
                        if remaining==0{break}
                    }
                }
                for g in gizmos::collect(ctx,env.reg,self.gizmos,s.navigation.scene.radius){
                    world_line(&painter,view,target,[g.a,g.b],Stroke::new(1.4,g.color));
                }
                let released_asset=if !editing&&!escape&&point.is_some_and(|p|target.contains(p)){crate::presentation::dnd::released::<AssetDrag>(&resp)}else{None};
                let hover=released_asset.clone().or_else(||resp.dnd_hover_payload::<AssetDrag>());
                if !editing&&!escape&&let Some(asset)=hover&&let Some(p)=point&&let Some(uv)=normalized(target,p){
                    editing=true;self.pick_press=None;
                    let source=self.material.as_ref().ok_or("Choose an opaque .mtl Material".to_string()).and_then(|mat|{
                        if self.placement.as_ref().is_none_or(|cached|!cached.matches(&asset.0,mat)){
                            self.placement=Some(placement::Source::read(ctx,&asset.0,mat)?);
                        }
                        Ok(self.placement.as_ref().unwrap().clone())
                    });
                    let candidate=source.and_then(|source|placement::draft(ctx,&source,view,uv,self.ground_only,self.snap).ok_or("No valid surface/ground placement or mesh budget exceeded".into()));
                    if let Ok(d)=&candidate{
                        for tri in d.source.triangles(d.at).take(2048){for edge in [[tri[0],tri[1]],[tri[1],tri[2]],[tri[2],tri[0]]]{
                            world_line(&painter,view,target,edge,Stroke::new(1.5,Color32::from_rgb(112,255,191)));
                        }}
                    }
                    if released_asset.is_some(){
                        match candidate{Ok(d)=>placement_commit=Some(d),Err(e)=>placement_error=Some(e)}
                        self.placement=None;
                    }
                }else{self.placement=None;}
            }
            if !ready{self.pick_press=None;}
            if escape&&s.preview.is_some(){cancel=true;}
            if !focused||escape||gone||alt||other||!env.focused{self.pick_press=None;}
            if pressed{self.pick_press=None;}
            if let Some(d)=self.drag{
                if !focused||escape||gone||alt||other||!env.focused||d.session!=session||d.rect!=target||s.accepted_frame(ctx).is_none()||s.preview.is_some_and(|p|p.id!=d.id||p.stage!=edit::PreviewStage::Draft)
                    ||view!=Some(d.view)||ctx.selection.nodes()!=[d.id]||!ctx.editor_can_select(d.id)||ctx.editor_subtree_locked(d.id)
                    ||d.tool!=self.tool||d.space!=self.space||d.snap!=self.snap {
                    self.drag=None;cancel=true;
                }else if let Some(p)=point{
                    let amount=f64::from((p-d.origin).dot(d.tangent))*d.units;
                    if let Some(next)=edit::owner_draft(d.parent,d.start,d.tool,d.space,d.axis,amount,d.snap){
                        let next=Drag{next,..d};
                        if released{commit=Some(next);self.drag=None;}else if down{self.drag=Some(next);update=Some(next);}else{self.drag=None;cancel=true;}
                    }else if released||!down{self.drag=None;cancel=true;}
                }else{self.drag=None;cancel=true;}
            }
            if (ready||self.drag.is_some())&&let Some(view)=view{
                let owner=if ctx.selection.nodes().len()==1{s.capture.geometry.iter().find(|o|o.id==ctx.selection.nodes()[0]&&ctx.editor_can_select(o.id)&&!ctx.editor_subtree_locked(o.id))}else{None};
                let handles=owner.map(|o|segments(view,target,o.parent,self.drag.map_or(o.transform,|d|d.next),self.tool,self.space)).unwrap_or_default();
                for h in &handles{
                    painter.line_segment([h.a,h.b],Stroke::new(2.4,color(h.axis)));
                    if self.tool!=Tool::Rotate{painter.circle_filled(h.b,4.,color(h.axis));painter.text(h.b+egui::vec2(5.,-5.),egui::Align2::LEFT_BOTTOM,["X","Y","Z"][h.axis],egui::FontId::monospace(12.),color(h.axis));}
                }
                if ready&&!editing&&focused&&!escape&&!gone&&!alt&&!other&&env.focused&&pressed
                    &&resp.hovered()&&let Some(p)=point&&target.contains(p){
                    if let (Some(o),Some(h))=(owner,closest(&handles,p)){
                        self.drag=Some(Drag{id:o.id,session,view,rect:target,tool:self.tool,space:self.space,axis:h.axis,
                            start:o.transform,next:o.transform,parent:o.parent,origin:p,tangent:(h.b-h.a).normalized(),units:h.units,snap:self.snap});
                        editing=true;
                    }else{
                        self.pick_press=Some(PickPress{session,revision:s.revision,rect:target,view,ctrl,origin:p});
                    }
                }
                if let Some(d)=self.drag{
                    if let Some(o)=s.capture.geometry.iter().find(|o|o.id==d.id){
                        for triangle in o.triangles(d.next).take(2048){
                            if let (Some(a),Some(b),Some(c))=(screen(view,target,triangle[0]),screen(view,target,triangle[1]),screen(view,target,triangle[2])){
                                for edge in [[a,b],[b,c],[c,a]]{painter.line_segment(edge,Stroke::new(1.,Color32::from_rgb(255,208,100)));}
                            }
                        }
                        ui.ctx().request_repaint();
                    }
                }else if ready&&!editing&&!alt&&!other&&!escape&&!gone&&self.tool==Tool::Select
                    &&let Some(press)=self.pick_press&&let Some(p)=point
                    &&press.session==session&&press.revision==s.revision&&press.rect==target&&press.view==view&&press.ctrl==ctrl
                    &&p.distance(press.origin)>5.{
                    let p=pos2(p.x.clamp(target.left(),target.right()),p.y.clamp(target.top(),target.bottom()));
                    let rect=Rect::from_two_pos(press.origin,p);
                    painter.rect_filled(rect,0.,Color32::from_rgba_unmultiplied(80,160,255,35));
                    painter.rect_stroke(rect,0.,Stroke::new(1.,Color32::from_rgb(100,180,255)),egui::StrokeKind::Inside);
                    if released&&edit::geometry_current(&s.capture.geometry,ctx){
                        if let (Some(a),Some(b))=(normalized(target,press.origin),normalized(target,p)){box_selection=Some((edit::marquee(&s.capture.geometry,view,a,b),ctrl));}
                        self.pick_press=None;
                    }
                }else if ready&&!editing&&!alt&&!other&&!escape&&!gone&&resp.clicked_by(PointerButton::Primary)
                    &&let Some(p)=point&&let Some(uv)=normalized(target,p){
                    if self.pick_press.take().is_some_and(|press|press.session==session&&press.revision==s.revision&&press.rect==target&&press.view==view&&press.ctrl==ctrl)
                        &&edit::geometry_current(&s.capture.geometry,ctx){
                        selection=Some((edit::pick(&s.capture.geometry,view,uv),ctrl));
                    }
                }
            }
        }
        if ui.input(|i|i.pointer.primary_released()){self.pick_press=None;}
        if let Some((hit,ctrl))=selection{
            match hit{Some(id) if ctx.editor_can_select(id)=>{if ctrl{ctx.selection.toggle_node(id);}else{ctx.selection.select_node(id);}},None if !ctrl=>ctx.selection.clear(),_=>{}}
        }
        if let Some((ids,ctrl))=box_selection{
            let mut nodes=if ctrl{ctx.selection.nodes().to_vec()}else{vec![]};
            for id in ids{if ctx.editor_can_select(id)&&!nodes.contains(&id){nodes.push(id);}}
            if nodes.is_empty(){ctx.selection.clear();}else{ctx.selection.set(crate::application::selection::Selection::Nodes(nodes));}
        }
        if let Some(d)=placement_commit{
            match placement::place(ctx,d){
                Ok(_)=>{},Err(e)=>ctx.scene3d_status=Some(e),
            }
            editing=true;
        }else if let Some(e)=placement_error{ctx.scene3d_status=Some(e);editing=true;}
        if cancel{
            edit::cancel(ctx);self.drag=None;
        }else if let Some(d)=commit{
            if !edit::preview(ctx,d.id,d.session,d.start,d.next,Some(d.tool)){edit::cancel(ctx);}
            editing=true;
        }else if let Some(d)=update{
            if !edit::preview(ctx,d.id,d.session,d.start,d.next,None){edit::cancel(ctx);self.drag=None;}
            editing=true;
        }
        edit::finish_live(ctx);
        if ctx.scene3d.as_ref().is_some_and(|s|s.preview.is_some()){editing=true;ui.ctx().request_repaint();}
        if !editing&&pending.is_none()&&let Some(current)=nav{pending=self.navigation(ui,&resp,target,env.focused,current);}
        if editing{pending=None;}
        if let Some(next)=pending{
            let valid=ctx.scene3d.as_ref().is_some_and(|s|s.capture.current(ctx));
            if valid&&let Some(s)=&mut ctx.scene3d{if s.set_navigation(next){ui.ctx().request_repaint();}}
        }
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn pick_and_drag_with_actual_panel_input(){
        use crate::application::{scene3d::{self,ViewSession},managed_game_lifecycle::{ManagedGameLifecycle,CameraFrame}};
        use crate::extension::registry::Registries;
        use std::sync::Arc;
        let fixture=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=fixture.open();
        let original=ctx.scene.clone();let bytes=fixture.bytes();let (_,capture)=scene3d::prepare(&ctx,Projection::Orthographic).unwrap();
        let nav=capture.initial.axis(Axis::Front).unwrap();let id=ManagedGameLifecycle::default().begin().unwrap();
        ctx.scene3d=Some(ViewSession{session:id,capture,phase:GameRuntimePhase::Running,frame:Some(Arc::new(CameraFrame{session:id,director_frame:1,size:[800,450],rgba:Arc::new(vec![0;800*450*4]),scene_pose_revision:Some(0),projection:None})),stale:false,navigation:nav,revision:0,input:Some(crate::application::camera_input::CameraInput::new(id)),preview:None,restart:None});
        let gui=egui::Context::default();let reg=Registries::default();let mut panel=Scene3dPanel::default();
        fn draw(gui:&egui::Context,panel:&mut Scene3dPanel,ctx:&mut crate::application::EditorContext,reg:&Registries,events:Vec<egui::Event>){
            let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,700.))),focused:true,events,..Default::default()},|ui|panel.ui(ui,&mut PanelEnv{ctx,reg,focused:true}));
            out.textures_delta.clear();
        }
        let button=|pos,pressed|egui::Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Default::default()};
        draw(&gui,&mut panel,&mut ctx,&reg,vec![]);draw(&gui,&mut panel,&mut ctx,&reg,vec![]);
        let rect=gui.data(|d|d.get_temp::<Rect>(egui::Id::unique("scene3d-target"))).unwrap();
        let view=Viewport::new(nav,[800,450]).unwrap();let node=NodeId(6);
        let start=Transform::from_node(ctx.scene.node(node).unwrap());
        let mouse=screen(view,rect,start.position).unwrap();
        draw(&gui,&mut panel,&mut ctx,&reg,vec![egui::Event::PointerMoved(mouse)]);
        // Pending pose at press, then ACK on release: cannot select wrong frame.
        ctx.scene3d.as_mut().unwrap().revision=1;
        draw(&gui,&mut panel,&mut ctx,&reg,vec![button(mouse,true)]);
        ctx.scene3d.as_mut().unwrap().revision=0;
        draw(&gui,&mut panel,&mut ctx,&reg,vec![button(mouse,false)]);
        assert!(ctx.selection.nodes().is_empty());
        draw(&gui,&mut panel,&mut ctx,&reg,vec![button(mouse,true)]);
        draw(&gui,&mut panel,&mut ctx,&reg,vec![button(mouse,false)]);
        assert_eq!(ctx.selection.nodes(),[node]);
        panel.tool=Tool::Move;
        draw(&gui,&mut panel,&mut ctx,&reg,vec![]);
        let h=segments(view,rect,Affine3::IDENTITY,start,Tool::Move,Space::World).into_iter().find(|h|h.axis==0).unwrap();
        let p=h.a+(h.b-h.a)*0.5;let q=p+(h.b-h.a).normalized()*25.;
        draw(&gui,&mut panel,&mut ctx,&reg,vec![egui::Event::PointerMoved(p)]);
        draw(&gui,&mut panel,&mut ctx,&reg,vec![button(p,true)]);
        draw(&gui,&mut panel,&mut ctx,&reg,vec![egui::Event::PointerMoved(q)]);
        assert!(panel.drag.is_some());assert_eq!(ctx.scene,original);assert!(ctx.history.is_empty());
        draw(&gui,&mut panel,&mut ctx,&reg,vec![button(q,false)]);
        assert!(ctx.history.is_empty());assert_eq!(ctx.scene,original);
        let s=ctx.scene3d.as_mut().unwrap();let revision=s.revision;
        assert!(revision>0);assert!(matches!(s.input.as_ref().unwrap().take().as_slice(),[crate::application::camera_input::CameraEvent::SceneTransform{..}]));
        let mut ack=(**s.frame.as_ref().unwrap()).clone();ack.scene_pose_revision=Some(revision);s.frame=Some(Arc::new(ack));
        draw(&gui,&mut panel,&mut ctx,&reg,vec![]);
        assert!(ctx.scene3d.as_ref().unwrap().pick_ready(&ctx));
        assert_eq!(ctx.history.len(),1);assert!(ctx.scene.node(node).unwrap().position.x>start.position.x);
        ctx.undo();assert_eq!(ctx.scene,original);fixture.assert_unchanged(&bytes);
    }
    #[test]fn fitted_rectangle_excludes_letterbox(){
        let r=Rect::from_min_size(pos2(0.,75.),egui::vec2(800.,450.));
        assert_eq!(normalized(r,pos2(400.,300.)),Some([0.5,0.5]));
        assert!(normalized(r,pos2(400.,50.)).is_none());
    }
}
