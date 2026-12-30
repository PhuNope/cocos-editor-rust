//! Detached local-space UI layout, style and locale resource documents.
use super::{Scene,NodeId,Vec2,Vec3,Color,Value};
use serde::{Serialize,Deserialize};
use std::collections::{BTreeSet,BTreeMap};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Mode{Anchor,Horizontal,Vertical,Grid}
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout{
    pub size:Vec2,pub mode:Mode,pub anchor:Vec2,pub stretch:[bool;2],pub margin:Vec2,pub gap:f64,pub columns:u32,pub resize_parent:bool,
}
impl Default for Layout{fn default()->Self{Self{size:Vec2::new(1280.,720.),mode:Mode::Anchor,anchor:Vec2::new(0.5,0.5),stretch:[false;2],margin:Vec2::new(16.,16.),gap:8.,columns:2,resize_parent:false}}}
#[derive(Clone,Debug,PartialEq)]
pub struct Placement{pub node:NodeId,pub size:Vec2,pub position:Vec3,pub min:Vec2}
#[derive(Clone,Debug,PartialEq)]
pub struct LayoutPlan{pub parent:NodeId,pub parent_anchor:Vec2,pub size:Vec2,pub resize_parent:bool,pub placements:Vec<Placement>}
fn finite(n:f64)->bool{n.is_finite()&&n.abs()<=1e5}
fn positive(v:Vec2)->bool{[v.x,v.y].into_iter().all(|n|finite(n)&&n>0.)}
fn normalized(v:Vec2)->bool{[v.x,v.y].into_iter().all(|n|(0.0..=1.).contains(&n))}
pub fn rect(scene:&Scene,id:NodeId)->Result<(Vec2,Vec2),String>{
    let n=scene.node(id).ok_or("Missing UI node")?;let c=n.component("cc.UITransform").filter(|c|c.enabled).ok_or("Node needs enabled UITransform")?;
    let size=c.get("contentSize").and_then(Value::as_vec2).filter(|v|positive(*v)).ok_or("Invalid UI size")?;
    let anchor=c.get("anchorPoint").and_then(Value::as_vec2).filter(|v|normalized(*v)).ok_or("Invalid UI pivot")?;
    Ok((size,anchor))
}
fn automatic(n:&super::Node)->bool{n.components.iter().any(|c|c.enabled&&matches!(c.type_id.as_str(),"cc.Widget"|"cc.Layout"))}
impl Layout{
    pub fn compute(&self,scene:&Scene,selected:&[NodeId])->Result<LayoutPlan,String>{
        if selected.is_empty()||selected.len()>128||selected.iter().copied().collect::<BTreeSet<_>>().len()!=selected.len()||!positive(self.size)||!normalized(self.anchor)||![self.margin.x,self.margin.y,self.gap].into_iter().all(|v|finite(v)&&v>=0.)||self.columns==0||self.columns>128{return Err("Invalid layout inputs or selection".into())}
        let first=scene.node(selected[0]).ok_or("Missing UI node")?;let parent=first.parent.ok_or("Select child UI nodes")?;
        let p=scene.node(parent).ok_or("Missing parent")?;
        if p.prefab.is_some()||automatic(p){return Err("Exit prefab or disable parent automatic layout before baking".into())}
        let parent_anchor=if parent==scene.root{if self.resize_parent{return Err("Scene root uses virtual design rectangle".into())}Vec2::new(0.5,0.5)}else if let Some(panel)=scene.runtime_ui.panels.get(&parent){
            if self.resize_parent||self.size!=Vec2::new(panel.width,panel.content_height){return Err("Use Panel content size; resize the panel in Panel authoring".into())}
            Vec2::new(0.5,1.-panel.height/(2.*panel.content_height))
        }else{rect(scene,parent)?.1};
        let mut ids:Vec<_>=p.children.iter().filter(|id|selected.contains(id)).copied().collect();
        if ids.len()!=selected.len(){return Err("Select only siblings in one parent".into())}
        let origin=Vec2::new(-self.size.x*parent_anchor.x,-self.size.y*parent_anchor.y);
        let inner=Vec2::new(self.size.x-2.*self.margin.x,self.size.y-2.*self.margin.y);
        if !positive(inner){return Err("Margins exceed parent rectangle".into())}
        let count=ids.len() as u32;let (cols,rows)=match self.mode{Mode::Horizontal=>(count,1),Mode::Vertical=>(1,count),Mode::Grid=>{let cols=self.columns.min(count);(cols,count.div_ceil(cols))},Mode::Anchor=>(1,1)};
        let cell=Vec2::new((inner.x-self.gap*f64::from(cols-1))/f64::from(cols),(inner.y-self.gap*f64::from(rows-1))/f64::from(rows));
        if !positive(cell){return Err("Container gaps exceed available size".into())}
        let mut placements=vec![];
        for (index,id) in ids.drain(..).enumerate(){
            let n=scene.node(id).ok_or("Missing UI child")?;
            if !n.active||n.prefab.is_some()||automatic(n)||n.rotation!=Vec3::ZERO||n.scale!=Vec3::ONE||![n.position.x,n.position.y,n.position.z].into_iter().all(finite){return Err("Use active unrotated/unit-scale authored UI children without automatic layout".into())}
            let (old,pivot)=rect(scene,id)?;
            let (size,min)=if self.mode==Mode::Anchor{
                let size=Vec2::new(if self.stretch[0]{inner.x}else{old.x},if self.stretch[1]{inner.y}else{old.y});
                if size.x>inner.x||size.y>inner.y{return Err("Child does not fit in the anchor rectangle".into())}
                (size,Vec2::new(origin.x+self.margin.x+(inner.x-size.x)*self.anchor.x,origin.y+self.margin.y+(inner.y-size.y)*self.anchor.y))
            }else{
                let col=index as u32%cols;let row=index as u32/cols;
                let size=Vec2::new(if self.stretch[0]{cell.x}else{old.x},if self.stretch[1]{cell.y}else{old.y});
                if size.x>cell.x||size.y>cell.y{return Err("Child does not fit in its cell; enable stretch or increase size".into())}
                (size,Vec2::new(origin.x+self.margin.x+f64::from(col)*(cell.x+self.gap)+(cell.x-size.x)*self.anchor.x,
                    origin.y+self.size.y-self.margin.y-f64::from(row)*(cell.y+self.gap)-cell.y+(cell.y-size.y)*self.anchor.y))
            };
            let position=Vec3::new(min.x+size.x*pivot.x,min.y+size.y*pivot.y,n.position.z);
            placements.push(Placement{node:id,size,position,min});
        }
        Ok(LayoutPlan{parent,parent_anchor,size:self.size,resize_parent:self.resize_parent,placements})
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme{pub version:u32,pub sprite:Color,pub text:Color,pub font_size:f64,pub line_height:f64,pub align:i64,pub overflow:i64}
impl Default for Theme{fn default()->Self{Self{version:1,sprite:Color::WHITE,text:Color::WHITE,font_size:32.,line_height:40.,align:1,overflow:2}}}
impl Theme{pub fn validate(&self)->Result<(),String>{if self.version!=1||!(1.0..=512.).contains(&self.font_size)||!(1.0..=1024.).contains(&self.line_height)||!(0..=2).contains(&self.align)||!(0..=3).contains(&self.overflow){return Err("Invalid UI theme fields".into())}Ok(())}}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locale{pub version:u32,pub entries:BTreeMap<String,BTreeMap<String,String>>}
impl Default for Locale{fn default()->Self{Self{version:1,entries:BTreeMap::new()}}}
impl Locale{
    pub fn validate(&self)->Result<(),String>{
        let valid=|s:&str|!s.is_empty()&&s.len()<=100&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'));
        if self.version!=1||self.entries.len()>32||self.entries.iter().any(|(l,k)|!valid(l)||k.len()>512||k.iter().any(|(key,v)|!valid(key)||v.len()>4096||v.contains('\0'))){return Err("Invalid locale names, keys or text budget".into())}Ok(())
    }
    pub fn text(&self,lang:&str,key:&str)->Result<&str,String>{self.validate()?;self.entries.get(lang).and_then(|k|k.get(key)).map(String::as_str).ok_or("Translation not found; no fallback substitution".into())}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Region{pub x:u32,pub y:u32,pub w:u32,pub h:u32}
impl Region{
    pub fn validate(self,w:u32,h:u32)->Result<(),String>{if self.w==0||self.h==0||self.x.checked_add(self.w).is_none_or(|x|x>w)||self.y.checked_add(self.h).is_none_or(|y|y>h){return Err("Region exceeds image bounds".into())}Ok(())}
    pub fn cell(w:u32,h:u32,cols:u32,rows:u32,col:u32,row:u32)->Result<Self,String>{
        if cols==0||rows==0||cols>128||rows>128||col>=cols||row>=rows||w%cols!=0||h%rows!=0{return Err("Grid requires whole pixel cells and valid indices".into())}
        let r=Self{x:col*(w/cols),y:row*(h/rows),w:w/cols,h:h/rows};r.validate(w,h)?;Ok(r)
    }
}
