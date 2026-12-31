//! Detached, bounded authoring geometry. Outputs use the existing managed
//! indexed .mesh contract; none of these routines is a player simulation.
use super::{Vec3,static_mesh::StaticMesh};
use std::collections::{BTreeMap,VecDeque};
use serde::{Serialize,Deserialize};
pub const GRID:usize=8;
pub const HEIGHT:usize=9;
const MAX_VERTICES:usize=4096;
const MAX_INDICES:usize=8192*3;
fn xyz(v:Vec3)->[f64;3]{[v.x,v.y,v.z]}
fn add(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x+b.x,a.y+b.y,a.z+b.z)}
fn sub(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x-b.x,a.y-b.y,a.z-b.z)}
fn mul(a:Vec3,t:f64)->Vec3{Vec3::new(a.x*t,a.y*t,a.z*t)}
fn dot(a:Vec3,b:Vec3)->f64{a.x*b.x+a.y*b.y+a.z*b.z}
fn cross(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x)}
fn length(a:Vec3)->f64{dot(a,a).sqrt()}
fn unit(a:Vec3)->Option<Vec3>{let l=length(a);(l.is_finite()&&l>1e-9).then(||mul(a,1./l))}
fn valid(v:Vec3)->bool{xyz(v).into_iter().all(|v|v.is_finite()&&v.abs()<=10000.)}
pub(crate) fn vertex(m:&StaticMesh,i:usize)->Vec3{let p=&m.positions[i*3..i*3+3];Vec3::new(p[0] as f64,p[1] as f64,p[2] as f64)}
fn normal(m:&StaticMesh,t:&[u16])->Option<Vec3>{
    let (a,b,c)=(vertex(m,t[0] as usize),vertex(m,t[1] as usize),vertex(m,t[2] as usize));
    unit(cross(sub(b,a),sub(c,a)))
}
fn mesh(p:Vec<f32>,i:Vec<u16>,c:Vec<u8>)->Result<StaticMesh,String>{
    // Validate through the exact runtime asset parser, including JSON byte cap.
    let out=StaticMesh{positions:p,indices:i,colors:c};
    StaticMesh::parse(&encode(&out)?)
}
pub(crate) fn encode(m:&StaticMesh)->Result<Vec<u8>,String>{
    let raw=serde_json::to_vec(&serde_json::json!({"positions":m.positions,"indices":m.indices,"colors":m.colors})).map_err(|e|e.to_string())?;
    if raw.len() as u64>super::static_mesh::MESH_LIMIT{return Err("Mesh exceeds serialized byte budget".into())}
    Ok(raw)
}
fn append(p:&mut Vec<f32>,c:&mut Vec<u8>,v:Vec3,color:[u8;3])->Result<(),String>{
    if !valid(v)||p.len()/3>=MAX_VERTICES{return Err("Invalid vertex or mesh vertex budget exceeded".into())}
    p.extend(xyz(v).map(|x|x as f32));c.extend(color);Ok(())
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridDraft{pub cells:[[Option<u8>;GRID];GRID],pub spacing:f64}
impl Default for GridDraft{fn default()->Self{Self{cells:[[None;GRID];GRID],spacing:2.}}}
impl GridDraft{
    pub fn paint(&mut self,x:usize,z:usize,turn:Option<u8>)->Result<(),String>{
        if x>=GRID||z>=GRID||turn.is_some_and(|r|r>3){return Err("Grid coordinate or orientation invalid".into())}
        self.cells[z][x]=turn;Ok(())
    }
    pub(crate) fn bake(&self,source:&StaticMesh)->Result<StaticMesh,String>{
        if !self.spacing.is_finite()||!(0.1..=100.).contains(&self.spacing){return Err("Grid spacing must be 0.1–100".into())}
        let n=self.cells.iter().flatten().filter(|c|c.is_some()).count();
        if n==0||n*(source.positions.len()/3)>MAX_VERTICES||n*source.indices.len()>MAX_INDICES{return Err("Empty grid or merged mesh exceeds runtime budget".into())}
        let mut p=vec![];let mut i=vec![];let mut c=vec![];
        for (z,row) in self.cells.iter().enumerate(){for (x,turn) in row.iter().enumerate(){
            let Some(turn)=turn else{continue};
            if *turn>3{return Err("Invalid cell rotation".into())}
            let base=(p.len()/3) as u16;
            for v in 0..source.positions.len()/3{
                let a=vertex(source,v);
                let (mx,mz)=match turn{0=>(a.x,a.z),1=>(a.z,-a.x),2=>(-a.x,-a.z),_=>(-a.z,a.x)};
                append(&mut p,&mut c,Vec3::new(mx+x as f64*self.spacing,a.y,mz+z as f64*self.spacing),source.colors[v*3..v*3+3].try_into().map_err(|_|"Invalid source color")?)?;
            }
            i.extend(source.indices.iter().map(|v|base+v));
        }}
        mesh(p,i,c)
    }
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terrain{pub heights:[[f64;HEIGHT];HEIGHT],pub spacing:f64,pub color:[u8;3]}
impl Default for Terrain{fn default()->Self{Self{heights:[[0.;HEIGHT];HEIGHT],spacing:1.,color:[130,190,110]}}}
impl Terrain{
    pub fn sculpt(&mut self,x:usize,z:usize,delta:f64,flatten:bool)->Result<(),String>{
        if x>=HEIGHT||z>=HEIGHT||!delta.is_finite()||delta.abs()>100.{return Err("Invalid terrain brush".into())}
        let next=if flatten{delta}else{self.heights[z][x]+delta};
        if !next.is_finite()||next.abs()>100.{return Err("Terrain height outside ±100".into())}
        self.heights[z][x]=next;Ok(())
    }
    pub(crate) fn bake(&self)->Result<StaticMesh,String>{
        if !self.spacing.is_finite()||!(0.1..=100.).contains(&self.spacing)||self.heights.iter().flatten().any(|h|!h.is_finite()||h.abs()>100.){return Err("Invalid terrain heights/spacing".into())}
        let mut p=vec![];let mut i=vec![];let mut c=vec![];
        for z in 0..HEIGHT{for x in 0..HEIGHT{append(&mut p,&mut c,Vec3::new(x as f64*self.spacing,self.heights[z][x],z as f64*self.spacing),self.color)?;}}
        for z in 0..HEIGHT-1{for x in 0..HEIGHT-1{
            let a=(z*HEIGHT+x) as u16;let b=a+1;let d=a+HEIGHT as u16;let e=d+1;
            i.extend([a,d,b,b,d,e]);
        }}
        mesh(p,i,c)
    }
}
/// Exact indexed-position-and-color weld; no epsilon collapsing hard seams.
pub(crate) fn weld(source:&StaticMesh)->Result<StaticMesh,String>{
    let mut map=BTreeMap::<([u32;3],[u8;3]),u16>::new();
    let mut p=vec![];let mut c=vec![];let mut i=vec![];
    for t in source.indices.chunks_exact(3){
        if normal(source,t).is_none(){continue}
        for &index in t{
            let a=vertex(source,index as usize);let f=xyz(a).map(|v|if v==0.{0}else{(v as f32).to_bits()});
            let col:[u8;3]=source.colors[index as usize*3..index as usize*3+3].try_into().map_err(|_|"Invalid color")?;
            let key=(f,col);
            let next=if let Some(&existing)=map.get(&key){existing}else{
                let id=(p.len()/3) as u16;append(&mut p,&mut c,a,col)?;map.insert(key,id);id
            };
            i.push(next);
        }
    }
    mesh(p,i,c)
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathDraft{pub points:Vec<[f64;2]>,pub width:f64,pub samples:u8,pub color:[u8;3]}
impl Default for PathDraft{fn default()->Self{Self{points:vec![[0.,0.],[2.,1.],[4.,0.]],width:0.5,samples:8,color:[220,190,130]}}}
impl PathDraft{
    pub(crate) fn bake(&self)->Result<StaticMesh,String>{
        if !(2..=32).contains(&self.points.len())||!(1..=32).contains(&self.samples)||!self.width.is_finite()||!(0.01..=100.).contains(&self.width)||self.points.iter().flatten().any(|p|!p.is_finite()||p.abs()>5000.){return Err("Invalid ribbon path or sampling budget".into())}
        let pts:Vec<_>=self.points.iter().map(|p|Vec3::new(p[0],0.,p[1])).collect();
        if pts.windows(2).any(|v|length(sub(v[1],v[0]))<1e-6){return Err("Consecutive path points must differ".into())}
        let mut samples=vec![];
        for k in 0..pts.len()-1{
            let (a,b,c,d)=(pts[k.saturating_sub(1)],pts[k],pts[k+1],pts[(k+2).min(pts.len()-1)]);
            for s in 0..self.samples{
                let t=s as f64/self.samples as f64;
                // Uniform Catmull–Rom interpolation.
                let q=add(add(mul(b,2.),mul(sub(c,a),t)),add(mul(add(add(mul(a,2.),mul(b,-5.)),sub(mul(c,4.),d)),t*t),mul(add(sub(mul(b,3.),mul(c,3.)),sub(d,a)),t*t*t)));
                samples.push(mul(q,0.5));
            }
        }
        samples.push(*pts.last().unwrap());
        let mut p=vec![];let mut i=vec![];let mut c=vec![];
        for k in 0..samples.len(){
            let direction=unit(sub(samples[(k+1).min(samples.len()-1)],samples[k.saturating_sub(1)])).ok_or("Path cusp or duplicate sample")?;
            let offset=mul(Vec3::new(-direction.z,0.,direction.x),self.width*0.5);
            append(&mut p,&mut c,sub(samples[k],offset),self.color)?;
            append(&mut p,&mut c,add(samples[k],offset),self.color)?;
            if k>0{let a=((k-1)*2) as u16;i.extend([a,a+1,a+2,a+2,a+1,a+3]);}
        }
        mesh(p,i,c)
    }
}
/// Triangle graph: only edges shared by exactly two upward walkable triangles.
/// Breadth-first search minimizes hops; no disconnected triangle fallback.
pub(crate) fn nav_route(m:&StaticMesh,slope:f64,start:usize,goal:usize)->Result<Vec<usize>,String>{
    let ts:Vec<_>=m.indices.chunks_exact(3).collect();
    if ts.len()>8192||start>=ts.len()||goal>=ts.len()||!slope.is_finite()||!(0.0..=89.0).contains(&slope){return Err("Invalid navigation query".into())}
    let walk:Vec<_>=ts.iter().map(|t|normal(m,t).is_some_and(|n|n.y>=slope.to_radians().cos()-1e-9)).collect();
    if !walk[start]||!walk[goal]{return Err("Start or goal is not walkable".into())}
    let mut edges=BTreeMap::<(u16,u16),Vec<usize>>::new();
    for (id,t) in ts.iter().enumerate(){
        for (a,b) in [(t[0],t[1]),(t[1],t[2]),(t[2],t[0])]{if a!=b{edges.entry((a.min(b),a.max(b))).or_default().push(id);}}
    }
    let mut adjacency=vec![vec![];ts.len()];
    for owners in edges.values(){if owners.len()==2&&owners[0]!=owners[1]&&walk[owners[0]]&&walk[owners[1]]{
        adjacency[owners[0]].push(owners[1]);adjacency[owners[1]].push(owners[0]);
    }}
    let mut before=vec![None;ts.len()];before[start]=Some(start);
    let mut queue=VecDeque::from([start]);
    while let Some(id)=queue.pop_front(){
        if id==goal{let mut path=vec![goal];while *path.last().unwrap()!=start{path.push(before[*path.last().unwrap()].unwrap());}path.reverse();return Ok(path)}
        for &next in &adjacency[id]{if before[next].is_none(){before[next]=Some(id);queue.push_back(next)}}
    }
    Err("No connected walkable route".into())
}
pub(crate) fn centroid(m:&StaticMesh,t:usize)->Vec3{
    let t=&m.indices[t*3..t*3+3];mul(add(add(vertex(m,t[0] as usize),vertex(m,t[1] as usize)),vertex(m,t[2] as usize)),1./3.)
}
/// Finite ray/triangle test (double-sided), no runtime visibility claim.
fn ray_hit(o:Vec3,d:Vec3,m:&StaticMesh,t:&[u16],limit:f64)->bool{
    let a=vertex(m,t[0] as usize);let e1=sub(vertex(m,t[1] as usize),a);let e2=sub(vertex(m,t[2] as usize),a);
    let p=cross(d,e2);let det=dot(e1,p);
    if det.abs()<1e-9{return false}
    let s=sub(o,a);let u=dot(s,p)/det;
    if !(0.0..=1.0).contains(&u){return false}
    let q=cross(s,e1);let v=dot(d,q)/det;let t=dot(e2,q)/det;
    v>=0.&&u+v<=1.&&t>1e-5&&t<limit-1e-5
}
pub(crate) fn occluded(m:&StaticMesh,from:Vec3,to:Vec3)->Result<bool,String>{
    if !valid(from)||!valid(to){return Err("Invalid probe coordinates".into())}
    let delta=sub(to,from);let d=unit(delta).ok_or("Probe endpoints must differ")?;
    Ok(m.indices.chunks_exact(3).any(|t|ray_hit(from,d,m,t,length(delta))))
}
/// Static vertex lighting bake, area-weighted normals and optional self shadow.
/// Bounded to 1024 vertices / 2048 triangles for O(V*T) shadow work.
pub(crate) fn vertex_light(m:&StaticMesh,to_light:Vec3,ambient:f64,shadow:bool)->Result<StaticMesh,String>{
    let direction=unit(to_light).ok_or("Light direction must be nonzero")?;
    if !valid(to_light)||!ambient.is_finite()||!(0.0..=1.0).contains(&ambient){return Err("Invalid bake settings".into())}
    let count=m.positions.len()/3;
    if shadow&&(count>1024||m.indices.len()/3>2048){return Err("Self-shadow bake budget exceeded".into())}
    let mut normals=vec![Vec3::ZERO;count];
    for t in m.indices.chunks_exact(3){
        let a=vertex(m,t[0] as usize);let n=cross(sub(vertex(m,t[1] as usize),a),sub(vertex(m,t[2] as usize),a));
        for &v in t{normals[v as usize]=add(normals[v as usize],n);}
    }
    let mut out=m.clone();
    for (i,n) in normals.into_iter().enumerate(){
        let Some(n)=unit(n)else{continue};
        let vis=if shadow{let o=add(vertex(m,i),mul(n,1e-4));!m.indices.chunks_exact(3).any(|t|!t.contains(&(i as u16))&&ray_hit(o,direction,m,t,30000.))}else{true};
        let f=ambient+(1.-ambient)*if vis{dot(n,direction).max(0.)}else{0.};
        for c in &mut out.colors[i*3..i*3+3]{*c=(*c as f64*f).round() as u8;}
    }
    mesh(out.positions,out.indices,out.colors)
}
/// Two-bone planar solve, returns relative joint Z angles. No clamping an
/// unreachable target into an apparently successful pose.
pub fn solve_ik(a:f64,b:f64,target:[f64;2],bend_positive:bool)->Result<[f64;2],String>{
    if !a.is_finite()||!b.is_finite()||!(0.001..=10000.).contains(&a)||!(0.001..=10000.).contains(&b)||target.iter().any(|t|!t.is_finite()||t.abs()>10000.){return Err("Invalid bone lengths or target".into())}
    let [x,y]=target;let l=x.hypot(y);
    if l<1e-8||l>a+b+1e-9||l<(a-b).abs()-1e-9{return Err("Target is unreachable or singular".into())}
    let c=((l*l-a*a-b*b)/(2.*a*b)).clamp(-1.,1.);
    let q2=c.acos()*if bend_positive{1.}else{-1.};
    let q1=y.atan2(x)-(b*q2.sin()).atan2(a+b*q2.cos());
    Ok([q1.to_degrees(),q2.to_degrees()])
}

/// Reopenable editor-only authoring recipe, distinct from the baked runtime mesh.
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe{pub version:u32,pub body:RecipeBody}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum RecipeBody{
    Grid{source_uuid:String,source_sha256:String,draft:GridDraft},
    Terrain{draft:Terrain},
    Ribbon{draft:PathDraft},
}
impl Recipe{
    pub fn validate(&self)->Result<(),String>{
        if self.version!=1{return Err("Unsupported advanced recipe version".into())}
        match &self.body{
            RecipeBody::Grid{source_uuid,source_sha256,draft}=>{
                if source_uuid.len()!=36||!source_uuid.bytes().enumerate().all(|(i,c)|if [8,13,18,23].contains(&i){c==b'-'}else{c.is_ascii_digit()||matches!(c,b'a'..=b'f')})||
                    source_sha256.len()!=64||!source_sha256.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f'))||
                    !draft.spacing.is_finite()||!(0.1..=100.).contains(&draft.spacing)||draft.cells.iter().flatten().flatten().any(|r|*r>3){return Err("Invalid grid recipe source/draft".into())}
            }
            RecipeBody::Terrain{draft}=>{draft.bake()?;},
            RecipeBody::Ribbon{draft}=>{draft.bake()?;},
        }Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn authoring_recipe_roundtrip_and_bounds(){
        let r=Recipe{version:1,body:RecipeBody::Terrain{draft:Terrain::default()}};
        let raw=serde_json::to_vec(&r).unwrap();let reread:Recipe=serde_json::from_slice(&raw).unwrap();
        assert_eq!(r,reread);reread.validate().unwrap();
        let invalid=Recipe{version:2,body:r.body};assert!(invalid.validate().is_err());
        let mut raw=serde_json::to_value(&reread).unwrap();raw["body"]["draft"]["spacing"]=serde_json::json!(0);
        assert!(serde_json::from_value::<Recipe>(raw).unwrap().validate().is_err());
    }
    #[test]fn grid_turn_erase_and_budget(){
        let source=StaticMesh::parse(br#"{"positions":[0,0,0,1,0,0,0,0,1],"indices":[0,2,1],"colors":[255,0,0,0,255,0,0,0,255]}"#).unwrap();
        let mut g=GridDraft::default();g.paint(2,1,Some(1)).unwrap();let m=g.bake(&source).unwrap();
        assert_eq!(vertex(&m,1),Vec3::new(4.,0.,1.));assert_eq!(m.indices,source.indices);assert_eq!(m.colors,source.colors);
        assert!(g.paint(8,0,Some(0)).is_err());assert!(g.paint(1,1,Some(4)).is_err());
        g.paint(2,1,None).unwrap();assert!(g.bake(&source).is_err());
    }
    #[test]fn terrain_nav_and_light_are_actual_geometry(){
        let mut t=Terrain::default();let m=t.bake().unwrap();assert_eq!(m.positions.len(),81*3);assert_eq!(m.indices.len(),128*3);
        assert_eq!(normal(&m,&m.indices[..3]).unwrap(),Vec3::new(0.,1.,0.));
        let route=nav_route(&m,30.,0,127).unwrap();assert_eq!(route.first(),Some(&0));assert_eq!(route.last(),Some(&127));
        assert!(occluded(&m,Vec3::new(0.2,1.,0.3),Vec3::new(0.2,-1.,0.3)).unwrap());
        assert!(!occluded(&m,Vec3::new(0.2,1.,0.3),Vec3::new(0.2,2.,0.3)).unwrap());
        let lit=vertex_light(&m,Vec3::new(0.,1.,0.),0.25,true).unwrap();assert_eq!(lit.colors,m.colors);
        let dim=vertex_light(&m,Vec3::new(0.,-1.,0.),0.25,false).unwrap();assert_eq!(&dim.colors[..3],&[33,48,28]);
        t.sculpt(0,0,100.,true).unwrap();assert!(nav_route(&t.bake().unwrap(),30.,0,127).is_err());
        assert!(t.sculpt(0,0,1.,false).is_err());
    }
    #[test]fn exact_weld_ribbon_and_ik(){
        let m=PathDraft::default().bake().unwrap();assert_eq!(m.indices.len(),2*8*6);assert!(m.indices.chunks_exact(3).all(|t|normal(&m,t).is_some()));
        let source=StaticMesh::parse(br#"{"positions":[0,0,0,1,0,0,0,0,1,0,0,0],"indices":[0,2,1,3,2,1,0,3,1],"colors":[1,1,1,2,2,2,3,3,3,1,1,1]}"#).unwrap();
        let w=weld(&source).unwrap();assert_eq!(w.positions.len(),9);assert_eq!(w.indices.len(),6);
        for bend in [true,false]{let [r,s]=solve_ik(2.,1.,[1.,2.],bend).unwrap().map(f64::to_radians);assert!((2.*r.cos()+(r+s).cos()-1.).abs()<1e-9);assert!((2.*r.sin()+(r+s).sin()-2.).abs()<1e-9);}
        assert!(solve_ik(2.,1.,[4.,0.],true).is_err());assert!(solve_ik(2.,1.,[0.5,0.],true).is_err());
    }
}
