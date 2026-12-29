//! Pure 2D authoring geometry. Camera extents follow the native orthographic convention.
use super::{Affine2,Scene,NodeId,Vec2,Vec3};
const EPS:f64=1e-9;
pub fn finite(p:Vec2)->bool{p.x.is_finite()&&p.y.is_finite()&&p.x.abs()<=1e9&&p.y.abs()<=1e9}
fn add(a:Vec2,b:Vec2)->Vec2{Vec2::new(a.x+b.x,a.y+b.y)}
fn mul(p:Vec2,s:f64)->Vec2{Vec2::new(p.x*s,p.y*s)}
fn dot(a:Vec2,b:Vec2)->f64{a.x*b.x+a.y*b.y}
pub fn world(scene:&Scene,id:NodeId,prefab:bool,positive_scale:bool)->Option<Affine2>{
    let mut chain=vec![];let mut current=id;let mut reached=false;
    for _ in 0..scene.len(){
        if current==scene.root&&!prefab{reached=true;break}
        let n=scene.node(current)?;
        if n.rotation.x!=0.||n.rotation.y!=0.||!n.rotation.z.is_finite()
            ||!n.scale.x.is_finite()||!n.scale.y.is_finite()||!n.scale.z.is_finite()||n.scale.z==0.
            ||positive_scale&&(n.scale.x<=0.||n.scale.y<=0.||n.scale.z<=0.){return None}
        chain.push(n.local_affine());
        if current==scene.root{reached=true;break}
        current=n.parent?;
    }
    if !reached{return None}
    let w=chain.iter().rev().fold(Affine2::IDENTITY,|a,b|a.mul(b));
    inverse(w)?;Some(w)
}
pub fn inverse(w:Affine2)->Option<Affine2>{
    let i=w.inverse()?;
    [w.a,w.b,w.c,w.d,w.tx,w.ty,i.a,i.b,i.c,i.d,i.tx,i.ty].iter().all(|s|s.is_finite()).then_some(i)
}
pub fn local_position(scene:&Scene,id:NodeId,prefab:bool,center:Vec2)->Option<Vec3>{
    let n=scene.node(id)?;let parent=match n.parent{Some(p)=>world(scene,p,prefab,false)?,None=>Affine2::IDENTITY};
    let local=inverse(parent)?.apply(center);
    (finite(local)&&n.position.z.is_finite()).then_some(Vec3::new(local.x,local.y,n.position.z))
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Frame{pub center:Vec2,pub right:Vec2,pub up:Vec2,pub half_height:f64,pub aspect:f64}
impl Frame{
    pub fn new(w:Affine2,half_height:f64,aspect:f64)->Option<Self>{
        if !half_height.is_finite()||!(0.001..=1e7).contains(&half_height)||!aspect.is_finite()||!(0.05..=20.).contains(&aspect){return None}
        let x=w.a.hypot(w.b);let y=w.c.hypot(w.d);
        if x<=EPS||y<=EPS||!x.is_finite()||!y.is_finite(){return None}
        let right=Vec2::new(w.a/x,w.b/x);let up=Vec2::new(w.c/y,w.d/y);
        if dot(right,up).abs()>1e-7||right.x*up.y-right.y*up.x<0.999999{return None}
        let f=Self{center:Vec2::new(w.tx,w.ty),right,up,half_height,aspect};
        f.corners(1.).iter().all(|p|finite(*p)).then_some(f)
    }
    pub fn point(self,u:f64,v:f64)->Vec2{add(self.center,add(mul(self.right,u*self.half_height*self.aspect),mul(self.up,v*self.half_height)))}
    pub fn corners(self,ratio:f64)->[Vec2;4]{[(-ratio,-ratio),(ratio,-ratio),(ratio,ratio),(-ratio,ratio)].map(|(x,y)|self.point(x,y))}
    pub fn fit(self,points:&[Vec2],margin:f64)->Option<Self>{
        if points.is_empty()||points.iter().any(|p|!finite(*p))||!margin.is_finite()||!(0.0..=1.).contains(&margin){return None}
        let mut lo=Vec2::new(dot(points[0],self.right),dot(points[0],self.up));let mut hi=lo;
        for &p in points{let x=dot(p,self.right);let y=dot(p,self.up);lo.x=lo.x.min(x);lo.y=lo.y.min(y);hi.x=hi.x.max(x);hi.y=hi.y.max(y);}
        let center=add(mul(self.right,(lo.x+hi.x)/2.),mul(self.up,(lo.y+hi.y)/2.));
        let half_height=((hi.y-lo.y)/2.).max((hi.x-lo.x)/(2.*self.aspect)).max(0.001)*(1.+margin);
        let result=Self{center,half_height,..self};
        (half_height<=1e7&&result.corners(1.).iter().all(|p|finite(*p))).then_some(result)
    }
}
pub fn rect(w:Affine2,size:Vec2,anchor:Vec2)->Option<[Vec2;4]>{
    if !finite(size)||size.x<=0.||size.y<=0.||![anchor.x,anchor.y].iter().all(|p|(0. ..=1.).contains(p)){return None}
    inverse(w)?;
    let a=Vec2::new(-size.x*anchor.x,-size.y*anchor.y);
    let q=[a,Vec2::new(a.x+size.x,a.y),Vec2::new(a.x+size.x,a.y+size.y),Vec2::new(a.x,a.y+size.y)].map(|p|w.apply(p));
    q.iter().all(|p|finite(*p)).then_some(q)
}
pub fn pixel_height(pixels:u32,ppu:f64)->Option<f64>{
    if !(1..=8192).contains(&pixels)||!ppu.is_finite()||!(0.125..=4096.).contains(&ppu){return None}
    let h=f64::from(pixels)/(2.*ppu);(0.001..=1e7).contains(&h).then_some(h)
}
pub fn pixel_snap(p:Vec2,ppu:f64)->Option<Vec2>{
    if !finite(p)||!ppu.is_finite()||!(0.125..=4096.).contains(&ppu){return None}
    let result=Vec2::new((p.x*ppu).round()/ppu,(p.y*ppu).round()/ppu);
    finite(result).then_some(result)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SpriteSize{Native,KeepWidth,KeepHeight}
pub fn sprite_size(current:Vec2,image:[u32;2],mode:SpriteSize)->Option<Vec2>{
    if image.iter().any(|v|!(1..=4096).contains(v)){return None}
    let w=f64::from(image[0]);let h=f64::from(image[1]);let ratio=w/h;
    let size=match mode{SpriteSize::Native=>Vec2::new(w,h),SpriteSize::KeepWidth=>Vec2::new(current.x,current.x/ratio),SpriteSize::KeepHeight=>Vec2::new(current.y*ratio,current.y)};
    (finite(size)&&size.x>0.&&size.y>0.&&size.x<=4096.&&size.y<=4096.).then_some(size)
}
pub fn pivot_position(position:Vec3,local:Affine2,size:Vec2,old:Vec2,new:Vec2)->Option<Vec3>{
    if !finite(size)||size.x<=0.||size.y<=0.||![old.x,old.y,new.x,new.y].iter().all(|p|(0. ..=1.).contains(p)){return None}
    inverse(local)?;
    let x=(new.x-old.x)*size.x;let y=(new.y-old.y)*size.y;
    let next=Vec2::new(position.x+local.a*x+local.c*y,position.y+local.b*x+local.d*y);
    (finite(next)&&position.z.is_finite()).then_some(Vec3::new(next.x,next.y,position.z))
}
#[cfg(test)]mod tests{
 use super::*;
 fn near(a:Vec2,b:Vec2){assert!((a.x-b.x).abs()<1e-7&&(a.y-b.y).abs()<1e-7,"{a:?} != {b:?}")}
 #[test]fn native_half_height_rotation_and_reference_aspect(){
  let w=Affine2::from_trs(Vec2::new(10.,20.),90.,Vec2::new(3.,2.));
  let f=Frame::new(w,5.,2.).unwrap();near(f.corners(1.)[0],Vec2::new(15.,10.));near(f.corners(1.)[2],Vec2::new(5.,30.));
  assert!(Frame::new(Affine2::from_trs(Vec2::default(),0.,Vec2::new(-1.,1.)),5.,2.).is_none());assert!(Frame::new(w,0.,2.).is_none());
 }
 #[test]fn rotated_fit_contains_exact_anchored_quad(){
  let cam=Frame::new(Affine2::from_trs(Vec2::default(),30.,Vec2::new(1.,1.)),1.,16./9.).unwrap();
  let points=rect(Affine2::from_trs(Vec2::new(14.,-5.),-27.,Vec2::new(-3.,2.)),Vec2::new(120.,50.),Vec2::new(0.,1.)).unwrap();
  let fitted=cam.fit(&points,0.1).unwrap();for p in points{let d=Vec2::new(p.x-fitted.center.x,p.y-fitted.center.y);assert!(dot(d,fitted.right).abs()<=fitted.half_height*fitted.aspect+1e-7&&dot(d,fitted.up).abs()<=fitted.half_height+1e-7);}
 }
 #[test]fn pivot_compensation_keeps_reflected_rotated_corners(){
  let p=Vec3::new(10.,20.,9.);let size=Vec2::new(60.,20.);let old=Vec2::new(0.,1.);let new=Vec2::new(0.5,0.5);
  let a=Affine2::from_trs(Vec2::new(p.x,p.y),37.,Vec2::new(-2.,3.));let q=pivot_position(p,a,size,old,new).unwrap();
  let b=Affine2::from_trs(Vec2::new(q.x,q.y),37.,Vec2::new(-2.,3.));for (a,b) in rect(a,size,old).unwrap().into_iter().zip(rect(b,size,new).unwrap()){near(a,b)}assert_eq!(q.z,9.);
 }
 #[test]fn pixel_and_native_size_validate(){assert_eq!(pixel_height(720,2.),Some(180.));assert_eq!(pixel_snap(Vec2::new(-1.24,2.26),4.),Some(Vec2::new(-1.25,2.25)));assert_eq!(sprite_size(Vec2::new(100.,20.),[200,100],SpriteSize::KeepWidth),Some(Vec2::new(100.,50.)));assert!(sprite_size(Vec2::default(),[0,2],SpriteSize::Native).is_none());}
}
