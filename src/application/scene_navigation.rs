//! Pure navigation state for the separate Editor camera.
use super::{camera_input::ScenePose,scene3d::Projection};
use crate::domain::Vec3;
pub const FOV:f64=45.;
const ASPECT:f64=1280./720.;
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Bounds{pub center:Vec3,pub radius:f64}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Axis{Front,Back,Left,Right,Top,Bottom}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Navigation{
    pub target:Vec3,pub yaw:f64,pub pitch:f64,pub distance:f64,pub ortho_height:f64,
    pub projection:Projection,pub scene:Bounds,
}
fn add(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x+b.x,a.y+b.y,a.z+b.z)}
fn sub(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x-b.x,a.y-b.y,a.z-b.z)}
fn mul(a:Vec3,s:f64)->Vec3{Vec3::new(a.x*s,a.y*s,a.z*s)}
fn len(a:Vec3)->f64{a.x.hypot(a.y).hypot(a.z)}
fn yaw(v:f64)->f64{(v+180.).rem_euclid(360.)-180.}
fn finite(v:Vec3)->bool{[v.x,v.y,v.z].iter().all(|x|x.is_finite()&&x.abs()<=1e6)}
impl Navigation{
    pub fn fitted(scene:Bounds,projection:Projection)->Option<Self>{
        if !finite(scene.center)||!scene.radius.is_finite()||!(0.001..=1e5).contains(&scene.radius){return None}
        let n=Self{target:scene.center,yaw:35.,pitch:-25.,distance:1.,ortho_height:1.,projection,scene};
        n.frame(scene)
    }
    pub(crate) fn basis(self)->(Vec3,Vec3,Vec3){
        let (sy,cy)=self.yaw.to_radians().sin_cos();let (sp,cp)=self.pitch.to_radians().sin_cos();
        (Vec3::new(cy,0.,-sy),Vec3::new(sy*sp,cp,cy*sp),Vec3::new(sy*cp,-sp,cy*cp))
    }
    pub fn position(self)->Vec3{add(self.target,mul(self.basis().2,self.distance))}
    pub fn height(self)->f64{if self.projection==Projection::Orthographic{self.ortho_height}else{self.distance*(FOV/2.).to_radians().tan()}}
    pub(crate) fn pose(self)->Option<ScenePose>{
        let p=self.position();let dist=len(sub(p,self.scene.center));
        let near=(dist-self.scene.radius).max(0.002)*0.25;
        let far=(dist+self.scene.radius*3.+10.).max(near+1.);
        let pose=ScenePose{position:[p.x,p.y,p.z],euler:[self.pitch,self.yaw,0.],projection:if self.projection==Projection::Perspective{1}else{0},ortho_height:self.ortho_height,near,far};
        pose.valid().then_some(pose)
    }
    fn checked(self)->Option<Self>{if self.distance>=0.001&&self.distance<=5e5&&finite(self.target)&&self.pose().is_some(){Some(self)}else{None}}
    pub fn frame(mut self,b:Bounds)->Option<Self>{
        if !finite(b.center)||!b.radius.is_finite()||b.radius<0.001{return None}
        self.target=b.center;let half=b.radius*1.15;
        let half_fov=(FOV/2.).to_radians();let horizontal=(half_fov.tan()*ASPECT).atan();
        self.distance=half/half_fov.min(horizontal).sin();self.ortho_height=half.max(half/ASPECT);
        self.checked()
    }
    pub fn orbit(mut self,dx:f64,dy:f64)->Option<Self>{
        if !dx.is_finite()||!dy.is_finite(){return None}
        self.yaw=yaw(self.yaw-dx.clamp(-400.,400.)*0.25);
        self.pitch=(self.pitch-dy.clamp(-400.,400.)*0.25).clamp(-89.9,89.9);self.checked()
    }
    pub fn pan(mut self,dx:f64,dy:f64,viewport_height:f64)->Option<Self>{
        if !dx.is_finite()||!dy.is_finite()||!viewport_height.is_finite()||viewport_height<1.{return None}
        let unit=2.*self.height()/viewport_height;let (right,up,_)=self.basis();
        self.target=add(self.target,add(mul(right,-dx.clamp(-800.,800.)*unit),mul(up,dy.clamp(-800.,800.)*unit)));self.checked()
    }
    pub fn zoom(mut self,wheel:f64)->Option<Self>{
        if !wheel.is_finite(){return None}
        let factor=(-wheel.clamp(-600.,600.)*0.0025).exp();
        if self.projection==Projection::Perspective{self.distance=(self.distance*factor).clamp(0.01,5e5);}
        else{self.ortho_height=(self.ortho_height*factor).clamp(0.001,5e5);}
        self.checked()
    }
    pub fn fly_look(self,dx:f64,dy:f64)->Option<Self>{
        let origin=self.position();let mut next=self.orbit(dx,dy)?;
        next.target=sub(origin,mul(next.basis().2,next.distance));next.checked()
    }
    /// Local axes: right, vertical world Y, forward. No host keyboard events.
    pub fn fly_move(mut self,axes:Vec3,dt:f64,fast:bool)->Option<Self>{
        if !finite(axes)||!dt.is_finite()||dt<=0.{return None}
        let (right,_,back)=self.basis();let mut movement=add(mul(right,axes.x),add(Vec3::new(0.,axes.y,0.),mul(back,-axes.z)));
        let n=len(movement);if n>1.{movement=mul(movement,1./n)}
        let speed=(self.scene.radius*0.8).max(0.1)*if fast{4.}else{1.};
        self.target=add(self.target,mul(movement,speed*dt.min(0.1)));self.checked()
    }
    pub fn switch(mut self,projection:Projection)->Option<Self>{
        if projection==self.projection{return Some(self)}
        let h=self.height();
        if projection==Projection::Orthographic{self.ortho_height=h;}
        else{self.distance=h/(FOV/2.).to_radians().tan();}
        self.projection=projection;self.checked()
    }
    pub fn axis(mut self,axis:Axis)->Option<Self>{
        self=self.switch(Projection::Orthographic)?;
        (self.yaw,self.pitch)=match axis{Axis::Front=>(0.,0.),Axis::Back=>(-180.,0.),Axis::Left=>(-90.,0.),Axis::Right=>(90.,0.),Axis::Top=>(0.,-90.),Axis::Bottom=>(0.,90.)};self.checked()
    }
}
#[cfg(test)]mod tests{
 use super::*;
 fn nav()->Navigation{Navigation::fitted(Bounds{center:Vec3::new(10.,0.,0.),radius:20.},Projection::Perspective).unwrap()}
 #[test]fn orbit_and_fly_look_preserve_different_pivots(){
  let n=nav();let orbit=n.orbit(40.,20.).unwrap();assert_eq!(orbit.target,n.target);assert_ne!(orbit.position(),n.position());
  let fly=n.fly_look(40.,20.).unwrap();assert!(len(sub(fly.position(),n.position()))<1e-8);
  assert_eq!(n.orbit(0.,1e9).unwrap().pitch,-89.9);
 }
 #[test]fn projection_continuity_and_axes(){
  let n=nav();let ortho=n.switch(Projection::Orthographic).unwrap();assert!((n.height()-ortho.height()).abs()<1e-8);
  assert!((ortho.switch(Projection::Perspective).unwrap().distance-n.distance).abs()<1e-8);
  let top=n.axis(Axis::Top).unwrap();assert_eq!(top.pitch,-90.);assert!(top.position().y>top.target.y);assert_eq!(top.pose().unwrap().projection,0);
 }
 #[test]fn pan_zoom_fly_frame_bounded(){
  let n=nav();assert_ne!(n.pan(20.,0.,720.).unwrap().target,n.target);
  assert!(n.zoom(120.).unwrap().distance<n.distance);
  let f=n.fly_move(Vec3::new(1.,0.,1.),0.1,false).unwrap();assert!(len(sub(f.target,n.target))<=n.scene.radius*0.08+1e-8);
  assert!(n.zoom(f64::NAN).is_none());assert!(n.pan(2.,3.,0.).is_none());
  let b=Bounds{center:Vec3::new(60.,20.,0.),radius:1.};assert_eq!(n.frame(b).unwrap().target,b.center);
 }
}
