//! Project-owned managed input, startup roots and bounded grid navigation.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet,VecDeque};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action { pub name:String, pub dead_zone:f64, pub bindings:Vec<String> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service { pub name:String, pub initial:i32 }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid { pub width:u8, pub height:u8, pub cell_size:u16, pub blocked:Vec<u16>, pub start:[u8;2], pub goal:[u8;2] }
impl Default for Grid { fn default()->Self { Self{width:8,height:6,cell_size:32,blocked:vec![],start:[0,0],goal:[7,5]} } }
impl Grid {
    pub fn valid_cell(&self,p:[u8;2])->bool {p[0]<self.width&&p[1]<self.height}
    pub fn index(&self,p:[u8;2])->u16 {u16::from(p[1])*u16::from(self.width)+u16::from(p[0])}
    pub fn validate(&self)->Result<(),String>{
        if !(1..=32).contains(&self.width)||!(1..=32).contains(&self.height)||!(1..=1024).contains(&self.cell_size)
            ||!self.valid_cell(self.start)||!self.valid_cell(self.goal)||self.blocked.len()>1024
            ||self.blocked.iter().any(|&i|i>=u16::from(self.width)*u16::from(self.height))
            ||self.blocked.windows(2).any(|w|w[0]>=w[1]) {return Err("Invalid grid dimensions, endpoints or blocked-cell inventory".into())}
        Ok(())
    }
    pub fn path(&self,start:[u8;2],goal:[u8;2])->Option<Vec<[u8;2]>>{
        self.validate().ok()?;
        if !self.valid_cell(start)||!self.valid_cell(goal){return None}
        let (s,g)=(self.index(start),self.index(goal));
        if self.blocked.binary_search(&s).is_ok()||self.blocked.binary_search(&g).is_ok(){return None}
        let mut previous=BTreeMap::from([(s,s)]);let mut queue=VecDeque::from([s]);
        while let Some(i)=queue.pop_front(){
            if i==g {let mut path=vec![];let mut j=g;loop{path.push([(j%u16::from(self.width)) as u8,(j/u16::from(self.width)) as u8]);if j==s{break}j=previous[&j];}path.reverse();return Some(path)}
            let (x,y)=((i%u16::from(self.width)) as i16,(i/u16::from(self.width)) as i16);
            for (dx,dy) in [(1,0),(0,1),(-1,0),(0,-1)] {
                let (nx,ny)=(x+dx,y+dy);if nx<0||ny<0||nx>=i16::from(self.width)||ny>=i16::from(self.height){continue}
                let j=self.index([nx as u8,ny as u8]);if previous.contains_key(&j)||self.blocked.binary_search(&j).is_ok(){continue}
                previous.insert(j,i);queue.push_back(j);
            }
        }None
    }
    pub fn resize(&mut self,w:u8,h:u8){
        let old=self.width.max(1);self.blocked=self.blocked.iter().filter_map(|i|{let (x,y)=(i%u16::from(old),i/u16::from(old));if x<u16::from(w)&&y<u16::from(h){Some(y*u16::from(w)+x)}else{None}}).collect();
        self.width=w;self.height=h;for p in [&mut self.start,&mut self.goal]{p[0]=p[0].min(w.saturating_sub(1));p[1]=p[1].min(h.saturating_sub(1));}
    }
    /// Conservative draft bake from explicit root-level axis-aligned static
    /// BoxCollider2D selection. No physics query or native navmesh is implied.
    /// Strictly reject unsupported/ambiguous geometry before mutating the grid.
    pub fn bake_static_boxes(&mut self,scene:&super::Scene,ids:&[super::NodeId])->Result<usize,String>{
        use super::Value;
        self.validate()?;
        if ids.is_empty()||ids.len()>128{return Err("Select 1–128 static BoxCollider2D owners".into())}
        let mut cells=self.blocked.iter().copied().collect::<BTreeSet<_>>();
        let before=cells.len();let side=f64::from(self.cell_size);
        for id in ids{
            let n=scene.node(*id).ok_or("Selected node no longer exists")?;
            if n.parent!=Some(scene.root)||!scene.active_in_hierarchy(*id)||n.rotation!=super::Vec3::ZERO||
                ![n.position.x,n.position.y,n.scale.x,n.scale.y].into_iter().all(f64::is_finite)||n.scale.x<=0.||n.scale.y<=0.{
                return Err(format!("{}: select active root axis-aligned positive-scale boxes",n.name))
            }
            if let Some(b)=n.component("cc.RigidBody2D"){if !b.enabled||!matches!(b.get("type"),Some(Value::Enum(0))|Some(Value::Int(0))){return Err(format!("{}: only Static body permitted",n.name))}}
            let boxes=n.components.iter().filter(|c|c.enabled&&c.type_id=="cc.BoxCollider2D").collect::<Vec<_>>();
            if boxes.is_empty()||n.components.iter().any(|c|c.enabled&&matches!(c.type_id.as_str(),"cc.CircleCollider2D"|"cc.PolygonCollider2D")){return Err(format!("{}: only BoxCollider2D supported",n.name))}
            for b in boxes{
                match b.get("sensor"){None|Some(Value::Bool(false))=>{},Some(Value::Bool(true))=>return Err(format!("{}: sensors do not block navigation",n.name)),_=>return Err("Invalid collider sensor".into())}
                let offset=match b.get("offset"){Some(Value::Vec2(x))=>*x,None=>super::Vec2::default(),_=>return Err("Invalid collider offset".into())};
                let size=match b.get("size"){Some(Value::Vec2(x))=>*x,None=>super::Vec2::new(1.,1.),_=>return Err("Invalid collider size".into())};
                let (cx,cy)=(n.position.x+offset.x*n.scale.x,n.position.y+offset.y*n.scale.y);
                let (rx,ry)=(size.x*n.scale.x/2.,size.y*n.scale.y/2.);
                if ![cx,cy,rx,ry].into_iter().all(f64::is_finite)||rx<=0.||ry<=0.{return Err("Invalid box geometry".into())}
                for y in 0..self.height{for x in 0..self.width{
                    let (xmin,ymin)=(f64::from(x)*side,f64::from(y)*side);
                    if xmin<cx+rx&&xmin+side>cx-rx&&ymin<cy+ry&&ymin+side>cy-ry{cells.insert(self.index([x,y]));}
                }}
            }
        }
        let added=cells.len()-before;self.blocked=cells.into_iter().collect();Ok(added)
    }
    pub fn toggle(&mut self,p:[u8;2]){if !self.valid_cell(p){return}let i=self.index(p);match self.blocked.binary_search(&i){Ok(n)=>{self.blocked.remove(n);},Err(n)=>self.blocked.insert(n,i)}}
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {pub version:u8,pub actions:Vec<Action>,pub services:Vec<Service>,pub navigation:Option<Grid>}
impl Default for Config {fn default()->Self{Self{version:1,actions:vec![],services:vec![],navigation:None}}}
pub type Overrides=BTreeMap<String,Vec<String>>;
pub fn valid_name(s:&str)->bool{let b=s.as_bytes();!b.is_empty()&&b.len()<=32&&b[0].is_ascii_alphabetic()&&b.iter().all(|c|c.is_ascii_alphanumeric()||*c==b'_')}
pub fn binding_options()->Vec<String>{
    let mut v=(b'A'..=b'Z').map(|c|format!("Key{}",c as char)).collect::<Vec<_>>();
    v.extend((0..=9).map(|i|format!("Digit{i}")));
    v.extend(["ArrowUp","ArrowDown","ArrowLeft","ArrowRight","Space"].into_iter().map(str::to_owned));
    v.extend((0..16).map(|i|format!("PadButton{i}")));
    for i in 0..8{for dir in ['+','-']{v.push(format!("PadAxis{i}{dir}"));}}
    v
}
impl Config{
    pub fn is_empty(&self)->bool{self.actions.is_empty()&&self.services.is_empty()&&self.navigation.is_none()}
    pub fn validate(&self)->Result<(),String>{
        if self.version!=1||self.actions.len()>32||self.services.len()>16{return Err("Runtime systems version or capacity".into())}
        let choices=binding_options();let mut names=BTreeSet::new();let mut bindings=BTreeSet::new();
        for a in &self.actions {
            if !valid_name(&a.name)||!names.insert(a.name.as_str())||!a.dead_zone.is_finite()||!(0. ..=0.95).contains(&a.dead_zone)||a.bindings.is_empty()||a.bindings.len()>4{return Err(format!("Invalid action: {}",a.name))}
            for b in &a.bindings{if !choices.contains(b)||!bindings.insert(b.as_str()){return Err(format!("Invalid or conflicting binding: {b}"))}}
        }
        let mut service_names=BTreeSet::new();
        for s in &self.services{if !valid_name(&s.name)||!service_names.insert(s.name.as_str()){return Err(format!("Invalid or duplicate service: {}",s.name))}}
        if let Some(g)=&self.navigation{g.validate()?;}Ok(())
    }
    pub fn effective(&self,overrides:&Overrides)->Result<Self,String>{
        self.validate()?;let mut out=self.clone();
        for (name,bindings) in overrides{let a=out.actions.iter_mut().find(|a|&a.name==name).ok_or_else(||format!("Unknown override action: {name}"))?;a.bindings=bindings.clone();}
        out.validate()?;Ok(out)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn conflicts_and_user_override_are_explicit(){let mut c=Config::default();c.actions.push(Action{name:"Jump".into(),dead_zone:0.2,bindings:vec!["Space".into()]});let mut o=Overrides::new();o.insert("Jump".into(),vec!["KeyJ".into()]);assert_eq!(c.effective(&o).unwrap().actions[0].bindings,vec!["KeyJ"]);assert_eq!(c.actions[0].bindings,vec!["Space"]);c.actions.push(Action{name:"Other".into(),dead_zone:0.2,bindings:vec!["KeyJ".into()]});assert!(c.effective(&o).is_err());}
    #[test]fn bake_selected_box_is_atomic_and_conservative(){
        use super::super::{Scene,Component,ComponentId,Value,Vec2,Vec3};let mut scene=Scene::new("Nav");
        let box_id=scene.create_node(scene.root,"Wall",None).unwrap();let id=ComponentId(scene.alloc_id());let n=scene.node_mut(box_id).unwrap();
        n.position=Vec3::new(32.,16.,0.);n.components.push(Component{id,type_id:"cc.BoxCollider2D".into(),enabled:true,props:[("size".into(),Value::Vec2(Vec2::new(8.,16.)))].into_iter().collect()});
        let mut g=Grid::default();assert_eq!(g.bake_static_boxes(&scene,&[box_id]).unwrap(),2);assert_eq!(g.blocked,vec![0,1]);
        let before=g.clone();scene.node_mut(box_id).unwrap().rotation.z=45.;assert!(g.bake_static_boxes(&scene,&[box_id]).is_err());assert_eq!(g,before);
    }
    #[test]fn real_grid_detour_no_corner_cutting(){let mut g=Grid{width:5,height:3,cell_size:32,blocked:vec![2,7],start:[0,1],goal:[4,1]};let p=g.path(g.start,g.goal).unwrap();assert_eq!(p.len(),7);assert!(p.contains(&[2,2]));g.toggle([2,2]);assert!(g.path(g.start,g.goal).is_none());g.resize(3,2);assert!(g.validate().is_ok());}
}
