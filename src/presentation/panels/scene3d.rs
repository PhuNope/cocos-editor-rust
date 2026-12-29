//! Real Scene 3D V2 capture consumer. Never paints Game's camera or synthetic meshes.
use egui::{Color32,Rect,Ui,pos2};
use crate::{application::{UiRequest,scene3d::{Projection,Stamp},managed_game_lifecycle::{GameRuntimePhase,GameSessionId}},extension::api::{Panel,PanelEnv}};
struct Texture{session:GameSessionId,pixels:std::sync::Weak<Vec<u8>>,handle:egui::TextureHandle}
#[derive(Default)]
pub struct Scene3dPanel{texture:Option<Texture>}
impl Panel for Scene3dPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        ui.heading("Scene 3D · Engine V2");
        ui.weak("Static mesh snapshot. Separate Editor camera; no gameplay, input, physics or writeback. Restart to refresh after changes.");
        if let Some(s)=&ctx.scene3d{
            let (id,phase,projection,owners,omitted,stale)=(s.session,s.phase,s.capture.projection,s.capture.owners,s.capture.omitted,s.stale);
            ui.horizontal_wrapped(|ui|{
                ui.strong(projection.label());
                ui.label(format!("{owners} mesh owners · {omitted} non-camera components omitted"));
                ui.label(if stale{"Stale / stopping"}else{match phase{GameRuntimePhase::Building=>"Preparing snapshot…",GameRuntimePhase::Starting=>"Starting Engine…",GameRuntimePhase::Running=>"Live Engine frame",GameRuntimePhase::Stopping=>"Stopping…"}});
                if ui.add_enabled(phase!=GameRuntimePhase::Stopping,egui::Button::new("Stop Scene 3D")).clicked(){ctx.ui_requests.push(UiRequest::StopScene3d(id));}
            });
        }else{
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
        ui.monospace(format!("Frame {}  ·  {}×{}",frame.director_frame,w,h));
        let area=ui.available_rect_before_wrap();let size=texture.size_vec2();
        let scale=(area.width()/size.x).min(area.height()/size.y).max(0.);
        let target=Rect::from_center_size(area.center(),size*scale);
        ui.painter().rect_filled(area,0.,Color32::from_rgb(14,20,30));
        if target.is_positive(){ui.painter().image(texture.id(),target,Rect::from_min_max(pos2(0.,0.),pos2(1.,1.)),Color32::WHITE);}
        #[cfg(test)]
        ui.ctx().data_mut(|data|data.insert_temp(egui::Id::unique("scene3d-painted"),(frame.session.get(),frame.director_frame,texture.id(),texture.size(),target.is_positive())));
    }
}
