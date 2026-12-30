//! Windows UI authoring surface: detached layout, crop, theme and locale.
use crate::{application::ui_authoring as tools,domain::{ui_authoring::{Layout,Mode,Region,Theme,Locale},Vec2,Color},extension::api::{Panel,PanelEnv}};
use egui::{Ui,Color32,Stroke,Rect,Pos2,pos2,vec2,Sense};

#[derive(Clone,Copy,Default,PartialEq,Eq)]
enum Tab{#[default] Layout,Sprite,Controls,Panels,Text,Theme,Locale,Audit}
pub struct UiAuthoringPanel{
    tab:Tab,layout:Layout,review:Option<tools::Review>,status:String,insets:crate::domain::runtime_ui::Insets,atlas:crate::domain::runtime_ui::Atlas,clip:crate::domain::runtime_ui::ClipRect,atlas_preview:u32,control:crate::domain::runtime_ui::Control,panel:crate::domain::runtime_ui::Panel,text:crate::domain::runtime_ui::TextSpec,runtime_language:String,
    texture:Option<egui::TextureHandle>,image:Option<tools::CropSource>,crop:Option<tools::CropAsset>,region:Region,pivot:Vec2,grid:[u32;4],drag:Option<Pos2>,name:String,output_size:Vec2,
    theme:Theme,theme_source:Option<tools::Source>,locale:Locale,locale_source:Option<tools::Source>,language:String,key:String,translation:String,search:String,
}
impl Default for UiAuthoringPanel{
    fn default()->Self{Self{tab:Default::default(),layout:Default::default(),review:None,status:String::new(),insets:crate::domain::runtime_ui::Insets{left:4,right:4,bottom:4,top:4},atlas:Default::default(),clip:Default::default(),atlas_preview:0,control:Default::default(),panel:Default::default(),text:Default::default(),runtime_language:"en".into(),texture:None,image:None,crop:None,region:Region{x:0,y:0,w:1,h:1},pivot:Vec2::new(0.5,0.5),grid:[2,2,0,0],drag:None,name:String::new(),output_size:Vec2::new(100.,100.),theme:Default::default(),theme_source:None,locale:Default::default(),locale_source:None,language:"en".into(),key:String::new(),translation:String::new(),search:String::new()}}
}
fn color(ui:&mut Ui,label:&str,c:&mut Color){ui.label(label);let mut val=Color32::from_rgba_unmultiplied(c.r,c.g,c.b,c.a);if egui::color_picker::color_edit_button_srgba(ui,&mut val,egui::color_picker::Alpha::OnlyBlend).changed(){let [r,g,b,a]=val.to_srgba_unmultiplied();*c=Color::rgba(r,g,b,a);}}
fn number2(ui:&mut Ui,label:&str,value:&mut Vec2,speed:f64){ui.label(label);ui.add(egui::DragValue::new(&mut value.x).speed(speed));ui.add(egui::DragValue::new(&mut value.y).speed(speed));}
impl UiAuthoringPanel{
    fn layout_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.label("Select sibling UI nodes. Preview is detached; Apply bakes local positions and sizes.");
        ui.horizontal_wrapped(|ui|{for (name,w,h) in [("16:9",1280.,720.),("9:16",720.,1280.),("4:3",960.,720.),("Square",720.,720.)]{if ui.button(name).clicked(){self.layout.size=Vec2::new(w,h);self.review=None;}}
            if ui.button("Project design").clicked(){self.layout.size=Vec2::new(env.ctx.profile.project.design_width,env.ctx.profile.project.design_height);self.review=None;}
            if ui.button("Parent size").clicked(){if let Some(parent)=env.ctx.selection.nodes().first().and_then(|id|env.ctx.scene.node(*id)).and_then(|n|n.parent){if let Some(p)=env.ctx.scene.runtime_ui.panels.get(&parent){self.layout.size=Vec2::new(p.width,p.content_height);self.layout.resize_parent=false;self.review=None;}else if let Ok((size,_))=crate::domain::ui_authoring::rect(&env.ctx.scene,parent){self.layout.size=size;self.review=None;}}}
        });
        let before=self.layout;
        ui.horizontal_wrapped(|ui|{number2(ui,"Rect W/H",&mut self.layout.size,1.);ui.checkbox(&mut self.layout.resize_parent,"Resize parent");});
        ui.horizontal_wrapped(|ui|{for (mode,label) in [(Mode::Anchor,"Anchor"),(Mode::Horizontal,"Horizontal"),(Mode::Vertical,"Vertical"),(Mode::Grid,"Grid")]{ui.selectable_value(&mut self.layout.mode,mode,label);}});
        ui.horizontal_wrapped(|ui|{number2(ui,"Margins X/Y",&mut self.layout.margin,1.);ui.label("Gap");ui.add(egui::DragValue::new(&mut self.layout.gap).speed(1.));ui.label("Columns");ui.add(egui::DragValue::new(&mut self.layout.columns).range(1..=128));});
        ui.horizontal(|ui|{ui.checkbox(&mut self.layout.stretch[0],"Stretch X");ui.checkbox(&mut self.layout.stretch[1],"Stretch Y");});
        ui.label("Anchor / cell alignment");for y in [1.,0.5,0.]{ui.horizontal(|ui|{for x in [0.,0.5,1.]{if ui.selectable_label(self.layout.anchor==Vec2::new(x,y),format!("{x:.1}/{y:.1}")).clicked(){self.layout.anchor=Vec2::new(x,y);}}});}
        if before!=self.layout{self.review=None;}
        ui.horizontal(|ui|{
            if ui.button("Preview Layout").clicked(){match tools::preview(env.ctx,&self.layout){Ok(r)=>{self.review=Some(r);self.status="Review detached UI geometry".into();},Err(e)=>{self.review=None;self.status=e;}}}
            if ui.add_enabled(self.review.is_some(),egui::Button::new("Apply (one Undo)")).clicked(){if let Some(r)=&self.review{self.status=match tools::apply(env.ctx,r,&self.layout){Ok(n)=>format!("Applied {n} property edits; Save Scene"),Err(e)=>e};self.review=None;}}
            if ui.button("Cancel").clicked(){self.review=None;}
        });
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(self.review.is_some(),egui::Button::new("Save responsive group")).clicked(){if let Some(review)=&self.review{self.status=tools::save_responsive(env.ctx,review,&self.layout).map(|_|"Saved managed group; Save Scene".into()).unwrap_or_else(|e|e);self.review=None;}}
            if ui.button("Clear selected responsive group").clicked(){self.status=tools::clear_responsive(env.ctx).map(|_|"Cleared selected group".into()).unwrap_or_else(|e|e);self.review=None;}
            ui.label(format!("{} responsive groups",env.ctx.scene.runtime_ui.groups.len()));
            if ui.button("Reset all managed UI metadata").clicked(){self.status=tools::clear_all_runtime_ui(env.ctx).map(|n|format!("Cleared {n} metadata/type edits")).unwrap_or_else(|e|e);self.review=None;}
        });
        if let Some(r)=&self.review{
            let p=&r.plan;let (area,_)=ui.allocate_exact_size(vec2(ui.available_width().max(120.),260.),Sense::hover());let painter=ui.painter_at(area);
            painter.rect_filled(area,4.,Color32::from_gray(23));let scale=(f64::from(area.width()-16.)/p.size.x).min(f64::from(area.height()-16.)/p.size.y) as f32;
            let size=vec2(p.size.x as f32*scale,p.size.y as f32*scale);let frame=Rect::from_center_size(area.center(),size);
            painter.rect_stroke(frame,1.,Stroke::new(1.,Color32::LIGHT_BLUE),egui::StrokeKind::Inside);
            let ox=-p.size.x*p.parent_anchor.x;let oy=-p.size.y*p.parent_anchor.y;
            for item in &p.placements{let min=pos2(frame.left()+(item.min.x-ox) as f32*scale,frame.bottom()-(item.min.y-oy+item.size.y) as f32*scale);let rect=Rect::from_min_size(min,vec2(item.size.x as f32*scale,item.size.y as f32*scale));painter.rect_filled(rect,2.,Color32::from_rgba_unmultiplied(105,200,210,55));painter.rect_stroke(rect,1.,Stroke::new(1.,Color32::LIGHT_GREEN),egui::StrokeKind::Inside);painter.text(rect.center(),egui::Align2::CENTER_CENTER,format!("#{}",item.node.0),egui::FontId::proportional(11.),Color32::WHITE);}
            ui.label(format!("{} placements · {:.1} × {:.1} design units",p.placements.len(),p.size.x,p.size.y));
        }
    }
    fn asset_list(&mut self,ui:&mut Ui,env:&PanelEnv,kind:&str)->Option<(String,String)>{
        ui.horizontal(|ui|{ui.label("Assets search");ui.text_edit_singleline(&mut self.search);});let filter=self.search.to_lowercase();
        let mut selected=None;egui::ScrollArea::vertical().id_salt(("ui-assets",kind)).max_height(130.).show(ui,|ui|{
            for a in env.ctx.assets.iter().filter(|a|!a.is_dir&&!a.editor_only&&a.asset_type==kind&&a.url.to_lowercase().contains(&filter)){if ui.button(&a.url).clicked(){selected=Some((a.uuid.clone(),a.url.clone()));}}
        });selected
    }
    fn sprite_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if let Some((uuid,url))=self.asset_list(ui,env,"texture"){
            match tools::load_image(env.ctx,&uuid,&url){Ok(src)=>{
                let (w,h)=src.image.dimensions();
                let preview=image::DynamicImage::ImageRgba8(src.image.clone()).thumbnail(1024,1024).to_rgba8();
                self.texture=Some(ui.ctx().load_texture(format!("gd11-{uuid}"),egui::ColorImage::from_rgba_unmultiplied([preview.width() as usize,preview.height() as usize],preview.as_raw()),egui::TextureOptions::NEAREST));
                self.region=Region{x:0,y:0,w:w.min(1024),h:h.min(1024)};self.image=Some(src);self.crop=None;self.drag=None;self.status="Select crop using mouse or pixel fields".into();
            },Err(e)=>self.status=e}
        }
        ui.separator();ui.label("Native SpriteFrame nine-slice (selected root Sprites)");
        ui.horizontal_wrapped(|ui|{for (label,n) in [("Left",&mut self.insets.left),("Right",&mut self.insets.right),("Bottom",&mut self.insets.bottom),("Top",&mut self.insets.top)]{ui.label(label);ui.add(egui::DragValue::new(n).range(0..=1024));}});
        ui.horizontal(|ui|{if ui.button("Apply nine-slice").clicked(){self.status=tools::set_slice(env.ctx,Some(self.insets)).map(|n|format!("Applied {n} edits")).unwrap_or_else(|e|e);}if ui.button("Reset SIMPLE").clicked(){self.status=tools::set_slice(env.ctx,None).map(|n|format!("Applied {n} edits")).unwrap_or_else(|e|e);}});
        ui.separator();ui.label("Managed Sprite Atlas Flipbook (selected SIMPLE Sprite)");
        ui.horizontal_wrapped(|ui|{for (label,n,limit) in [("Columns",&mut self.atlas.columns,64),("Rows",&mut self.atlas.rows,64),("First",&mut self.atlas.first,4095),("Count",&mut self.atlas.count,256),("FPS",&mut self.atlas.fps,60)]{ui.label(label);ui.add(egui::DragValue::new(n).range(0..=limit));}ui.checkbox(&mut self.atlas.looped,"Loop");});
        ui.horizontal_wrapped(|ui|{if ui.button("Apply Flipbook").clicked(){self.status=tools::set_atlas(env.ctx,Some(self.atlas)).map(|n|format!("Applied {n} edits; Save Scene")).unwrap_or_else(|e|e);}if ui.button("Remove Flipbook").clicked(){self.status=tools::set_atlas(env.ctx,None).map(|n|format!("Removed {n} edits")).unwrap_or_else(|e|e);}});
        ui.label("Sprite-local rectangular clip (normalized bottom-left)");
        ui.horizontal_wrapped(|ui|{for (label,n) in [("X",&mut self.clip.x),("Y",&mut self.clip.y),("W",&mut self.clip.w),("H",&mut self.clip.h)]{ui.label(label);ui.add(egui::DragValue::new(n).speed(0.01).range(0.0..=1.));}});
        ui.horizontal_wrapped(|ui|{if ui.button("Apply Clip").clicked(){self.status=tools::set_clip(env.ctx,Some(self.clip)).map(|n|format!("Applied {n} edits; Save Scene")).unwrap_or_else(|e|e);}if ui.button("Remove Clip").clicked(){self.status=tools::set_clip(env.ctx,None).map(|n|format!("Removed {n} edits")).unwrap_or_else(|e|e);}ui.label(format!("{} flipbooks · {} clips",env.ctx.scene.runtime_ui.flipbooks.len(),env.ctx.scene.runtime_ui.clips.len()));});
        let Some(src)=&self.image else{return};let (w,h)=src.image.dimensions();
        ui.label(format!("{} · {w} × {h} px",src.source.url));
        if self.atlas.validate(w,h).is_ok()&&self.clip.validate().is_ok(){
            self.atlas_preview=self.atlas_preview.min(self.atlas.count-1);
            ui.horizontal(|ui|{ui.label("Atlas draft frame");ui.add(egui::Slider::new(&mut self.atlas_preview,0..=self.atlas.count-1));});
            if let Some(texture)=&self.texture{
                let cell=self.atlas.first+self.atlas_preview;let cols=self.atlas.columns as f32;let rows=self.atlas.rows as f32;
                let u=(cell%self.atlas.columns) as f32/cols;let v=(cell/self.atlas.columns) as f32/rows;
                let (r,_)=ui.allocate_exact_size(vec2(160.,96.),Sense::hover());let painter=ui.painter_at(r);
                painter.rect_filled(r,0.,Color32::from_gray(25));
                let c=self.clip;let rect=Rect::from_min_max(pos2(r.left()+r.width()*c.x as f32,r.bottom()-r.height()*(c.y+c.h) as f32),pos2(r.left()+r.width()*(c.x+c.w) as f32,r.bottom()-r.height()*c.y as f32));
                let uv=Rect::from_min_max(pos2(u+c.x as f32/cols,v+(1.-c.y-c.h) as f32/rows),pos2(u+(c.x+c.w) as f32/cols,v+(1.-c.y) as f32/rows));
                painter.image(texture.id(),rect,uv,Color32::WHITE);painter.rect_stroke(rect,0.,Stroke::new(1.,Color32::YELLOW),egui::StrokeKind::Inside);
                ui.label("Detached draft preview of loaded atlas + clip; Apply writes metadata only.");
            }
        }

        if let Some(texture)=&self.texture{
            let scale=(ui.available_width().max(80.)/w as f32).min(260./h as f32);
            let(rect,response)=ui.allocate_exact_size(vec2(w as f32*scale,h as f32*scale),Sense::click_and_drag());
            let painter=ui.painter_at(rect);painter.image(texture.id(),rect,Rect::from_min_max(pos2(0.,0.),pos2(1.,1.)),Color32::WHITE);
            if self.region.validate(w,h).is_ok(){let r=Rect::from_min_size(rect.min+vec2(self.region.x as f32*scale,self.region.y as f32*scale),vec2(self.region.w as f32*scale,self.region.h as f32*scale));painter.rect_stroke(r,0.,Stroke::new(2.,Color32::YELLOW),egui::StrokeKind::Inside);let pivot=r.min+vec2(r.width()*self.pivot.x as f32,r.height()*(1.-self.pivot.y as f32));painter.circle_stroke(pivot,5.,Stroke::new(2.,Color32::LIGHT_BLUE));}
            if response.drag_started(){self.drag=response.interact_pointer_pos();}
            if (response.dragged()||response.drag_stopped())&&let (Some(a),Some(b))=(self.drag,response.interact_pointer_pos()){
                let a=(a-rect.min)/scale;let b=(b-rect.min)/scale;let x=a.x.min(b.x).floor().clamp(0.,(w-1) as f32) as u32;let y=a.y.min(b.y).floor().clamp(0.,(h-1) as f32) as u32;
                let right=a.x.max(b.x).ceil().clamp((x+1) as f32,w as f32) as u32;let bottom=a.y.max(b.y).ceil().clamp((y+1) as f32,h as f32) as u32;self.region=Region{x,y,w:right-x,h:bottom-y};
            }
            if response.drag_stopped(){self.drag=None;}
        }
        ui.horizontal_wrapped(|ui|{for (label,n) in [("X",&mut self.region.x),("Y",&mut self.region.y),("W",&mut self.region.w),("H",&mut self.region.h)]{ui.label(label);ui.add(egui::DragValue::new(n).range(0..=4096));}});
        ui.horizontal_wrapped(|ui|{for (label,n) in ["Cols","Rows","Col","Row"].into_iter().zip(&mut self.grid){ui.label(label);ui.add(egui::DragValue::new(n).range(0..=128));}if ui.button("Select atlas grid cell").clicked(){match Region::cell(w,h,self.grid[0],self.grid[1],self.grid[2],self.grid[3]){Ok(region)=>self.region=region,Err(e)=>self.status=e}}});
        ui.horizontal(|ui|{ui.label("Pivot X/Y");ui.add(egui::Slider::new(&mut self.pivot.x,0.0..=1.));ui.add(egui::Slider::new(&mut self.pivot.y,0.0..=1.));});
        ui.horizontal(|ui|{ui.text_edit_singleline(&mut self.name);if ui.button("Export new PNG").clicked(){match tools::export_crop(env.ctx,src,self.region,self.pivot,&self.name){Ok(crop)=>{self.output_size=crop.size;self.status=format!("Created {}",crop.source.url);self.crop=Some(crop);},Err(e)=>self.status=e}}});
        if let Some(crop)=&self.crop{ui.label(format!("Exported {}",crop.source.url));ui.horizontal(|ui|{number2(ui,"Sprite size",&mut self.output_size,1.);if ui.button("Assign to selected SIMPLE Sprites").clicked(){self.status=match tools::assign_crop(env.ctx,crop,Some(self.output_size)){Ok(n)=>format!("Assigned {n} property edits; Save Scene"),Err(e)=>e};}});}
    }
    fn controls_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        use crate::domain::runtime_ui::ControlKind;
        ui.label("Select active root Sprite(s). Orthographic Camera, unit scale, no TRS animation; input uses managed V2.");
        ui.horizontal_wrapped(|ui|{for (kind,label) in [(ControlKind::Button,"Button"),(ControlKind::Toggle,"Toggle"),(ControlKind::Slider,"Slider")]{ui.selectable_value(&mut self.control.kind,kind,label);}ui.checkbox(&mut self.control.enabled,"Enabled");});
        ui.horizontal(|ui|{ui.label("Tab order");ui.add(egui::DragValue::new(&mut self.control.tab_order).range(0..=65535));});
        if self.control.kind==ControlKind::Toggle{ui.checkbox(&mut self.control.checked,"Initially checked");}
        if self.control.kind==ControlKind::Slider{ui.horizontal_wrapped(|ui|{ui.label("Initial %");ui.add(egui::Slider::new(&mut self.control.value,0..=100));ui.label("Step %");ui.add(egui::DragValue::new(&mut self.control.step).range(1..=100));});}
        ui.horizontal_wrapped(|ui|{
            if ui.button("Read selected control").clicked(){if let Some(c)=env.ctx.selection.nodes().first().and_then(|id|env.ctx.scene.runtime_ui.controls.get(id)){self.control=*c;self.status="Loaded draft".into();}else{self.status="No managed control selected".into();}}
            if ui.button("Apply Control").clicked(){self.status=tools::set_control(env.ctx,Some(self.control)).map(|n|format!("Applied {n} edits; Save Scene")).unwrap_or_else(|e|e);}
            if ui.button("Remove Control").clicked(){self.status=tools::set_control(env.ctx,None).map(|n|format!("Removed {n} edits")).unwrap_or_else(|e|e);}
        });
        ui.separator();ui.strong("Focus order (ties follow sibling order)");
        let mut controls=env.ctx.scene.runtime_ui.controls.iter().collect::<Vec<_>>();controls.sort_by_key(|(id,c)|(c.tab_order,env.ctx.scene.node(env.ctx.scene.root).and_then(|n|n.children.iter().position(|x|x==*id)).unwrap_or(usize::MAX)));
        for (id,c) in controls{let name=env.ctx.scene.node(*id).map_or("<missing>",|n|n.name.as_str());ui.label(format!("{} · {} · {:?}{}",c.tab_order,name,c.kind,if c.enabled{""}else{" [disabled]"}));}
        ui.weak("Game View: click to capture; Tab / Shift+Tab; arrows; Enter / Space. Runtime values appear in Remote Inspector. No automatic scene writes.");
    }
    fn panels_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.label("Select empty Node(s) under root or existing Panel. Put Sprite leaves and nested panels beneath it.");
        ui.horizontal_wrapped(|ui|{for (label,n) in [("Width",&mut self.panel.width),("Height",&mut self.panel.height),("Content height",&mut self.panel.content_height),("Initial Y",&mut self.panel.offset),("Wheel step",&mut self.panel.step)]{ui.label(label);ui.add(egui::DragValue::new(n).speed(1.).range(0.0..=8192.));}});
        ui.horizontal_wrapped(|ui|{
            if ui.button("Read selected panel").clicked(){if let Some(p)=env.ctx.selection.nodes().first().and_then(|id|env.ctx.scene.runtime_ui.panels.get(id)){self.panel=*p;self.status="Loaded panel draft".into();}else{self.status="No panel selected".into();}}
            if ui.button("Apply Panel").clicked(){self.status=tools::set_panel(env.ctx,Some(self.panel)).map(|n|format!("Applied {n} edits; Save Scene")).unwrap_or_else(|e|e);}
            if ui.button("Remove Panel").clicked(){self.status=tools::set_panel(env.ctx,None).map(|n|format!("Removed {n} edits")).unwrap_or_else(|e|e);}
        });
        if self.panel.validate().is_ok(){
            let (r,_)=ui.allocate_exact_size(vec2(200.,160.),Sense::hover());let painter=ui.painter_at(r);painter.rect_filled(r,2.,Color32::from_gray(26));
            let scale=(180./self.panel.width).min(140./self.panel.content_height) as f32;
            let content=Rect::from_min_size(r.min+vec2(10.,10.),vec2(self.panel.width as f32*scale,self.panel.content_height as f32*scale));
            let viewport=Rect::from_min_size(content.min+vec2(0.,self.panel.offset as f32*scale),vec2(content.width(),self.panel.height as f32*scale));
            painter.rect_stroke(content,0.,Stroke::new(1.,Color32::GRAY),egui::StrokeKind::Inside);painter.rect_filled(viewport,0.,Color32::from_rgba_unmultiplied(60,175,145,70));painter.rect_stroke(viewport,0.,Stroke::new(2.,Color32::LIGHT_GREEN),egui::StrokeKind::Inside);
            ui.label(format!("Scroll range {:.0}",self.panel.content_height-self.panel.height));
        }
        for (id,p) in &env.ctx.scene.runtime_ui.panels{ui.label(format!("{} · {} × {} / {}",env.ctx.scene.node(*id).map_or("<missing>",|n|n.name.as_str()),p.width,p.height,p.content_height));}
        ui.weak("Use Layout > Parent size to bake content. Wheel in captured Game View scrolls the deepest visible Panel; offscreen descendants are clipped.");
    }
    fn text_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        use crate::domain::runtime_ui::{TextKind,TextFamily};
        ui.label("Select SIMPLE Sprite carrier. Text uses separate runtime raster; no native Label/EditBox component required.");
        ui.horizontal(|ui|{ui.selectable_value(&mut self.text.kind,TextKind::Label,"Label");ui.selectable_value(&mut self.text.kind,TextKind::Input,"Text Input");});
        ui.label("Value / fallback");if self.text.kind==TextKind::Label{ui.text_edit_multiline(&mut self.text.value);}else{ui.text_edit_singleline(&mut self.text.value);ui.horizontal(|ui|{ui.label("Placeholder");ui.text_edit_singleline(&mut self.text.placeholder);ui.label("Max chars");ui.add(egui::DragValue::new(&mut self.text.max_chars).range(1..=256));});self.text.wrap=false;self.text.translations.clear();}
        ui.horizontal_wrapped(|ui|{for (f,label) in [(TextFamily::Sans,"Sans"),(TextFamily::Serif,"Serif"),(TextFamily::Mono,"Mono")]{ui.selectable_value(&mut self.text.family,f,label);}ui.label("Font px");ui.add(egui::DragValue::new(&mut self.text.font_size).range(8..=256));for (a,label) in [(0,"Left"),(1,"Center"),(2,"Right")]{ui.selectable_value(&mut self.text.align,a,label);}if self.text.kind==TextKind::Label{ui.checkbox(&mut self.text.wrap,"Wrap");}});
        ui.weak("System font stack with generic fallback. Glyph availability depends on runtime host.");
        if self.text.kind==TextKind::Label{
            if let Some((uuid,url))=self.asset_list(ui,env,"uilocale"){match tools::load_document::<Locale>(env.ctx,&uuid,&url,"uilocale").and_then(|(s,l)|{l.validate()?;Ok((s,l))}){Ok((s,l))=>{self.locale=l;self.locale_source=Some(s);},Err(e)=>self.status=e}}
            ui.horizontal_wrapped(|ui|{ui.label("Locale key");ui.text_edit_singleline(&mut self.key);if ui.button("Copy translations").clicked(){match tools::text_translations(env.ctx,&self.locale,self.locale_source.as_ref(),&self.key){Ok(v)=>{self.text.translations=v;self.status="Copied locale draft; Apply text to bind".into();},Err(e)=>self.status=e}}if ui.button("Clear translations").clicked(){self.text.translations.clear();}});
            ui.label(format!("{} languages · fallback uses authored value",self.text.translations.len()));
        }
        let preview=self.text.translations.get(&self.runtime_language).unwrap_or(&self.text.value);
        ui.label(egui::RichText::new(if preview.is_empty(){&self.text.placeholder}else{preview}).size(self.text.font_size.min(64) as f32));
        ui.horizontal_wrapped(|ui|{
            if ui.button("Read selected text").clicked(){if let Some(t)=env.ctx.selection.nodes().first().and_then(|id|env.ctx.scene.runtime_ui.texts.get(id)){self.text=t.clone();}}
            if ui.button("Apply Text").clicked(){self.status=tools::set_text(env.ctx,Some(self.text.clone())).map(|n|format!("Applied {n} edits; Save Scene")).unwrap_or_else(|e|e);}
            if ui.button("Remove Text").clicked(){self.status=tools::set_text(env.ctx,None).map(|n|format!("Removed {n} edits")).unwrap_or_else(|e|e);}
        });
        ui.separator();ui.strong("Runtime localization");
        ui.horizontal_wrapped(|ui|{ui.text_edit_singleline(&mut self.runtime_language);
            if ui.button("Set default language").clicked(){self.status=tools::set_language(env.ctx,&self.runtime_language).map(|_|"Default locale set; Save Scene".into()).unwrap_or_else(|e|e);}
            if ui.button("Bind selected Button to language").clicked(){self.status=tools::set_locale_switch(env.ctx,Some(&self.runtime_language)).map(|_|"Language switch bound; Save Scene".into()).unwrap_or_else(|e|e);}
            if ui.button("Remove switch").clicked(){self.status=tools::set_locale_switch(env.ctx,None).map(|_|"Switch removed".into()).unwrap_or_else(|e|e);}
        });
        ui.label(format!("Active authored language: {}",env.ctx.scene.runtime_ui.language.as_deref().unwrap_or("en")));
    }
    fn theme_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if let Some((uuid,url))=self.asset_list(ui,env,"uitheme"){match tools::load_document::<Theme>(env.ctx,&uuid,&url,"uitheme").and_then(|(s,t)|{t.validate()?;Ok((s,t))}){Ok((s,t))=>{self.theme=t;self.theme_source=Some(s);},Err(e)=>self.status=e}}
        ui.horizontal_wrapped(|ui|{color(ui,"Sprite tint",&mut self.theme.sprite);color(ui,"Text color",&mut self.theme.text);});
        ui.horizontal_wrapped(|ui|{ui.label("Font size");ui.add(egui::DragValue::new(&mut self.theme.font_size).range(1.0..=512.));ui.label("Line height");ui.add(egui::DragValue::new(&mut self.theme.line_height).range(1.0..=1024.));});
        ui.horizontal_wrapped(|ui|{for (i,l) in ["Left","Center","Right"].into_iter().enumerate(){ui.selectable_value(&mut self.theme.align,i as i64,l);}for (i,l) in ["None","Clamp","Shrink","Resize height"].into_iter().enumerate(){ui.selectable_value(&mut self.theme.overflow,i as i64,l);}});
        ui.label(egui::RichText::new("Theme preview").size(self.theme.font_size.min(64.) as f32).color(Color32::from_rgba_unmultiplied(self.theme.text.r,self.theme.text.g,self.theme.text.b,self.theme.text.a)));
        ui.horizontal_wrapped(|ui|{ui.text_edit_singleline(&mut self.name);if ui.button("Save new .uitheme").clicked(){self.status=tools::save_theme(env.ctx,&self.name,&self.theme).unwrap_or_else(|e|e);}if ui.button("Apply to selected Sprite / Label").clicked(){self.status=tools::apply_theme(env.ctx,&self.theme,self.theme_source.as_ref()).map(|n|format!("Applied {n} property edits")).unwrap_or_else(|e|e);}if ui.button("New draft").clicked(){self.theme=Theme::default();self.theme_source=None;}});
    }
    fn locale_ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if let Some((uuid,url))=self.asset_list(ui,env,"uilocale"){match tools::load_document::<Locale>(env.ctx,&uuid,&url,"uilocale").and_then(|(s,l)|{l.validate()?;Ok((s,l))}){Ok((s,l))=>{self.locale=l;self.locale_source=Some(s);},Err(e)=>self.status=e}}
        ui.horizontal(|ui|{ui.label("Language");ui.text_edit_singleline(&mut self.language);ui.label("Key");ui.text_edit_singleline(&mut self.key);});ui.text_edit_multiline(&mut self.translation);
        if ui.button("Set translation in draft").clicked(){let mut next=self.locale.clone();next.entries.entry(self.language.clone()).or_default().insert(self.key.clone(),self.translation.clone());match next.validate(){Ok(())=>self.locale=next,Err(e)=>self.status=e}}
        if let Ok(text)=self.locale.text(&self.language,&self.key){ui.label(format!("Preview: {text}"));}
        ui.horizontal_wrapped(|ui|{ui.text_edit_singleline(&mut self.name);if ui.button("Save new .uilocale").clicked(){self.status=tools::save_locale(env.ctx,&self.name,&self.locale).unwrap_or_else(|e|e);}if ui.button("Apply translated text").clicked(){self.status=tools::apply_locale(env.ctx,&self.locale,self.locale_source.as_ref(),&self.language,&self.key).map(|n|format!("Applied {n} property edits")).unwrap_or_else(|e|e);}if ui.button("New draft").clicked(){self.locale=Locale::default();self.locale_source=None;}});
        ui.label("Static language snapshot; no automatic fallback or runtime language switch.");
    }
}
impl Panel for UiAuthoringPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.heading("UI Authoring");
        if env.ctx.asset_identity_busy()||env.ctx.prefab_edit_url().is_some(){ui.label("Stop runtime/build and exit Prefab Stage.");return}
        ui.horizontal_wrapped(|ui|{for (t,label) in [(Tab::Layout,"Canvas Layout"),(Tab::Sprite,"Sprite Editor"),(Tab::Controls,"Controls"),(Tab::Panels,"Scroll Panels"),(Tab::Text,"Text / Locale"),(Tab::Theme,"Theme"),(Tab::Locale,"Localization"),(Tab::Audit,"Audit")]{if ui.selectable_label(self.tab==t,label).clicked(){self.tab=t;self.search.clear();}}});
        ui.label(&self.status);egui::ScrollArea::vertical().id_salt("ui-authoring").show(ui,|ui|match self.tab{Tab::Layout=>self.layout_ui(ui,env),Tab::Sprite=>self.sprite_ui(ui,env),Tab::Controls=>self.controls_ui(ui,env),Tab::Panels=>self.panels_ui(ui,env),Tab::Text=>self.text_ui(ui,env),Tab::Theme=>self.theme_ui(ui,env),Tab::Locale=>self.locale_ui(ui,env),Tab::Audit=>{ui.label("Advisory authoring audit (not device accessibility/focus qualification)");for issue in tools::audit(&env.ctx.scene){ui.label(issue);}}});
    }
}
