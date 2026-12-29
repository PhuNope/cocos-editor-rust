//! Real Scene 3D V2 capture consumer. Navigation is an absolute, bounded
//! Editor-camera pose; never routes Game input or rebuilds the snapshot.
use egui::{Color32,Rect,Ui,PointerButton,Sense,Key,pos2};
use crate::{application::{UiRequest,scene3d::{Projection,Stamp},scene_navigation::{Axis,Navigation},managed_game_lifecycle::{GameRuntimePhase,GameSessionId}},domain::Vec3,extension::api::{Panel,PanelEnv}};
struct Texture{session:GameSessionId,pixels:std::sync::Weak<Vec<u8>>,handle:egui::TextureHandle}
#[derive(Default)]
pub struct Scene3dPanel{texture:Option<Texture>,blocked_until_release:bool}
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
            let active=s.accepted_frame(ctx).is_some()&&s.input.is_some();
            let initial=s.capture.initial;let selection=s.capture.selection_bounds(ctx.selection.nodes());let current=s.navigation;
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
                    if ui.button("Frame All").clicked(){pending=current.frame(current.scene);}
                    if ui.button("Reset View").clicked(){pending=Some(initial);}
                });
                if env.focused&&ui.input(|i|i.focused&&i.key_pressed(Key::F)&&i.modifiers.is_none())&&!ui.ctx().egui_wants_keyboard_input(){
                    pending=current.frame(selection.unwrap_or(current.scene));
                }
            });
        }else{
            self.blocked_until_release=false;
            let ready=!ctx.runtime_reserved()&&!ctx.playing&&ctx.prefab_edit_url().is_none();
            ui.horizontal_wrapped(|ui|{
                for (p,label) in [(Projection::Perspective,"Start Perspective"),(Projection::Orthographic,"Start Orthographic")]{
                    if ui.add_enabled(ready,egui::Button::new(label)).clicked(){ctx.ui_requests.push(UiRequest::StartScene3d(p,Stamp::capture(ctx)));}
                }
            });
            if !ready{ui.weak("Stop other runtime work and exit Prefab Stage before starting.");}
        }
        if let Some(s)=&ctx.scene3d_status{ui.label(s);}
        let Some(frame)=ctx.scene3d.as_ref().and_then(|s|s.accepted_frame(ctx))else{
            self.texture=None;if ctx.scene3d.is_some(){ui.spinner();}return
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
        ui.monospace(format!("Frame {} · {}×{} · pose {}/{}",frame.director_frame,w,h,acknowledged,revision));
        let (area,resp)=ui.allocate_exact_size(ui.available_size(),Sense::click_and_drag());let size=texture.size_vec2();
        let scale=(area.width()/size.x).min(area.height()/size.y).max(0.);
        let target=Rect::from_center_size(area.center(),size*scale);
        ui.painter().rect_filled(area,0.,Color32::from_rgb(14,20,30));
        if target.is_positive(){ui.painter().image(texture.id(),target,Rect::from_min_max(pos2(0.,0.),pos2(1.,1.)),Color32::WHITE);}
        #[cfg(test)]
        ui.ctx().data_mut(|data|data.insert_temp(egui::Id::unique("scene3d-painted"),(frame.session.get(),frame.director_frame,texture.id(),texture.size(),target.is_positive())));
        if pending.is_none()&&let Some(current)=nav{pending=self.navigation(ui,&resp,target,env.focused,current);}
        if let Some(next)=pending{
            let valid=ctx.scene3d.as_ref().is_some_and(|s|s.capture.current(ctx));
            if valid&&let Some(s)=&mut ctx.scene3d{if s.set_navigation(next){ui.ctx().request_repaint();}}
        }
    }
}
