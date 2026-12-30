//! Explicit authoring commands and checked resource snapshots; no implicit file writes.
use crate::domain::{ui_authoring::{Layout,LayoutPlan,Theme,Locale,Region},Scene,NodeId,Vec2,Value};
use super::{EditorContext,commands::{Batch,Command,SetProperty,SetNodeField,NodeField}};
pub struct Review {pub graph:Scene,pub epoch:u64,pub history:u64,pub selected:Vec<NodeId>,pub plan:LayoutPlan}
fn idle(ctx:&EditorContext)->Result<(),String>{if ctx.asset_identity_busy()||ctx.prefab_edit_url().is_some(){Err("UI authoring requires idle scene stage".into())}else{Ok(())}}
pub fn preview(ctx:&EditorContext,draft:&Layout)->Result<Review,String>{
    idle(ctx)?;let selected=ctx.selection.nodes().to_vec();
    if selected.iter().any(|id|ctx.editor_subtree_locked(*id)){return Err("Unlock selected UI nodes".into())}
    let plan=draft.compute(&ctx.scene,&selected)?;
    if plan.resize_parent&&ctx.editor_subtree_locked(plan.parent){return Err("Unlock parent hierarchy before resizing".into())}
    Ok(Review{graph:ctx.scene.clone(),epoch:ctx.scene_document_epoch(),history:ctx.history.version(),selected,plan})
}
pub fn apply(ctx:&mut EditorContext,review:&Review,draft:&Layout)->Result<usize,String>{
    let current=preview(ctx,draft)?;
    if current.epoch!=review.epoch||current.history!=review.history||current.graph!=review.graph||current.selected!=review.selected||current.plan!=review.plan{return Err("Layout changed; refresh preview".into())}
    let plan=&review.plan;let mut commands:Vec<Box<dyn Command>>=vec![];
    if plan.resize_parent{let c=ctx.scene.node(plan.parent).and_then(|n|n.component("cc.UITransform")).ok_or("Missing parent UITransform")?;if c.get("contentSize")!=Some(&Value::Vec2(plan.size)){commands.push(Box::new(SetProperty::new(plan.parent,c.id,"contentSize",Value::Vec2(plan.size))));}}
    for p in &plan.placements{
        let n=ctx.scene.node(p.node).ok_or("Missing child")?;let c=n.component("cc.UITransform").ok_or("Missing UITransform")?;
        if n.position!=p.position{commands.push(Box::new(SetNodeField::new(p.node,NodeField::Position(p.position))));}
        if c.get("contentSize")!=Some(&Value::Vec2(p.size)){commands.push(Box::new(SetProperty::new(p.node,c.id,"contentSize",Value::Vec2(p.size))));}
    }
    let count=commands.len();if count>0&&!ctx.execute(Box::new(Batch::new("Bake UI Layout",commands))){return Err("UI layout rejected".into())}Ok(count)
}
const RESOURCE_LIMIT:u64=512*1024;const IMAGE_LIMIT:u64=8*1024*1024;const PNG_LIMIT:usize=4*1024*1024;
#[derive(Clone)]
pub struct Source{pub uuid:String,pub url:String,pub kind:String,pub bytes:Vec<u8>}
fn exact(ctx:&EditorContext,uuid:&str,url:&str,kind:&str,limit:u64)->Result<crate::domain::asset::AssetInfo,String>{
    let mut all=ctx.assets_repo().scan()?.into_iter().filter(|a|a.uuid==uuid);
    let a=all.next().filter(|a|a.url==url&&a.asset_type==kind&&!a.is_dir&&!a.editor_only&&a.size<=limit).ok_or("Source missing, moved, unsupported or over budget")?;
    if all.next().is_some(){return Err("Duplicate asset identity".into())}Ok(a)
}
pub fn read(ctx:&EditorContext,uuid:&str,url:&str,kind:&str,limit:u64)->Result<Source,String>{
    idle(ctx)?;exact(ctx,uuid,url,kind,limit)?;
    let bytes=ctx.assets_repo().read_resource_bytes(url,limit)?;if bytes.len() as u64>limit{return Err("Source byte budget exceeded".into())}
    Ok(Source{uuid:uuid.into(),url:url.into(),kind:kind.into(),bytes})
}
impl Source{
    pub fn fresh(&self,ctx:&EditorContext,limit:u64)->Result<(),String>{
        let current=read(ctx,&self.uuid,&self.url,&self.kind,limit)?;
        if current.bytes!=self.bytes{return Err("Source changed; reopen preview".into())}Ok(())
    }
    pub fn parse<T:serde::de::DeserializeOwned>(&self)->Result<T,String>{serde_json::from_slice(&self.bytes).map_err(|e|e.to_string())}
}
pub fn load_document<T:serde::de::DeserializeOwned>(ctx:&EditorContext,uuid:&str,url:&str,kind:&str)->Result<(Source,T),String>{let source=read(ctx,uuid,url,kind,RESOURCE_LIMIT)?;let document=source.parse()?;Ok((source,document))}
fn filename(stem:&str,ext:&str)->Result<String,String>{
    if stem.is_empty()||stem.len()>64||!stem.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-')){return Err("Filename: ASCII letters, digits, _ or - (1–64)".into())}
    let upper=stem.to_ascii_uppercase();
    if ["CON","PRN","AUX","NUL"].contains(&upper.as_str())||upper.len()==4&&(upper.starts_with("COM")||upper.starts_with("LPT"))&&upper.as_bytes()[3].is_ascii_digit(){return Err("Reserved Windows filename".into())}
    Ok(format!("{stem}.{ext}"))
}
fn save<T:serde::Serialize>(ctx:&mut EditorContext,stem:&str,ext:&str,value:&T)->Result<String,String>{
    idle(ctx)?;let bytes=serde_json::to_vec_pretty(value).map_err(|e|e.to_string())?;if bytes.len() as u64>RESOURCE_LIMIT{return Err("Resource exceeds byte budget".into())}
    let url=ctx.assets_repo().create_file("db://assets",&filename(stem,ext)?,&bytes)?;ctx.refresh_assets();Ok(url)
}
pub fn save_theme(ctx:&mut EditorContext,stem:&str,theme:&Theme)->Result<String,String>{theme.validate()?;save(ctx,stem,"uitheme",theme)}
pub fn save_locale(ctx:&mut EditorContext,stem:&str,locale:&Locale)->Result<String,String>{locale.validate()?;save(ctx,stem,"uilocale",locale)}
fn selected(ctx:&EditorContext)->Result<Vec<NodeId>,String>{
    idle(ctx)?;let ids=ctx.selection.nodes().to_vec();if ids.is_empty()||ids.len()>128{return Err("Select 1–128 UI nodes".into())}
    for &id in &ids{let n=ctx.scene.node(id).ok_or("Missing selection")?;if n.prefab.is_some()||ctx.editor_subtree_locked(id){return Err("Unlock selection; no linked prefab edits".into())}}
    Ok(ids)
}
fn field(commands:&mut Vec<Box<dyn Command>>,node:NodeId,c:&crate::domain::Component,name:&str,value:Value){
    if c.get(name)!=Some(&value){commands.push(Box::new(SetProperty::new(node,c.id,name,value)));}
}
fn commit(ctx:&mut EditorContext,label:&str,commands:Vec<Box<dyn Command>>)->Result<usize,String>{let n=commands.len();if n>0&&!ctx.execute(Box::new(Batch::new(label,commands))){return Err("UI command rejected".into())}Ok(n)}
pub fn apply_theme(ctx:&mut EditorContext,theme:&Theme,source:Option<&Source>)->Result<usize,String>{
    theme.validate()?;if let Some(source)=source{if source.kind!="uitheme"{return Err("Wrong theme source".into())}source.fresh(ctx,RESOURCE_LIMIT)?;}
    let ids=selected(ctx)?;let mut commands=vec![];
    for id in ids{let n=ctx.scene.node(id).ok_or("Missing target")?;let mut found=false;
        if let Some(c)=n.component("cc.Sprite"){found=true;field(&mut commands,id,c,"color",Value::Color(theme.sprite));}
        if let Some(c)=n.component("cc.Label"){found=true;field(&mut commands,id,c,"color",Value::Color(theme.text));field(&mut commands,id,c,"fontSize",Value::Float(theme.font_size));field(&mut commands,id,c,"lineHeight",Value::Float(theme.line_height));field(&mut commands,id,c,"horizontalAlign",Value::Enum(theme.align));field(&mut commands,id,c,"overflow",Value::Enum(theme.overflow));}
        if !found{return Err("Every selected node needs Sprite or Label".into())}
    }
    commit(ctx,"Apply UI Theme",commands)
}
pub fn apply_locale(ctx:&mut EditorContext,locale:&Locale,source:Option<&Source>,lang:&str,key:&str)->Result<usize,String>{
    let text=locale.text(lang,key)?.to_owned();if let Some(source)=source{if source.kind!="uilocale"{return Err("Wrong locale source".into())}source.fresh(ctx,RESOURCE_LIMIT)?;}
    let ids=selected(ctx)?;let mut commands=vec![];
    for id in ids{let n=ctx.scene.node(id).ok_or("Missing target")?;let c=n.component("cc.Label").or_else(||n.component("cc.RichText")).ok_or("Every selected node needs Label or RichText")?;field(&mut commands,id,c,"string",Value::String(text.clone()));}
    commit(ctx,"Apply localized text",commands)
}
pub struct CropSource{pub source:Source,pub image:image::RgbaImage}
pub fn load_image(ctx:&EditorContext,uuid:&str,url:&str)->Result<CropSource,String>{
    let source=read(ctx,uuid,url,"texture",IMAGE_LIMIT)?;
    let image=decode_image(&source.bytes)?;
    Ok(CropSource{source,image})
}
fn decode_image(bytes:&[u8])->Result<image::RgbaImage,String>{
    let format=image::guess_format(bytes).map_err(|_|"Invalid image")?;
    if !matches!(format,image::ImageFormat::Png|image::ImageFormat::Jpeg){return Err("Sprite Editor supports PNG/JPEG".into())}
    let mut reader=image::ImageReader::with_format(std::io::Cursor::new(bytes),format);let mut limits=image::Limits::default();limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(80*1024*1024);reader.limits(limits);
    reader.decode().map(|i|i.to_rgba8()).map_err(|e|e.to_string())
}
pub fn crop_bytes(image:&image::RgbaImage,region:Region)->Result<Vec<u8>,String>{
    region.validate(image.width(),image.height())?;if region.w>1024||region.h>1024{return Err("Managed Sprite crop limit is 1024×1024".into())}
    let crop=image::imageops::crop_imm(image,region.x,region.y,region.w,region.h).to_image();
    let mut bytes=std::io::Cursor::new(Vec::new());image::DynamicImage::ImageRgba8(crop).write_to(&mut bytes,image::ImageFormat::Png).map_err(|e|e.to_string())?;
    let bytes=bytes.into_inner();if bytes.len()>PNG_LIMIT{return Err("Generated PNG exceeds managed Sprite budget".into())}Ok(bytes)
}
pub struct CropAsset{pub source:Source,pub size:Vec2,pub pivot:Vec2}
pub fn export_crop(ctx:&mut EditorContext,review:&CropSource,region:Region,pivot:Vec2,stem:&str)->Result<CropAsset,String>{
    review.source.fresh(ctx,IMAGE_LIMIT)?;if ![pivot.x,pivot.y].into_iter().all(|x|(0.0..=1.).contains(&x)){return Err("Pivot must be 0..1".into())}
    let bytes=crop_bytes(&decode_image(&review.source.bytes)?,region)?;
    let url=ctx.assets_repo().create_file("db://assets",&filename(stem,"png")?,&bytes)?;
    ctx.refresh_assets();let uuid=ctx.assets_repo().identity_for_url(&url)?;let source=read(ctx,&uuid,&url,"texture",PNG_LIMIT as u64)?;
    if source.bytes!=bytes{return Err("Created PNG differs from review".into())}Ok(CropAsset{source,size:Vec2::new(f64::from(region.w),f64::from(region.h)),pivot})
}
pub fn assign_crop(ctx:&mut EditorContext,crop:&CropAsset,size:Option<Vec2>)->Result<usize,String>{
    crop.source.fresh(ctx,PNG_LIMIT as u64)?;
    if crop.source.kind!="texture"||!crop.source.url.to_ascii_lowercase().ends_with(".png")||image::guess_format(&crop.source.bytes).ok()!=Some(image::ImageFormat::Png){return Err("Expected exported PNG asset".into())}
    let verified=decode_image(&crop.source.bytes)?;if verified.width()>1024||verified.height()>1024||crop.size!=Vec2::new(f64::from(verified.width()),f64::from(verified.height())){return Err("Exported crop geometry changed".into())}
    let ids=selected(ctx)?;let size=size.unwrap_or(crop.size);
    if ![size.x,size.y].into_iter().all(|n|n.is_finite()&&n>0.&&n<=4096.)||![crop.pivot.x,crop.pivot.y].into_iter().all(|n|(0.0..=1.).contains(&n)){return Err("Invalid Sprite size or pivot".into())}
    let mut commands=vec![];
    for id in ids{let n=ctx.scene.node(id).ok_or("Missing Sprite")?;let sprite=n.component("cc.Sprite").ok_or("Every target needs Sprite")?;let c=n.component("cc.UITransform").ok_or("Every target needs UITransform")?;
        if sprite.get("type")!=Some(&Value::Enum(0)){return Err("Only SIMPLE Sprite supports this crop; no implicit type conversion".into())}
        field(&mut commands,id,sprite,"spriteFrame",Value::Asset(Some(crop.source.uuid.clone())));field(&mut commands,id,sprite,"sizeMode",Value::Enum(0));field(&mut commands,id,c,"contentSize",Value::Vec2(size));field(&mut commands,id,c,"anchorPoint",Value::Vec2(crop.pivot));
    }
    commit(ctx,"Assign cropped Sprite",commands)
}
pub fn audit(scene:&Scene)->Vec<String>{
    let mut out=vec![];
    for n in scene.nodes(){
        if out.len()>=128{break}
        if n.component("cc.Button").is_some()&&crate::domain::ui_authoring::rect(scene,n.id).is_ok_and(|(size,_)|size.x<44.||size.y<44.){out.push(format!("{} #{}: touch target below 44 design units",n.name,n.id.0));}
        if let Some(c)=n.component("cc.Label"){if !matches!(c.get("string"),Some(Value::String(s)) if !s.trim().is_empty()){out.push(format!("{} #{}: empty text",n.name,n.id.0));}}
    }out
}

// Live UI metadata edits use one undoable command, including Sprite type conversion.
struct EditRuntimeUi{before:crate::domain::runtime_ui::RuntimeUi,after:crate::domain::runtime_ui::RuntimeUi}
impl Command for EditRuntimeUi{
    fn label(&self)->String{"Edit Managed UI".into()}
    fn apply(&mut self,scene:&mut Scene)->Result<(),String>{if scene.runtime_ui!=self.before{return Err("Managed UI changed".into())}self.after.validate(scene)?;scene.runtime_ui=self.after.clone();Ok(())}
    fn revert(&mut self,scene:&mut Scene){scene.runtime_ui=self.before.clone();}
    fn check_editor_lock(&self,_:&Scene,locked:&dyn Fn(NodeId)->bool)->Result<(),String>{let a=self.before.targets();let b=self.after.targets();if a.union(&b).any(|id|locked(*id)){Err("Unlock managed UI targets first".into())}else{Ok(())}}
    fn as_any(&self)->&dyn std::any::Any{self}
}
pub fn save_responsive(ctx:&mut EditorContext,review:&Review,draft:&Layout)->Result<(),String>{
    let current=preview(ctx,draft)?;if current.epoch!=review.epoch||current.history!=review.history||current.graph!=review.graph||current.selected!=review.selected||current.plan!=review.plan{return Err("Layout changed; refresh preview".into())}
    let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    let ids:Vec<_>=review.plan.placements.iter().map(|p|p.node).collect();
    if after.groups.iter().any(|g|g.targets.iter().any(|id|ids.contains(id))&&g.targets!=ids){return Err("Clear existing overlapping responsive group first".into())}
    after.groups.retain(|g|g.targets!=ids);
    after.groups.push(crate::domain::runtime_ui::Group{layout:*draft,targets:ids});after.validate(&ctx.scene)?;
    if !ctx.execute(Box::new(EditRuntimeUi{before,after})){return Err("Responsive group rejected".into())}Ok(())
}
pub fn clear_responsive(ctx:&mut EditorContext)->Result<(),String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();after.groups.retain(|g|!g.targets.iter().any(|id|ids.contains(id)));
    if after==before{return Ok(())}if !ctx.execute(Box::new(EditRuntimeUi{before,after})){return Err("Clear responsive group rejected".into())}Ok(())
}
pub fn set_slice(ctx:&mut EditorContext,insets:Option<crate::domain::runtime_ui::Insets>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();let mut commands:Vec<Box<dyn Command>>=vec![];
    for id in ids{
        let n=ctx.scene.node(id).ok_or("Missing target")?;let c=n.component("cc.Sprite").ok_or("Select Sprite nodes")?;
        if !matches!(c.get("type"),Some(Value::Enum(0|1))){return Err("Only SIMPLE or SLICED Sprite supported".into())}
        if let Some(i)=insets{
            let Some(Value::Asset(Some(uuid)))=c.get("spriteFrame")else{return Err("Assign PNG texture first".into())};
            let candidates:Vec<_>=ctx.assets_repo().scan()?.into_iter().filter(|a|a.uuid==*uuid).collect();
            if candidates.len()!=1{return Err("Texture missing or duplicate identity".into())}let a=&candidates[0];
            if !a.url.to_ascii_lowercase().ends_with(".png"){return Err("Nine-slice requires project PNG".into())}
            let source=load_image(ctx,&a.uuid,&a.url)?;
            if image::guess_format(&source.source.bytes).ok()!=Some(image::ImageFormat::Png)||source.image.width()>1024||source.image.height()>1024{return Err("Nine-slice requires bounded PNG".into())}
            i.validate(source.image.width(),source.image.height())?;after.slices.insert(id,i);
        }else{after.slices.remove(&id);}
        field(&mut commands,id,c,"type",Value::Enum(if insets.is_some(){1}else{0}));
        field(&mut commands,id,c,"sizeMode",Value::Enum(0));
    }
    if after!=before{commands.push(Box::new(EditRuntimeUi{before,after}));}
    commit(ctx,"Set Sprite nine-slice",commands)
}
pub fn clear_all_runtime_ui(ctx:&mut EditorContext)->Result<usize,String>{
    idle(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut commands:Vec<Box<dyn Command>>=vec![];
    for id in before.slices.keys().copied(){if let Some(c)=ctx.scene.node(id).and_then(|n|n.component("cc.Sprite")){if c.get("type")==Some(&Value::Enum(1)){field(&mut commands,id,c,"type",Value::Enum(0));}}}
    let mut after=crate::domain::runtime_ui::RuntimeUi::default();after.particles=before.particles.clone();if before!=after{commands.push(Box::new(EditRuntimeUi{before,after}));}
    commit(ctx,"Clear managed UI metadata",commands)
}

/// Edit only metadata, keeping Sprite texture and source bytes unchanged.
pub fn set_atlas(ctx:&mut EditorContext,atlas:Option<crate::domain::runtime_ui::Atlas>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids {
        if let Some(a)=atlas{
            let c=ctx.scene.node(id).and_then(|n|n.component("cc.Sprite")).ok_or("Select Sprite nodes")?;
            let Some(Value::Asset(Some(uuid)))=c.get("spriteFrame")else{return Err("Assign atlas PNG first".into())};
            let candidates:Vec<_>=ctx.assets_repo().scan()?.into_iter().filter(|f|f.uuid==*uuid).collect();
            if candidates.len()!=1{return Err("Missing or ambiguous atlas texture".into())}
            let f=&candidates[0];let src=load_image(ctx,&f.uuid,&f.url)?;
            if !f.url.to_ascii_lowercase().ends_with(".png")||image::guess_format(&src.source.bytes).ok()!=Some(image::ImageFormat::Png)||src.image.width()>1024||src.image.height()>1024{return Err("Flipbook requires bounded PNG".into())}
            a.validate(src.image.width(),src.image.height())?;after.flipbooks.insert(id,a);
        }else{after.flipbooks.remove(&id);}
    }
    after.validate(&ctx.scene)?;
    if after==before{return Ok(0)}
    commit(ctx,"Set Sprite flipbook",vec![Box::new(EditRuntimeUi{before,after})])
}
pub fn set_clip(ctx:&mut EditorContext,clip:Option<crate::domain::runtime_ui::ClipRect>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids {if let Some(c)=clip{c.validate()?;after.clips.insert(id,c);}else{after.clips.remove(&id);}}
    after.validate(&ctx.scene)?;
    if after==before{return Ok(0)}
    commit(ctx,"Set Sprite local clip",vec![Box::new(EditRuntimeUi{before,after})])
}

pub fn set_control(ctx:&mut EditorContext,control:Option<crate::domain::runtime_ui::Control>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids {if let Some(c)=control{c.validate()?;after.controls.insert(id,c);}else{after.controls.remove(&id);}}
    after.validate(&ctx.scene)?;
    if after==before{return Ok(0)}
    commit(ctx,"Set managed UI control",vec![Box::new(EditRuntimeUi{before,after})])
}

pub fn set_panel(ctx:&mut EditorContext,panel:Option<crate::domain::runtime_ui::Panel>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids{if let Some(p)=panel{p.validate()?;after.panels.insert(id,p);}else{after.panels.remove(&id);}}
    after.validate(&ctx.scene)?;
    if after==before{return Ok(0)}
    commit(ctx,"Set managed scroll panel",vec![Box::new(EditRuntimeUi{before,after})])
}

pub fn set_text(ctx:&mut EditorContext,text:Option<crate::domain::runtime_ui::TextSpec>)->Result<usize,String>{
    use crate::domain::runtime_ui::{Control,ControlKind,TextKind};
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids {
        if let Some(t)=&text{
            t.validate()?;after.texts.insert(id,t.clone());
            if t.kind==TextKind::Input{let mut c=after.controls.get(&id).copied().unwrap_or_else(Control::default);c.kind=ControlKind::TextInput;after.controls.insert(id,c);}
            else if after.controls.get(&id).is_some_and(|c|c.kind==ControlKind::TextInput){after.controls.remove(&id);}
        }else{after.texts.remove(&id);if after.controls.get(&id).is_some_and(|c|c.kind==ControlKind::TextInput){after.controls.remove(&id);}}
    }
    if after.texts.is_empty(){after.language=None;after.locale_switches.clear();}
    after.validate(&ctx.scene)?;
    if after==before{return Ok(0)}
    commit(ctx,"Set managed text",vec![Box::new(EditRuntimeUi{before,after})])
}
pub fn text_translations(ctx:&EditorContext,locale:&Locale,source:Option<&Source>,key:&str)->Result<std::collections::BTreeMap<String,String>,String>{
    locale.validate()?;if let Some(source)=source{if source.kind!="uilocale"{return Err("Wrong locale source".into())}source.fresh(ctx,RESOURCE_LIMIT)?;}
    let values:std::collections::BTreeMap<_,_>=locale.entries.iter().filter_map(|(lang,entries)|entries.get(key).map(|value|(lang.clone(),value.clone()))).collect();
    if values.is_empty()||values.len()>16||values.iter().any(|(lang,value)|!crate::domain::runtime_ui::language_valid(lang)||!crate::domain::runtime_ui::text_valid(value,true,1024)){return Err("Locale key missing or exceeds text translation budget".into())}Ok(values)
}
pub fn set_language(ctx:&mut EditorContext,language:&str)->Result<usize,String>{
    idle(ctx)?;if !crate::domain::runtime_ui::language_valid(language)||ctx.scene.runtime_ui.texts.is_empty(){return Err("Add text and enter a valid locale language".into())}
    let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();after.language=Some(language.to_owned());
    if after==before{return Ok(0)}after.validate(&ctx.scene)?;
    commit(ctx,"Set default UI language",vec![Box::new(EditRuntimeUi{before,after})])
}
pub fn set_locale_switch(ctx:&mut EditorContext,language:Option<&str>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids{if let Some(lang)=language{after.locale_switches.insert(id,lang.to_owned());}else{after.locale_switches.remove(&id);}}
    after.validate(&ctx.scene)?;
    if after==before{return Ok(0)}
    commit(ctx,"Set locale switch Button",vec![Box::new(EditRuntimeUi{before,after})])
}


pub fn set_particles(ctx:&mut EditorContext,emitter:Option<crate::domain::particles::Emitter>)->Result<usize,String>{
    let ids=selected(ctx)?;let before=ctx.scene.runtime_ui.clone();let mut after=before.clone();
    for id in ids{if let Some(p)=&emitter{p.validate()?;after.particles.insert(id,p.clone());}else{after.particles.remove(&id);}}
    if before==after{return Ok(0)}
    after.validate(&ctx.scene)?;commit(ctx,"Set Sprite Particle emitter",vec![Box::new(EditRuntimeUi{before,after})])
}
