//! Camera 2D reference guides and Sprite authoring actions, not a game renderer.
use egui::{Align2,Color32,FontId,Painter,Pos2,Stroke,Ui,vec2};
use crate::application::{EditorContext,scene_helpers2d as commands};
use crate::domain::{Scene,Vec2,scene_helpers2d::{Frame,SpriteSize}};

pub(super) struct Helpers2D{
    resolution:[u32;2],ppu:f64,margin:f64,show_camera:bool,safe:bool,thirds:bool,show_sprite:bool,frame_requested:bool,status:Option<String>,
}
impl Default for Helpers2D{
    fn default()->Self{Self{resolution:[1280,720],ppu:1.,margin:0.05,show_camera:true,safe:true,thirds:false,show_sprite:true,frame_requested:false,status:None}}
}
impl Helpers2D{
    fn result(&mut self,result:Result<bool,String>){self.status=match result{Ok(true)=>Some("Applied (one Undo step)".into()),Ok(false)=>Some("No change".into()),Err(e)=>Some(e)};}
    pub(super) fn take_frame(&mut self,ctx:&EditorContext)->Option<Frame>{
        if !std::mem::take(&mut self.frame_requested){return None}
        let aspect=commands::reference_aspect(self.resolution)?;
        commands::selected_camera(ctx,&ctx.scene,aspect).ok().map(|(_,_,f)|f)
    }
    pub(super) fn toolbar(&mut self,ui:&mut Ui,ctx:&mut EditorContext,busy:bool){
        ui.add_enabled_ui(!busy,|ui|{
            ui.menu_button("Camera 2D",|ui|{
                ui.label("Reference resolution — not runtime viewport");
                ui.horizontal(|ui|{
                    ui.add(egui::DragValue::new(&mut self.resolution[0]).range(1..=8192));
                    ui.label("×");ui.add(egui::DragValue::new(&mut self.resolution[1]).range(1..=8192));
                });
                ui.horizontal_wrapped(|ui|{for (name,size) in [("16:9",[1280,720]),("4:3",[1024,768]),("1:1",[1024,1024]),("9:16",[720,1280])]{if ui.button(name).clicked(){self.resolution=size;}}});
                ui.checkbox(&mut self.show_camera,"Show selected frame");
                ui.checkbox(&mut self.safe,"90% safe frame");ui.checkbox(&mut self.thirds,"Rule of thirds");
                ui.horizontal(|ui|{ui.label("Fit margin");ui.add(egui::DragValue::new(&mut self.margin).range(0.0..=1.).speed(0.01));});
                ui.horizontal(|ui|{ui.label("Pixels / world unit");ui.add(egui::DragValue::new(&mut self.ppu).range(0.125..=4096.).speed(0.25));});
                let frame=commands::reference_aspect(self.resolution).ok_or("Invalid reference").map_err(String::from).and_then(|a|commands::selected_camera(ctx,&ctx.scene,a));
                match frame{
                    Ok((_,_,f))=>{
                        ui.label(format!("World viewport {:.2} × {:.2}",2.*f.half_height*f.aspect,2.*f.half_height));
                        if ui.button("Frame Camera (view only)").clicked(){self.frame_requested=true;ui.close();}
                        if ui.button("Fit selected UI / parent Canvas").clicked(){
                            let r=commands::reference_aspect(self.resolution).ok_or("Invalid reference".into()).and_then(|a|commands::fit_camera(ctx,a,self.margin));self.result(r);
                        }
                        if ui.button("Set pixel density").clicked(){let r=commands::pixel_camera(ctx,self.resolution,self.ppu,false);self.result(r);}
                        if ui.button("Pixel density + snap camera").clicked(){let r=commands::pixel_camera(ctx,self.resolution,self.ppu,true);self.result(r);}
                    }
                    Err(e)=>{ui.weak(e);}
                }
                if let Some(s)=&self.status{ui.label(s);}
            });
            ui.menu_button("Sprite",|ui|{
                ui.checkbox(&mut self.show_sprite,"Show pivot / size");
                match commands::selected_sprite(ctx,&ctx.scene){
                    Ok(i)=>{
                        ui.label(format!("Authored {:.2} × {:.2} · anchor {:.2}, {:.2}",i.size.x,i.size.y,i.anchor.x,i.anchor.y));
                        if ui.button("Read texture dimensions").clicked(){self.status=Some(match commands::texture_dimensions(ctx,i){Ok([w,h])=>format!("Source image {w} × {h} px"),Err(e)=>e});}
                        for (mode,label) in [(SpriteSize::Native,"Set native size"),(SpriteSize::KeepWidth,"Keep width / fit height"),(SpriteSize::KeepHeight,"Keep height / fit width")]{
                            if ui.button(label).clicked(){let r=commands::size_sprite(ctx,mode);self.result(r);}
                        }
                        ui.separator();
                        if ui.button("Center pivot (keep geometry)").clicked(){let r=commands::center_pivot(ctx);self.result(r);}
                        ui.horizontal(|ui|{
                            if ui.button("Flip X (leaf scale)").clicked(){let r=commands::flip_sprite(ctx,true);self.result(r);}
                            if ui.button("Flip Y (leaf scale)").clicked(){let r=commands::flip_sprite(ctx,false);self.result(r);}
                        });
                        ui.horizontal(|ui|{ui.label("Pixels / unit");ui.add(egui::DragValue::new(&mut self.ppu).range(0.125..=4096.).speed(0.25));});
                        if ui.button("Snap pivot to pixel grid").clicked(){let r=commands::snap_sprite(ctx,self.ppu);self.result(r);}
                    }
                    Err(e)=>{ui.weak(e);}
                }
                if let Some(s)=&self.status{ui.label(s);}
            });
        });
    }
    pub(super) fn paint(&self,p:&Painter,ctx:&EditorContext,scene:&Scene,to_screen:&dyn Fn(Vec2)->Pos2){
        let visible=|world:Vec2|{let pt=to_screen(world);(pt.x.is_finite()&&pt.y.is_finite()).then_some(pt)};
        if self.show_camera&&let Some(aspect)=commands::reference_aspect(self.resolution)
            &&let Ok((_,_,f))=commands::selected_camera(ctx,scene,aspect){
            let color=Color32::from_rgb(120,188,255);
            let outline=|ratio:f64,stroke:Stroke|{
                if let Some(points)=f.corners(ratio).into_iter().map(visible).collect::<Option<Vec<_>>>(){p.add(egui::Shape::closed_line(points,stroke));}
            };
            outline(1.,Stroke::new(1.8,color));
            if self.safe{outline(0.9,Stroke::new(1.,Color32::from_rgb(100,218,171)));}
            if self.thirds{
                for x in [-1./3.,1./3.]{
                    for (a,b) in [(f.point(x,-1.),f.point(x,1.)),(f.point(-1.,x),f.point(1.,x))]{
                        if let (Some(a),Some(b))=(visible(a),visible(b)){p.line_segment([a,b],Stroke::new(0.8,color.gamma_multiply(0.75)));}
                    }
                }
            }
            if let Some(c)=visible(f.point(-1.,1.)){p.text(c+vec2(5.,-5.),Align2::LEFT_BOTTOM,format!("Camera {}×{} ref",self.resolution[0],self.resolution[1]),FontId::proportional(11.),color);}
        }
        if self.show_sprite&&let Ok(i)=commands::selected_sprite(ctx,scene){
            let color=Color32::from_rgb(255,181,90);
            if let Some(pivot)=visible(i.pivot){p.circle_stroke(pivot,6.,Stroke::new(1.5,color));p.line_segment([pivot-vec2(9.,0.),pivot+vec2(9.,0.)],Stroke::new(1.,color));p.line_segment([pivot-vec2(0.,9.),pivot+vec2(0.,9.)],Stroke::new(1.,color));}
            let c=Vec2::new((i.corners[0].x+i.corners[2].x)/2.,(i.corners[0].y+i.corners[2].y)/2.);
            if let Some(center)=visible(c){p.circle_filled(center,2.5,color);}
            if let Some(a)=visible(i.corners[0]){p.text(a+vec2(4.,14.),Align2::LEFT_TOP,format!("Sprite {:.1} × {:.1}  •  Pivot {:.2}, {:.2}",i.size.x,i.size.y,i.anchor.x,i.anchor.y),FontId::proportional(11.),color);}
        }
    }
}
