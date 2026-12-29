//! Bounded, typed XY shape authoring; no runtime rendering or physics simulation.
use super::{Affine2,Value,ValueKind,Vec2,Vec3};
pub const MAX_POINTS:usize=256;
const EPS:f64=1e-8;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Topology{Open,Closed}
fn finite(p:Vec2)->bool{p.x.is_finite()&&p.y.is_finite()}
fn dist(a:Vec2,b:Vec2)->f64{(a.x-b.x).hypot(a.y-b.y)}
fn cross(a:Vec2,b:Vec2,c:Vec2)->f64{(b.x-a.x)*(c.y-a.y)-(b.y-a.y)*(c.x-a.x)}
fn intersects(a:Vec2,b:Vec2,c:Vec2,d:Vec2)->bool{
    let x=cross(a,b,c);let y=cross(a,b,d);let z=cross(c,d,a);let w=cross(c,d,b);
    if ![x,y,z,w].iter().all(|v|v.is_finite()){return true}
    let on=|a:Vec2,b:Vec2,p:Vec2,v:f64|v.abs()<=EPS&&p.x>=a.x.min(b.x)-EPS&&p.x<=a.x.max(b.x)+EPS&&p.y>=a.y.min(b.y)-EPS&&p.y<=a.y.max(b.y)+EPS;
    ((x>EPS&&y< -EPS||x< -EPS&&y>EPS)&&(z>EPS&&w< -EPS||z< -EPS&&w>EPS))
        ||on(a,b,c,x)||on(a,b,d,y)||on(c,d,a,z)||on(c,d,b,w)
}
pub fn decode(value:&Value,kind:ValueKind)->Result<Vec<Vec3>,String>{
    let Value::Array(items)=value else{return Err("Expected a typed point array".into())};
    if items.len()>MAX_POINTS{return Err("Point limit exceeded".into())}
    items.iter().map(|v|{
        let p=match (kind,v){
            (ValueKind::Vec2,Value::Vec2(p))=>Vec3::new(p.x,p.y,0.),
            (ValueKind::Vec3,Value::Vec3(p))=>*p,
            _=>return Err("Point kind mismatch".into()),
        };
        if p.x.is_finite()&&p.y.is_finite()&&p.z.is_finite(){Ok(p)}else{Err("Nonfinite point".into())}
    }).collect()
}
pub fn encode(points:&[Vec3],kind:ValueKind)->Value{
    Value::Array(points.iter().map(|p|if kind==ValueKind::Vec2{Value::Vec2(Vec2::new(p.x,p.y))}else{Value::Vec3(*p)}).collect())
}
pub fn xy(p:Vec3)->Vec2{Vec2::new(p.x,p.y)}
pub fn validate(points:&[Vec3],topology:Topology)->Result<(),String>{
    let min=if topology==Topology::Closed{3}else{2};
    if !(min..=MAX_POINTS).contains(&points.len()){return Err(format!("Need {min}–{MAX_POINTS} points"))}
    if points.iter().any(|p|!finite(xy(*p))||!p.z.is_finite()){return Err("Nonfinite point".into())}
    if points.windows(2).any(|w|{let d=dist(xy(w[0]),xy(w[1]));!d.is_finite()||d<=EPS}){return Err("Coincident edge vertices".into())}
    if topology==Topology::Closed{
        let n=points.len();let p:Vec<_>=points.iter().copied().map(xy).collect();
        for i in 0..n{for j in i+1..n{if dist(p[i],p[j])<=EPS{return Err("Duplicate polygon vertex".into())}}}
        let area=(1..n-1).map(|i|cross(p[0],p[i],p[i+1])).sum::<f64>();
        if !area.is_finite()||area.abs()<=EPS{return Err("Degenerate polygon area".into())}
        for i in 0..n{
            // Adjacent collinear backtracking is also invalid.
            let a=p[i];let b=p[(i+1)%n];let c=p[(i+2)%n];
            if cross(a,b,c).abs()<=EPS&&(a.x-b.x)*(c.x-b.x)+(a.y-b.y)*(c.y-b.y)>EPS{return Err("Overlapping adjacent edges".into())}
            for j in i+1..n{if j==i+1||i==0&&j==n-1{continue}
                if intersects(p[i],p[(i+1)%n],p[j],p[(j+1)%n]){return Err("Self-intersecting polygon".into())}
            }
        }
    }
    Ok(())
}
pub fn edges(n:usize,t:Topology)->impl Iterator<Item=(usize,usize)>{
    let count=if n<2{0}else if t==Topology::Closed{n}else{n-1};
    (0..count).map(move|i|(i,(i+1)%n))
}
pub fn inverse(frame:Affine2)->Option<Affine2>{
    let inv=frame.inverse()?;
    [frame.a,frame.b,frame.c,frame.d,frame.tx,frame.ty,inv.a,inv.b,inv.c,inv.d,inv.tx,inv.ty].iter().all(|v|v.is_finite()).then_some(inv)
}
pub fn move_point(points:&[Vec3],index:usize,frame:Affine2,world:Vec2)->Option<Vec<Vec3>>{
    let local=inverse(frame)?.apply(world);if !finite(local){return None}
    let mut next=points.to_vec();let p=next.get_mut(index)?;p.x=local.x;p.y=local.y;Some(next)
}
pub fn insert(points:&[Vec3],edge:usize,t:f64,topology:Topology)->Option<Vec<Vec3>>{
    if points.len()>=MAX_POINTS||!t.is_finite()||t<=0.||t>=1.{return None}
    let (a,b)=edges(points.len(),topology).find(|(i,_)|*i==edge)?;
    let p=points[a];let q=points[b];let lerp=|x:f64,y:f64|x+(y-x)*t;
    let mut next=points.to_vec();next.insert(a+1,Vec3::new(lerp(p.x,q.x),lerp(p.y,q.y),lerp(p.z,q.z)));Some(next)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn v(x:f64,y:f64,z:f64)->Vec3{Vec3::new(x,y,z)}
    #[test]fn concave_and_crossed_shapes(){
        let good=[v(0.,0.,0.),v(4.,0.,0.),v(2.,1.,0.),v(4.,4.,0.),v(0.,4.,0.)];
        assert!(validate(&good,Topology::Closed).is_ok());
        let bad=[v(0.,0.,0.),v(4.,4.,0.),v(0.,4.,0.),v(5.,0.,0.)];
        assert!(validate(&bad,Topology::Closed).is_err());
        assert!(validate(&bad,Topology::Open).is_ok());
        assert!(validate(&[good[0],good[1],good[0]],Topology::Closed).is_err());
        assert!(validate(&[good[0]],Topology::Open).is_err());
    }
    #[test]fn reflected_affine_keeps_z_and_insert_interpolates(){
        let frame=Affine2::from_trs(Vec2::new(15.,20.),36.,Vec2::new(-2.,3.));
        let points=[v(0.,0.,7.),v(4.,0.,11.)];
        let moved=move_point(&points,0,frame,frame.apply(Vec2::new(1.,2.))).unwrap();
        assert!((moved[0].x-1.).abs()<EPS&&(moved[0].y-2.).abs()<EPS);assert_eq!(moved[0].z,7.);
        assert_eq!(insert(&points,0,0.25,Topology::Open).unwrap()[1],v(1.,0.,8.));
        assert!(move_point(&points,0,Affine2::from_trs(Vec2::default(),0.,Vec2::new(0.,1.)),Vec2::default()).is_none());
    }
    #[test]fn typed_decode_never_flattens_mixed_or_nonfinite(){
        assert!(decode(&Value::Array(vec![Value::Vec2(Vec2::default()),Value::Vec3(v(1.,2.,3.))]),ValueKind::Vec2).is_err());
        assert!(decode(&Value::Array(vec![Value::Vec3(v(1.,2.,f64::NAN))]),ValueKind::Vec3).is_err());
    }
}
