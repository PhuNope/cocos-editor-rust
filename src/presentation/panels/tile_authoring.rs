//! Real atlas preview and detached map strokes. Authoring panel, never Game View.
use egui::{Color32,Pos2,Rect,Response,Sense,Stroke,Ui,TextureHandle,PointerButton,vec2,pos2};
use crate::application::{EditorContext,Selection,ports::SceneRevision,tile_authoring::{self as files,Loaded}};
use crate::domain::tile_authoring::{self as tiles,TileSet,TileMap,Tool,Paint,Point,Rule};
use crate::extension::api::{Panel,PanelEnv};

struct Atlas{texture:TextureHandle,rev:SceneRevision}
struct StrokeDraft{map:TileMap,layer:u32,paint:Paint,last:Point,rect:Rect,cell:f32,epoch:u64,version:u64,source:String}
pub struct TilePanel{
    set:Option<Loaded<TileSet>>,set_draft:Option<TileSet>,atlas:Option<Atlas>,map:Option<Loaded<TileMap>>,
    layer:u32,rename_layer:String,rename_target:u32,tile:u32,tool:Tool,pattern:[u32;2],terrain:u8,mask:u8,
    map_size:[u16;2],set_name:String,map_name:String,zoom:f32,status:String,stroke:Option<StrokeDraft>,history:Option<(u64,u64)>,
}
impl Default for TilePanel{
    fn default()->Self{Self{set:None,set_draft:None,atlas:None,map:None,layer:1,rename_layer:String::new(),rename_target:0,tile:1,tool:Tool::Brush,pattern:[2,2],terrain:1,mask:0,map_size:[16,12],set_name:"Tiles".into(),map_name:"Map".into(),zoom:24.,status:String::new(),stroke:None,history:None}}
}
fn selected(ctx:&EditorContext,kind:&str)->Option<String>{
    let Selection::Asset(id)=ctx.selection.current()else{return None};
    ctx.asset(id).filter(|a|!a.is_dir&&a.asset_type==kind).map(|a|a.uuid.clone())
}
fn decode(bytes:&[u8])->Result<image::RgbaImage,String>{
    let reader=image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e|e.to_string())?;
    let (w,h)=reader.into_dimensions().map_err(|e|e.to_string())?;
    if w==0||h==0||w>4096||h>4096{return Err("Atlas dimensions must be 1–4096 pixels".into())}
    Ok(image::load_from_memory(bytes).map_err(|e|e.to_string())?.to_rgba8())
}
fn atlas(ui:&Ui,ctx:&EditorContext,set:&TileSet)->Result<Atlas,String>{
    let (_,bytes,rev)=files::texture(ctx,&set.texture_uuid)?;
    let img=decode(&bytes)?;
    if [img.width(),img.height()]!=set.image{return Err("Atlas image dimensions changed".into())}
    let pixels=egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw());
    Ok(Atlas{texture:ui.ctx().load_texture(format!("tile-atlas:{}",set.texture_uuid),pixels,egui::TextureOptions::NEAREST),rev})
}
fn hit(rect:Rect,cell:f32,size:[u16;2],p:Pos2)->Option<Point>{
    if !cell.is_finite()||cell<=0.||!p.x.is_finite()||!p.y.is_finite()||p.x<rect.left()||p.y<rect.top()||p.x>=rect.right()||p.y>=rect.bottom(){return None}
    let q=[((p.x-rect.left())/cell).floor() as u16,((p.y-rect.top())/cell).floor() as u16];(q[0]<size[0]&&q[1]<size[1]).then_some(q)
}
fn stamp_stroke(d:&mut StrokeDraft,set:&TileSet,p:Point)->Result<(),String>{
    if d.last==p{return Ok(())}
    if d.paint.tool==Tool::Fill{return Ok(())}
    let mut next=d.map.clone();
    let path=tiles::raster(d.last,p);next.paint_path(set,d.layer,&path[1..],d.paint)?;
    d.map=next;d.last=p;Ok(())
}
impl TilePanel{
    fn message(&mut self,result:Result<(),String>){self.status=result.err().unwrap_or_default();}
    fn open_set(&mut self,ui:&Ui,ctx:&EditorContext,id:&str)->Result<(),String>{
        let d=files::load::<TileSet>(ctx,id,"tileset")?;d.value.validate()?;
        let a=atlas(ui,ctx,&d.value)?;
        self.set_draft=Some(d.value.clone());self.set=Some(d);self.atlas=Some(a);self.map=None;self.stroke=None;self.tile=1;Ok(())
    }
    fn open_map(&mut self,ui:&Ui,ctx:&EditorContext,id:&str)->Result<(),String>{
        let m=files::load::<TileMap>(ctx,id,"tilemap")?;
        let d=files::load::<TileSet>(ctx,&m.value.tileset_uuid,"tileset")?;m.value.validate(&d.value)?;
        let a=atlas(ui,ctx,&d.value)?;
        self.layer=m.value.layers[0].id;self.rename_target=0;self.map=Some(m);self.set_draft=Some(d.value.clone());self.set=Some(d);self.atlas=Some(a);self.stroke=None;self.tile=1;Ok(())
    }
    fn new_set(&mut self,ui:&Ui,ctx:&mut EditorContext,id:&str)->Result<(),String>{
        let (_,bytes,_)=files::texture(ctx,id)?;let image=decode(&bytes)?;let set=TileSet::new(id.into(),[image.width(),image.height()]);set.validate()?;
        let d=files::create(ctx,&self.set_name,"tileset",&set)?;self.open_set(ui,ctx,&d.id)
    }
    fn set_dirty(&self)->bool{self.set.as_ref().zip(self.set_draft.as_ref()).is_some_and(|(a,b)|&a.value!=b)}
    fn apply_set(&mut self,ctx:&mut EditorContext)->Result<(),String>{
        let d=self.set.as_ref().ok_or("Open TileSet")?;let next=self.set_draft.as_ref().ok_or("No TileSet draft")?;let a=self.atlas.as_ref().ok_or("No atlas")?;
        next.validate()?;
        if let Some(m)=&self.map{m.value.validate(next)?;}
        files::check_source(ctx,d,self.map.as_ref(),a.rev)?;
        files::validate_set_dependents(ctx,&d.id,next)?;
        files::check_source(ctx,d,self.map.as_ref(),a.rev)?;
        self.set=Some(files::write(ctx,d,"tileset",next)?);self.stroke=None;Ok(())
    }
    fn new_map(&mut self,ui:&Ui,ctx:&mut EditorContext)->Result<(),String>{
        if self.set_dirty(){return Err("Apply or discard TileSet draft first".into())}
        let set=self.set.as_ref().ok_or("Open TileSet")?;let a=self.atlas.as_ref().ok_or("No atlas")?;files::check_source(ctx,set,None,a.rev)?;
        let map=TileMap::new(set.id.clone(),self.map_size)?;map.validate(&set.value)?;
        let d=files::create(ctx,&self.map_name,"tilemap",&map)?;self.open_map(ui,ctx,&d.id)
    }
    fn commit_map(&mut self,ctx:&mut EditorContext,next:TileMap)->Result<(),String>{
        if self.set_dirty(){return Err("Apply or discard TileSet draft first".into())}
        let set=self.set.as_ref().ok_or("Missing TileSet")?;
        let d=self.map.as_ref().ok_or("Missing TileMap")?;
        let a=self.atlas.as_ref().ok_or("Missing atlas")?;
        next.validate(&set.value)?;files::check_source(ctx,set,Some(d),a.rev)?;
        self.map=Some(files::write(ctx,d,"tilemap",&next)?);Ok(())
    }
    fn reload_if_history_changed(&mut self,ui:&Ui,ctx:&EditorContext){
        let now=(ctx.scene_document_epoch(),ctx.history.version());
        if self.history.replace(now).is_some_and(|old|old!=now){
            if self.stroke.is_some(){self.stroke=None;self.status="Stroke cancelled: history or document changed".into();}
            if self.set_dirty(){return}
            let map=self.map.as_ref().map(|m|m.id.clone());let set=self.set.as_ref().map(|s|s.id.clone());
            let result=if let Some(id)=map{self.open_map(ui,ctx,&id)}else if let Some(id)=set{self.open_set(ui,ctx,&id)}else{Ok(())};
            if let Err(e)=result{self.status=e;self.map=None;self.set=None;self.set_draft=None;self.atlas=None;}
        }
    }
    fn atlas_ui(&mut self,ui:&mut Ui,ctx:&mut EditorContext){
        let Some(draft)=self.set_draft.as_mut()else{return};
        let Some(a)=self.atlas.as_ref()else{return};
        ui.label(format!("Atlas {} × {} px",draft.image[0],draft.image[1]));
        ui.horizontal_wrapped(|ui|{
            ui.label("Tile W/H");
            ui.add(egui::DragValue::new(&mut draft.tile[0]).range(1..=4096));
            ui.add(egui::DragValue::new(&mut draft.tile[1]).range(1..=4096));
            ui.label("Margin");ui.add(egui::DragValue::new(&mut draft.margin).range(0..=4096));
            ui.label("Spacing");ui.add(egui::DragValue::new(&mut draft.spacing).range(0..=4096));
        });
        let result=draft.grid();
        if let Ok([cols,rows])=result{
            let cell=28.;
            egui::ScrollArea::both().id_salt("tileset-atlas").max_height(190.).show(ui,|ui|{
                let (rect,resp)=ui.allocate_exact_size(vec2(cols as f32*cell,rows as f32*cell),Sense::click());
                let painter=ui.painter_at(rect);
                for y in 0..rows{for x in 0..cols{
                    let r=Rect::from_min_size(rect.min+vec2(x as f32*cell,y as f32*cell),vec2(cell,cell));
                    if !r.intersects(ui.clip_rect()){continue}
                    let id=1+y*cols+x;paint_tile(&painter,a.texture.id(),draft,id,r);
                    let origin=self.tile.saturating_sub(1);let px=origin%cols;let py=origin/cols;
                    let stamp=self.tool==Tool::Pattern&&x>=px&&x<px+self.pattern[0]&&y>=py&&y<py+self.pattern[1];
                    let highlight=self.tile==id||stamp;
                    painter.rect_stroke(r,0.,Stroke::new(if highlight{2.}else{0.5},if highlight{Color32::YELLOW}else{Color32::DARK_GRAY}),egui::StrokeKind::Inside);
                }}
                if resp.clicked()&&let Some(pos)=resp.interact_pointer_pos()&&let Some(p)=hit(rect,cell,[cols as u16,rows as u16],pos){self.tile=1+u32::from(p[1])*cols+u32::from(p[0]);}
            });
        }else if let Err(e)=result{ui.label(e);}
        ui.horizontal_wrapped(|ui|{
            ui.label(format!("Selected tile {}",self.tile));
            ui.label("Terrain");ui.add(egui::DragValue::new(&mut self.terrain).range(1..=8));
            for (bit,label) in ["N","E","S","W"].into_iter().enumerate(){
                let flag=1u8<<bit;let mut on=self.mask&flag!=0;
                if ui.checkbox(&mut on,label).changed(){if on{self.mask|=flag}else{self.mask&=!flag}}
            }
            if ui.button("Assign variant").clicked(){
                draft.rules.retain(|r|r.terrain!=self.terrain||r.mask!=self.mask);
                draft.rules.push(Rule{terrain:self.terrain,mask:self.mask,tile:self.tile});
            }
            if ui.button("Remove variant").clicked(){draft.rules.retain(|r|r.terrain!=self.terrain||r.mask!=self.mask);}
            ui.weak(format!("{}/16 variants",draft.rules.iter().filter(|r|r.terrain==self.terrain).count()));
        });
        let dirty=self.set_dirty();
        ui.horizontal(|ui|{
            if ui.add_enabled(dirty,egui::Button::new("Apply TileSet")).clicked(){let r=self.apply_set(ctx);self.message(r);}
            if ui.add_enabled(dirty,egui::Button::new("Discard TileSet draft")).clicked(){self.set_draft=self.set.as_ref().map(|s|s.value.clone());}
        });
    }
    fn layer_ui(&mut self,ui:&mut Ui,ctx:&mut EditorContext){
        let Some(d)=self.map.as_ref()else{return};let mut next=d.value.clone();let mut change=false;
        ui.horizontal_wrapped(|ui|{
            egui::ComboBox::from_id_salt("tile-layer").selected_text(next.layers.iter().find(|l|l.id==self.layer).map(|l|l.name.as_str()).unwrap_or("Layer")).show_ui(ui,|ui|{
                for l in &next.layers{ui.selectable_value(&mut self.layer,l.id,l.name.as_str());}
            });
            if ui.button("+ Layer").clicked(){match next.add_layer(){Ok(id)=>{self.layer=id;change=true},Err(e)=>self.status=e}}
            if ui.button("Remove Layer").clicked(){match next.remove_layer(self.layer){Ok(())=>{self.layer=next.layers[0].id;change=true},Err(e)=>self.status=e}}
            for (dir,label) in [(-1,"Down"),(1,"Up")]{if ui.button(label).clicked(){match next.reorder(self.layer,dir){Ok(())=>change=true,Err(e)=>self.status=e}}}
            if let Some(l)=next.layers.iter_mut().find(|l|l.id==self.layer){
                change|=ui.checkbox(&mut l.visible,"Visible").changed();change|=ui.checkbox(&mut l.locked,"Locked").changed();
                if self.rename_target!=l.id{self.rename_target=l.id;self.rename_layer=l.name.clone();}
                ui.text_edit_singleline(&mut self.rename_layer);
                if ui.add_enabled(!l.locked&&self.rename_layer!=l.name&&!self.rename_layer.trim().is_empty()&&self.rename_layer.len()<=80,egui::Button::new("Rename")).clicked(){
                    l.name=self.rename_layer.trim().into();change=true;
                }
            }
        });
        if change{
            let r=self.commit_map(ctx,next);
            if r.is_err(){if let Some(m)=&self.map{if !m.value.layers.iter().any(|l|l.id==self.layer){self.layer=m.value.layers[0].id}}self.rename_target=0;}
            self.message(r);
        }
    }
    fn map_ui(&mut self,ui:&mut Ui,ctx:&mut EditorContext){
        if self.map.is_none(){return}
        let busy=self.stroke.is_some();
        ui.add_enabled_ui(!busy&&!self.set_dirty(),|ui|{
            self.layer_ui(ui,ctx);
            ui.horizontal_wrapped(|ui|{
                for (t,label) in [(Tool::Brush,"Brush"),(Tool::Erase,"Erase"),(Tool::Fill,"Fill"),(Tool::Pattern,"Pattern"),(Tool::Terrain,"Terrain")]{ui.selectable_value(&mut self.tool,t,label);}
                ui.label("Pattern W/H");ui.add(egui::DragValue::new(&mut self.pattern[0]).range(1..=32));ui.add(egui::DragValue::new(&mut self.pattern[1]).range(1..=32));
                ui.add(egui::Slider::new(&mut self.zoom,8.0..=48.).text("px/cell"));
            });
        });
        if self.set_dirty(){ui.weak("Apply or discard TileSet before painting.");return}
        let (Some(d),Some(s),Some(a))=(&self.map,&self.set,&self.atlas)else{return};
        let size=d.value.size;let cell=self.zoom;let tex=a.texture.id();let set=s.value.clone();
        let original=d.value.clone();let source=d.raw.clone();let paint=Paint{tool:self.tool,tile:self.tile,pattern:self.pattern,terrain:self.terrain};
        egui::ScrollArea::both().id_salt("tilemap-canvas").max_height(440.).show(ui,|ui|{
            let (rect,resp)=ui.allocate_exact_size(vec2(f32::from(size[0])*cell,f32::from(size[1])*cell),Sense::click_and_drag());
            self.input(ui,&resp,ctx,&set,&original,&source,paint,rect,cell);
            let displayed=self.stroke.as_ref().map(|d|&d.map).or_else(||self.map.as_ref().map(|d|&d.value)).unwrap_or(&original);
            let painter=ui.painter_at(rect);painter.rect_filled(rect,0.,Color32::from_rgb(24,33,43));
            for y in 0..size[1]{for x in 0..size[0]{
                let r=Rect::from_min_size(rect.min+vec2(f32::from(x)*cell,f32::from(y)*cell),vec2(cell,cell));
                if !r.intersects(ui.clip_rect()){continue}
                if let Some(i)=displayed.index([x,y]){for l in &displayed.layers{if l.visible{paint_tile(&painter,tex,&set,l.cells[i].tile,r)}}}
                painter.rect_stroke(r,0.,Stroke::new(0.5,Color32::from_gray(70)),egui::StrokeKind::Inside);
            }}
            if let Some(p)=ui.ctx().pointer_hover_pos().filter(|_|resp.hovered()).and_then(|p|hit(rect,cell,size,p)){let r=Rect::from_min_size(rect.min+vec2(f32::from(p[0])*cell,f32::from(p[1])*cell),vec2(cell,cell));painter.rect_stroke(r,0.,Stroke::new(2.,Color32::YELLOW),egui::StrokeKind::Inside);}
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn input(&mut self,ui:&Ui,resp:&Response,ctx:&mut EditorContext,set:&TileSet,original:&TileMap,source:&str,paint:Paint,rect:Rect,cell:f32){
        if ctx.asset_identity_busy()||ui.input(|i|!i.focused||i.key_pressed(egui::Key::Escape)||i.events.iter().any(|e|matches!(e,egui::Event::PointerGone))){self.stroke=None;return}
        if self.stroke.as_ref().is_some_and(|d|d.epoch!=ctx.scene_document_epoch()||d.version!=ctx.history.version()||d.rect!=rect||d.cell!=cell||d.source!=source||d.layer!=self.layer||d.paint!=paint){self.stroke=None;}
        let pointer=ui.ctx().pointer_interact_pos().or_else(||ui.input(|i|i.pointer.latest_pos()));
        let started=resp.drag_started_by(PointerButton::Primary);
        let clicked=resp.clicked_by(PointerButton::Primary);
        if started||clicked{
            let press=if started{ui.input(|i|i.pointer.press_origin())}else{pointer};
            if let Some(p)=press.and_then(|p|hit(rect,cell,original.size,p)){
                let mut next=original.clone();
                match next.paint(set,self.layer,p,paint){
                    Ok(()) if clicked=>{let r=self.commit_map(ctx,next);self.message(r);}
                    Ok(())=>{self.stroke=Some(StrokeDraft{map:next,layer:self.layer,paint,last:p,rect,cell,epoch:ctx.scene_document_epoch(),version:ctx.history.version(),source:source.into()});}
                    Err(e)=>self.status=e,
                }
            }
        }
        let stopped=resp.drag_stopped_by(PointerButton::Primary);
        if (resp.dragged_by(PointerButton::Primary)||stopped)&&let Some(d)=&mut self.stroke{
            if let Some(p)=pointer.and_then(|p|hit(rect,cell,original.size,p)){
                if let Err(e)=stamp_stroke(d,set,p){self.status=e;self.stroke=None;}
            }
            ui.ctx().request_repaint();
        }
        if stopped{if let Some(d)=self.stroke.take(){
            if ui.input(|i|i.pointer.button_released(PointerButton::Primary))&&pointer.and_then(|p|hit(rect,cell,original.size,p)).is_some(){let r=self.commit_map(ctx,d.map);self.message(r);}
        }}else if !ui.input(|i|i.pointer.primary_down()){self.stroke=None;}
    }
}
fn paint_tile(p:&egui::Painter,texture:egui::TextureId,set:&TileSet,id:u32,rect:Rect){
    if let Some([x,y,u,v])=set.uv(id){p.image(texture,rect,Rect::from_min_max(pos2(x,y),pos2(u,v)),Color32::WHITE);}
}
impl Panel for TilePanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;self.reload_if_history_changed(ui,ctx);
        ui.heading("TileSet / TileMap · Authoring");
        if let Some(s)=&self.set{ui.label(format!("TileSet: {}",s.url));}
        if let Some(m)=&self.map{ui.label(format!("TileMap: {}",m.url));}
        ui.weak("Editor-only assets. V2 runtime/TMX export is not qualified. Changes to maps commit on stroke release; Undo/Redo uses editor history.");
        ui.add_enabled_ui(self.stroke.is_none()&&!ctx.asset_identity_busy(),|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.text_edit_singleline(&mut self.set_name);
                let tex=selected(ctx,"texture");
                if ui.add_enabled(tex.is_some()&&!self.set_dirty(),egui::Button::new("Create TileSet from selected texture")).clicked(){let r=self.new_set(ui,ctx,&tex.unwrap());self.message(r);}
                let set=selected(ctx,"tileset");
                if ui.add_enabled(set.is_some()&&!self.set_dirty(),egui::Button::new("Open selected TileSet")).clicked(){let r=self.open_set(ui,ctx,&set.unwrap());self.message(r);}
                let map=selected(ctx,"tilemap");
                if ui.add_enabled(map.is_some()&&!self.set_dirty(),egui::Button::new("Open selected TileMap")).clicked(){let r=self.open_map(ui,ctx,&map.unwrap());self.message(r);}
                if ui.button("Reload / discard draft").clicked(){
                    let map=self.map.as_ref().map(|m|m.id.clone());let set=self.set.as_ref().map(|s|s.id.clone());
                    let r=if let Some(id)=map{self.open_map(ui,ctx,&id)}else if let Some(id)=set{self.open_set(ui,ctx,&id)}else{Ok(())};self.message(r);
                }
            });
            self.atlas_ui(ui,ctx);
            ui.horizontal_wrapped(|ui|{
                ui.text_edit_singleline(&mut self.map_name);ui.add(egui::DragValue::new(&mut self.map_size[0]).range(1..=tiles::MAX_SIDE));ui.add(egui::DragValue::new(&mut self.map_size[1]).range(1..=tiles::MAX_SIDE));
                if ui.add_enabled(self.set.is_some()&&!self.set_dirty(),egui::Button::new("Create TileMap")).clicked(){let r=self.new_map(ui,ctx);self.message(r);}
            });
        });
        if !self.status.is_empty(){ui.label(egui::RichText::new(&self.status).color(Color32::LIGHT_RED));}
        self.map_ui(ui,ctx);
        self.history=Some((ctx.scene_document_epoch(),ctx.history.version()));
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::application::profile::EditorProfile;
    use crate::infrastructure::fs_repos::{FsSceneRepository,FsAssetRepository,ProjectPaths};
    use crate::domain::asset::{AssetTypeDecl,AssetTypeTable};
    use egui::{Event,RawInput,Modifiers};
    use std::{path::PathBuf,sync::atomic::{AtomicU64,Ordering}};
    static NEXT:AtomicU64=AtomicU64::new(0);
    struct Harness{ctx:EditorContext,egui:egui::Context,panel:TilePanel,root:PathBuf,viewport:Option<Rect>}
    impl Drop for Harness{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.root);}}
    impl Harness{
        fn new()->Self{
            let root=std::env::temp_dir().join(format!("gd6c-tile-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));
            std::fs::create_dir_all(root.join("assets")).unwrap();
            let paths=ProjectPaths{root:root.clone()};
            let types=AssetTypeTable{types:[("tileset","tileset"),("tilemap","tilemap"),("texture","png")].into_iter().map(|(id,ext)|AssetTypeDecl{id:id.into(),label:id.into(),extensions:vec![ext.into()],icon:String::new(),color:None}).collect()};
            let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types,max_entries:256}));
            let mut png=std::io::Cursor::new(Vec::new());image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(32,32,image::Rgba([30,100,200,255]))).write_to(&mut png,image::ImageFormat::Png).unwrap();
            let url=ctx.assets_repo().create_file("db://assets","atlas.png",png.get_ref()).unwrap();
            let id=ctx.assets_repo().identity_for_url(&url).unwrap();ctx.refresh_assets();
            let set=TileSet::new(id.clone(),[32,32]);let set_file=files::create(&mut ctx,"Fixture","tileset",&set).unwrap();
            let m=TileMap::new(set_file.id.clone(),[8,4]).unwrap();let map_file=files::create(&mut ctx,"Fixture","tilemap",&m).unwrap();
            let egui=egui::Context::default();let rev=files::texture(&ctx,&id).unwrap().2;
            let tex=egui.load_texture("fixture",egui::ColorImage::from_rgba_unmultiplied([1,1],&[255,255,255,255]),egui::TextureOptions::NEAREST);
            let panel=TilePanel{set:Some(set_file),set_draft:Some(set),map:Some(map_file),atlas:Some(Atlas{texture:tex,rev}),..Default::default()};
            let mut h=Self{ctx,egui,panel,root,viewport:None};h.frame(vec![]);h
        }
        fn frame(&mut self,events:Vec<Event>){
            let ctx=&mut self.ctx;let panel=&mut self.panel;let viewport=&mut self.viewport;
            let original=panel.map.as_ref().unwrap().value.clone();let raw=panel.map.as_ref().unwrap().raw.clone();let set=panel.set.as_ref().unwrap().value.clone();
            let mut output=self.egui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(500.,500.))),events,focused:true,..Default::default()},|ui|{
                let (rect,resp)=ui.allocate_exact_size(vec2(160.,80.),Sense::click_and_drag());*viewport=Some(rect);
                panel.input(ui,&resp,ctx,&set,&original,&raw,Paint{tool:Tool::Brush,tile:1,pattern:[1,1],terrain:1},rect,20.);
            });output.textures_delta.clear();
        }
        fn point(&self,x:u16,y:u16)->Pos2{self.viewport.unwrap().min+vec2(f32::from(x)*20.+10.,f32::from(y)*20.+10.)}
        fn button(&mut self,p:Pos2,pressed:bool){self.frame(vec![Event::PointerMoved(p),Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::default()}]);}
        fn move_to(&mut self,p:Pos2){self.frame(vec![Event::PointerMoved(p)])}
        fn stored(&self)->TileMap{files::load::<TileMap>(&self.ctx,&self.panel.map.as_ref().unwrap().id,"tilemap").unwrap().value}
    }
    #[test]fn actual_pointer_stroke_is_detached_until_release_and_exact_undo(){
        let mut h=Harness::new();let a=h.point(0,0);let b=h.point(5,0);h.move_to(a);h.button(a,true);h.move_to(b);
        assert!(h.panel.stroke.is_some());assert!(h.stored().layers[0].cells.iter().all(|c|c.tile==0));assert_eq!(h.ctx.history.len(),0);
        h.button(b,false);assert_eq!(h.ctx.history.len(),1);assert!(h.stored().layers[0].cells[..6].iter().all(|c|c.tile==1));
        h.ctx.undo();assert!(h.stored().layers[0].cells.iter().all(|c|c.tile==0));h.ctx.redo();assert!(h.stored().layers[0].cells[..6].iter().all(|c|c.tile==1));
    }
    #[test]fn pointer_loss_and_external_source_reject_stroke(){
        let mut h=Harness::new();let a=h.point(0,0);let b=h.point(3,0);h.move_to(a);h.button(a,true);h.move_to(b);h.frame(vec![Event::PointerGone]);h.button(b,false);
        assert_eq!(h.ctx.history.len(),0);
        h.move_to(a);h.button(a,true);h.move_to(b);
        let d=h.panel.map.as_ref().unwrap();let raw=format!("{}\n",d.raw);h.ctx.assets_repo().write_text_checked(&d.url,&d.raw,&raw).unwrap();
        h.button(b,false);assert_eq!(h.ctx.history.len(),0);assert!(h.stored().layers[0].cells.iter().all(|c|c.tile==0));
    }
    #[test]fn logical_cell_hit_has_exclusive_right_bottom(){let rect=Rect::from_min_size(pos2(20.,30.),vec2(80.,40.));assert_eq!(hit(rect,20.,[4,2],pos2(99.,69.)),Some([3,1]));assert!(hit(rect,20.,[4,2],pos2(100.,69.)).is_none());}
}
