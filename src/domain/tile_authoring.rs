//! Versioned editor-only tile authoring. No native scene mapping or game renderer.
use serde::{Serialize,Deserialize};
use std::collections::{BTreeSet,VecDeque};
pub const MAX_SIDE:u16=128;
pub const MAX_LAYERS:usize=8;
pub const MAX_ATLAS_TILES:u32=4096;
pub const MAX_TEXT:u64=512*1024;
pub const MAX_TOTAL_CELLS:usize=18_000;
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule{pub terrain:u8,pub mask:u8,pub tile:u32}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileSet{
    pub version:u32,pub texture_uuid:String,pub image:[u32;2],
    pub tile:[u32;2],pub margin:u32,pub spacing:u32,pub rules:Vec<Rule>,
}
impl TileSet{
    pub fn new(uuid:String,image:[u32;2])->Self{Self{version:1,texture_uuid:uuid,image,tile:[image[0].div_ceil(64).max(32).min(image[0]),image[1].div_ceil(64).max(32).min(image[1])],margin:0,spacing:0,rules:vec![]}}
    pub fn grid(&self)->Result<[u32;2],String>{
        if self.version!=1||self.texture_uuid.is_empty()||self.texture_uuid.len()>128||self.image.iter().any(|v|!(1..=4096).contains(v))||
            self.tile.iter().any(|v|!(1..=4096).contains(v))||self.margin>4096||self.spacing>4096{return Err("Invalid atlas header".into())}
        let axis=|i:usize|self.image[i].checked_sub(2*self.margin).filter(|n|*n>=self.tile[i]).map(|n|1+(n-self.tile[i])/(self.tile[i]+self.spacing)).ok_or("Atlas tile exceeds image");
        let grid=[axis(0)?,axis(1)?];if grid[0]*grid[1]>MAX_ATLAS_TILES{return Err("Atlas exceeds 4096 tiles".into())}Ok(grid)
    }
    pub fn validate(&self)->Result<(),String>{
        let g=self.grid()?;let mut seen=BTreeSet::new();
        if self.rules.len()>128{return Err("Terrain rule limit".into())}
        for r in &self.rules{if !(1..=8).contains(&r.terrain)||r.mask>15||r.tile==0||r.tile>g[0]*g[1]||!seen.insert((r.terrain,r.mask)){return Err("Invalid or duplicate terrain rule".into())}}Ok(())
    }
    pub fn tile_count(&self)->u32{self.grid().map(|g|g[0]*g[1]).unwrap_or(0)}
    pub fn uv(&self,id:u32)->Option<[f32;4]>{
        let [w,h]=self.grid().ok()?;if id==0||id>w*h{return None}
        let i=id-1;let x=self.margin+(i%w)*(self.tile[0]+self.spacing);let y=self.margin+(i/w)*(self.tile[1]+self.spacing);
        Some([x as f32/self.image[0] as f32,y as f32/self.image[1] as f32,(x+self.tile[0]) as f32/self.image[0] as f32,(y+self.tile[1]) as f32/self.image[1] as f32])
    }
    pub fn rule(&self,terrain:u8,mask:u8)->Option<u32>{self.rules.iter().find(|r|r.terrain==terrain&&r.mask==mask).map(|r|r.tile)}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cell{pub tile:u32,pub terrain:u8}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer{pub id:u32,pub name:String,pub visible:bool,pub locked:bool,pub cells:Vec<Cell>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TileMap{pub version:u32,pub tileset_uuid:String,pub size:[u16;2],pub next_id:u32,pub layers:Vec<Layer>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Tool{Brush,Erase,Fill,Pattern,Terrain}
pub type Point=[u16;2];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Paint{pub tool:Tool,pub tile:u32,pub pattern:[u32;2],pub terrain:u8}
impl TileMap{
    pub fn new(uuid:String,size:[u16;2])->Result<Self,String>{
        if size.iter().any(|n|!(1..=MAX_SIDE).contains(n))||uuid.is_empty()||uuid.len()>128{return Err("Invalid map dimensions or set".into())}
        let mut m=Self{version:1,tileset_uuid:uuid,size,next_id:1,layers:vec![]};m.add_layer()?;Ok(m)
    }
    pub fn count(&self)->usize{usize::from(self.size[0])*usize::from(self.size[1])}
    pub fn index(&self,p:Point)->Option<usize>{(p[0]<self.size[0]&&p[1]<self.size[1]).then_some(usize::from(p[1])*usize::from(self.size[0])+usize::from(p[0]))}
    pub fn add_layer(&mut self)->Result<u32,String>{
        if self.layers.len()>=MAX_LAYERS||(self.layers.len()+1)*self.count()>MAX_TOTAL_CELLS{return Err("Layer or total cell budget reached".into())}
        let id=self.next_id;self.next_id=self.next_id.checked_add(1).ok_or("Layer ID exhausted")?;
        self.layers.push(Layer{id,name:format!("Layer {id}"),visible:true,locked:false,cells:vec![Cell::default();self.count()]});Ok(id)
    }
    pub fn remove_layer(&mut self,id:u32)->Result<(),String>{
        if self.layers.len()<=1{return Err("Keep at least one layer".into())}
        let index=self.layers.iter().position(|l|l.id==id&&!l.locked).ok_or("Missing or locked layer")?;
        self.layers.remove(index);Ok(())
    }
    pub fn reorder(&mut self,id:u32,delta:i8)->Result<(),String>{
        let i=self.layers.iter().position(|l|l.id==id&&!l.locked).ok_or("Missing or locked layer")?;
        let next=i.checked_add_signed(isize::from(delta)).filter(|i|*i<self.layers.len()).ok_or("Layer is at boundary")?;
        self.layers.swap(i,next);Ok(())
    }
    pub fn validate(&self,set:&TileSet)->Result<(),String>{
        set.validate()?;
        if self.version!=1||self.tileset_uuid.is_empty()||self.tileset_uuid.len()>128||self.size.iter().any(|s|!(1..=MAX_SIDE).contains(s))||self.layers.is_empty()||self.layers.len()>MAX_LAYERS||self.layers.len()*self.count()>MAX_TOTAL_CELLS{return Err("Invalid map header or total cell budget".into())}
        let tile_count=set.tile_count();let mut ids=BTreeSet::new();for l in &self.layers{
            if l.id==0||l.id>=self.next_id||!ids.insert(l.id)||l.name.trim().is_empty()||l.name.len()>80||l.cells.len()!=self.count(){return Err("Invalid layer".into())}
            for (i,c) in l.cells.iter().enumerate(){if c.tile>tile_count||c.terrain>8||c.tile==0&&c.terrain!=0{return Err("Invalid tile reference".into())}
                if c.terrain!=0&&set.rule(c.terrain,mask(&l.cells,self.size,i,c.terrain))!=Some(c.tile){return Err("Terrain rule or adjacency mismatch".into())}
            }
        }Ok(())
    }
    /// Work on a clone and validate the complete result. Missing terrain variant
    /// rejects the entire requested change rather than partially updating neighbors.
    pub fn paint(&mut self,set:&TileSet,layer:u32,point:Point,paint:Paint)->Result<(),String>{
        self.paint_path(set,layer,&[point],paint)
    }
    pub fn paint_path(&mut self,set:&TileSet,layer:u32,points:&[Point],paint:Paint)->Result<(),String>{
        self.validate(set)?;
        if points.len()>usize::from(MAX_SIDE)*2{return Err("Stroke segment exceeds map bound".into())}
        if points.is_empty(){return Ok(())}
        let indices:Vec<_>=points.iter().map(|p|self.index(*p).ok_or("Outside map")).collect::<Result<_,_>>()?;
        let [w,h]=self.size;let l=self.layers.iter_mut().find(|l|l.id==layer&&!l.locked&&l.visible).ok_or("Layer hidden or locked")?;
        let mut c=l.cells.clone();
        let ordinary=Cell{tile:paint.tile,terrain:0};
        if matches!(paint.tool,Tool::Brush|Tool::Fill|Tool::Pattern)&&(paint.tile==0||paint.tile>set.tile_count()){return Err("Select a valid atlas tile".into())}
        for (&point,&index) in points.iter().zip(&indices){match paint.tool{
            Tool::Brush=>c[index]=ordinary,Tool::Erase=>c[index]=Cell::default(),
            Tool::Terrain=>{if !(1..=8).contains(&paint.terrain){return Err("Invalid terrain".into())}c[index]=Cell{tile:1,terrain:paint.terrain};}
            Tool::Fill=>{
                let seed=c[index];let same=|v:Cell|if seed.terrain!=0{v.terrain==seed.terrain}else{v==seed};
                let mut visited=vec![false;c.len()];let mut queue=VecDeque::from([index]);visited[index]=true;
                while let Some(i)=queue.pop_front(){if !same(c[i]){continue}c[i]=ordinary;
                    for j in neighbors([w,h],i).into_iter().flatten(){if !visited[j]{visited[j]=true;queue.push_back(j)}}
                }
            }
            Tool::Pattern=>{
                let [cols,rows]=set.grid()?;let a=paint.tile-1;let [pw,ph]=paint.pattern;
                if pw==0||ph==0||pw>32||ph>32||a%cols+pw>cols||a/cols+ph>rows{return Err("Pattern outside atlas".into())}
                for y in 0..ph{for x in 0..pw{let xx=u32::from(point[0])+x;let yy=u32::from(point[1])+y;
                    if xx<u32::from(w)&&yy<u32::from(h){c[(yy*u32::from(w)+xx) as usize]=Cell{tile:paint.tile+y*cols+x,terrain:0}}
                }}
            }
        }}
        for i in 0..c.len(){let terrain=c[i].terrain;if terrain!=0{
            let m=mask(&c,[w,h],i,terrain);c[i].tile=set.rule(terrain,m).ok_or_else(||format!("Missing terrain {terrain} mask {m:04b}"))?;
        }}
        l.cells=c;Ok(())
    }
}
fn neighbors(size:[u16;2],i:usize)->[Option<usize>;4]{
    let w=usize::from(size[0]);let h=usize::from(size[1]);let x=i%w;let y=i/w;
    [if y>0{Some(i-w)}else{None},if x+1<w{Some(i+1)}else{None},if y+1<h{Some(i+w)}else{None},if x>0{Some(i-1)}else{None}]
}
fn mask(c:&[Cell],size:[u16;2],i:usize,t:u8)->u8{
    neighbors(size,i).into_iter().enumerate().fold(0,|m,(bit,j)|if j.is_some_and(|j|c[j].terrain==t){m|(1<<bit)}else{m})
}
pub fn raster(a:Point,b:Point)->Vec<Point>{
    let (mut x,mut y)=(i32::from(a[0]),i32::from(a[1]));let (tx,ty)=(i32::from(b[0]),i32::from(b[1]));
    let dx=(tx-x).abs();let sx=if x<tx{1}else{-1};let dy=-(ty-y).abs();let sy=if y<ty{1}else{-1};let mut err=dx+dy;let mut pts=vec![];
    loop{pts.push([x as u16,y as u16]);if x==tx&&y==ty{break}let e=2*err;if e>=dy{err+=dy;x+=sx}if e<=dx{err+=dx;y+=sy}}pts
}
#[cfg(test)]mod tests{
 use super::*;
 fn set()->TileSet{TileSet{version:1,texture_uuid:"tex".into(),image:[133,133],tile:[32,32],margin:1,spacing:1,rules:(0..16).map(|mask|Rule{terrain:1,mask,tile:u32::from(mask)+1}).collect()}}
 fn paint(tool:Tool,tile:u32)->Paint{Paint{tool,tile,pattern:[2,2],terrain:1}}
 #[test]fn exact_atlas_uv_and_pattern_bounds(){let s=set();assert_eq!(s.grid().unwrap(),[4,4]);assert_eq!(s.uv(1).unwrap(),[1./133.,1./133.,33./133.,33./133.]);let mut clipped=s.clone();clipped.image=[132,132];assert_eq!(clipped.grid().unwrap(),[3,3]);assert!(clipped.validate().is_err());assert!(s.uv(17).is_none());
 let mut m=TileMap::new("set".into(),[4,4]).unwrap();m.paint(&s,1,[0,0],paint(Tool::Pattern,1)).unwrap();assert_eq!(m.layers[0].cells[5].tile,6);let before=m.clone();assert!(m.paint(&s,1,[1,1],paint(Tool::Pattern,4)).is_err());assert_eq!(m,before);}
 #[test]fn terrain_retiles_neighbors_and_rejects_missing_rule_atomically(){let s=set();let mut m=TileMap::new("set".into(),[4,4]).unwrap();m.paint(&s,1,[1,1],paint(Tool::Terrain,1)).unwrap();m.paint(&s,1,[2,1],paint(Tool::Terrain,1)).unwrap();assert_eq!(m.layers[0].cells[5],Cell{tile:3,terrain:1});assert_eq!(m.layers[0].cells[6],Cell{tile:9,terrain:1});m.paint(&s,1,[2,1],paint(Tool::Erase,0)).unwrap();assert_eq!(m.layers[0].cells[5].tile,1);let mut bad=s.clone();bad.rules.retain(|r|r.mask!=2);let before=m.clone();assert!(m.paint(&bad,1,[2,1],paint(Tool::Terrain,1)).is_err());assert_eq!(m,before);}
 #[test]fn fill_is_contiguous_layer_lock_and_roundtrip(){let s=set();let mut m=TileMap::new("set".into(),[3,3]).unwrap();for y in 0..3{m.paint(&s,1,[1,y],paint(Tool::Brush,2)).unwrap()}m.paint(&s,1,[0,1],paint(Tool::Fill,3)).unwrap();assert_eq!(m.layers[0].cells[6].tile,3);assert_eq!(m.layers[0].cells[2].tile,0);let id=m.add_layer().unwrap();m.reorder(id,-1).unwrap();m.layers[0].locked=true;assert!(m.paint(&s,id,[0,0],paint(Tool::Brush,2)).is_err());assert!(m.remove_layer(id).is_err());let raw=serde_json::to_string(&m).unwrap();let reopened:TileMap=serde_json::from_str(&raw).unwrap();assert_eq!(m,reopened);reopened.validate(&s).unwrap();}
 #[test]fn raster_includes_endpoints_and_fast_drag_has_no_horizontal_gaps(){assert_eq!(raster([0,2],[5,2]),vec![[0,2],[1,2],[2,2],[3,2],[4,2],[5,2]]);assert_eq!(raster([5,5],[0,0]).last(),Some(&[0,0]));}
}
