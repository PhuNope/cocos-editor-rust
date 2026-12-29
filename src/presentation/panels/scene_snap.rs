//! Geometry snapping in the existing 2D authoring frame.
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn segment_projection_uses_actual_edge_and_axis_intersection(){
        let p=Vec2::new(5.,4.);let a=Vec2::new(0.,0.);let b=Vec2::new(10.,10.);
        let free=segment_correction(p,a,b,None,10.).unwrap();
        assert!((free.x+0.5).abs()<1e-8 && (free.y-0.5).abs()<1e-8);
        let axis=segment_correction(p,a,b,Some(Vec2::new(1.,0.)),10.).unwrap();
        assert_eq!(axis,Vec2::new(-1.,0.));
        assert!(segment_correction(p,a,b,Some(Vec2::new(1.,0.)),0.5).is_none());
        assert!(segment_correction(Vec2::new(15.,14.),a,b,Some(Vec2::new(1.,0.)),10.).is_none());
    }
    #[test]
    fn smart_alignment_combines_independent_coordinates_and_preserves_constraint(){
        let source=[Vec2::new(0.,0.),Vec2::new(10.,10.)];
        let target=[Vec2::new(14.,16.),Vec2::new(24.,26.)];
        let mut candidates=Vec::new();
        add_bounds_candidates(&mut candidates,&source,&target,Vec2::new(3.,5.),None,2.);
        let hit=choose_alignment(&candidates,None,2.).unwrap();
        assert_eq!(hit.correction,Vec2::new(1.,1.));
        assert_eq!(hit.lines.len(),2);
        let mut constrained=Vec::new();
        add_bounds_candidates(&mut constrained,&source,&target,Vec2::new(3.,5.),Some(Vec2::new(1.,0.)),2.);
        assert_eq!(choose_alignment(&constrained,Some(Vec2::new(1.,0.)),2.).unwrap().correction,Vec2::new(1.,0.));
    }
}

use crate::domain::Vec2;
use crate::application::scene_guides::GuideAxis;
const EPS:f64=1e-9;
fn add(a:Vec2,b:Vec2)->Vec2{Vec2::new(a.x+b.x,a.y+b.y)}
fn sub(a:Vec2,b:Vec2)->Vec2{Vec2::new(a.x-b.x,a.y-b.y)}
fn mul(a:Vec2,t:f64)->Vec2{Vec2::new(a.x*t,a.y*t)}
fn dot(a:Vec2,b:Vec2)->f64{a.x*b.x+a.y*b.y}
fn cross(a:Vec2,b:Vec2)->f64{a.x*b.y-a.y*b.x}
pub(super) fn length(v:Vec2)->f64{v.x.hypot(v.y)}
fn finite(v:Vec2)->bool{v.x.is_finite()&&v.y.is_finite()}

#[derive(Clone,Copy,Debug)]
pub(super) struct AlignLine{pub axis:GuideAxis,pub value:f64}
#[derive(Clone,Copy,Debug)]
pub(super) struct AlignCandidate{correction:Vec2,line:AlignLine}
#[derive(Clone,Debug)]
pub(super) struct AlignHit{pub correction:Vec2,pub lines:Vec<AlignLine>}
pub(super) fn bounds(points:&[Vec2])->Option<(Vec2,Vec2)>{
    let mut points=points.iter().copied().filter(|p|finite(*p));let first=points.next()?;
    Some(points.fold((first,first),|(lo,hi),p|(Vec2::new(lo.x.min(p.x),lo.y.min(p.y)),Vec2::new(hi.x.max(p.x),hi.y.max(p.y)))))
}
fn coords(lo:Vec2,hi:Vec2,axis:GuideAxis)->[f64;3]{
    match axis{GuideAxis::X=>[lo.x,(lo.x+hi.x)*0.5,hi.x],GuideAxis::Y=>[lo.y,(lo.y+hi.y)*0.5,hi.y]}
}
fn candidate(out:&mut Vec<AlignCandidate>,axis:GuideAxis,from:f64,to:f64,direction:Option<Vec2>,radius:f64){
    let offset=to-from;
    let correction=match (axis,direction){
        (GuideAxis::X,None)=>Vec2::new(offset,0.),
        (GuideAxis::Y,None)=>Vec2::new(0.,offset),
        (GuideAxis::X,Some(d)) if d.x.abs()>EPS=>mul(d,offset/d.x),
        (GuideAxis::Y,Some(d)) if d.y.abs()>EPS=>mul(d,offset/d.y),
        _=>return
    };
    if finite(correction)&&length(correction)<=radius{out.push(AlignCandidate{correction,line:AlignLine{axis,value:to}})}
}
pub(super) fn add_guide_candidates(out:&mut Vec<AlignCandidate>,source:&[Vec2],axis:GuideAxis,value:f64,delta:Vec2,direction:Option<Vec2>,radius:f64){
    let Some((lo,hi))=bounds(source)else{return};
    let shift=match axis{GuideAxis::X=>delta.x,GuideAxis::Y=>delta.y};
    for from in coords(lo,hi,axis){candidate(out,axis,from+shift,value,direction,radius);}
}
pub(super) fn add_bounds_candidates(out:&mut Vec<AlignCandidate>,source:&[Vec2],target:&[Vec2],delta:Vec2,direction:Option<Vec2>,radius:f64){
    let Some((lo,hi))=bounds(target)else{return};
    for axis in [GuideAxis::X,GuideAxis::Y]{
        for to in coords(lo,hi,axis){add_guide_candidates(out,source,axis,to,delta,direction,radius);}
    }
}
pub(super) fn choose_alignment(candidates:&[AlignCandidate],direction:Option<Vec2>,radius:f64)->Option<AlignHit>{
    let nearest=|axis:Option<GuideAxis>|candidates.iter().filter(|c|axis.is_none_or(|a|c.line.axis==a))
        .min_by(|a,b|length(a.correction).total_cmp(&length(b.correction)));
    if direction.is_some(){
        let c=nearest(None)?;return Some(AlignHit{correction:c.correction,lines:vec![c.line]});
    }
    let x=nearest(Some(GuideAxis::X));let y=nearest(Some(GuideAxis::Y));
    match (x,y){
        (Some(x),Some(y))=>{
            let correction=add(x.correction,y.correction);
            if length(correction)<=radius{return Some(AlignHit{correction,lines:vec![x.line,y.line]});}
            let c=if length(x.correction)<=length(y.correction){x}else{y};Some(AlignHit{correction:c.correction,lines:vec![c.line]})
        }
        (Some(c),None)|(None,Some(c))=>Some(AlignHit{correction:c.correction,lines:vec![c.line]}),
        _=>None
    }
}
/// Correct a point to a finite world segment, either orthogonal projection
/// or the precise intersection with the selected gizmo axis.
pub(super) fn segment_correction(p:Vec2,a:Vec2,b:Vec2,direction:Option<Vec2>,radius:f64)->Option<Vec2>{
    if !finite(p)||!finite(a)||!finite(b)||!radius.is_finite()||radius<0.{return None}
    let edge=sub(b,a);let denom=dot(edge,edge);if denom<=EPS{return None;}
    let correction=if let Some(d)=direction{
        let div=cross(d,edge);if div.abs()<EPS{return None;}
        let offset=sub(a,p);
        let t=cross(offset,edge)/div;
        let u=cross(offset,d)/div;
        if !(0.0..=1.0).contains(&u){return None;}
        mul(d,t)
    }else{
        let u=(dot(sub(p,a),edge)/denom).clamp(0.,1.);
        sub(add(a,mul(edge,u)),p)
    };
    (finite(correction)&&length(correction)<=radius).then_some(correction)
}
#[derive(Clone,Copy,Debug)]
pub(super) struct EdgeHit{pub correction:Vec2,pub a:Vec2,pub b:Vec2,pub snapped:Vec2}
pub(super) fn nearest_edge(source:&[Vec2],targets:&[[Vec2;4]],delta:Vec2,direction:Option<Vec2>,radius:f64)->Option<EdgeHit>{
    let mut best:Option<EdgeHit>=None;
    for quad in targets{
        for i in 0..4{
            let a=quad[i];let b=quad[(i+1)%4];
            for &vertex in source{
                let p=add(vertex,delta);
                let Some(c)=segment_correction(p,a,b,direction,radius)else{continue;};
                if best.as_ref().is_none_or(|hit|length(c)<length(hit.correction)){
                    best=Some(EdgeHit{correction:c,a,b,snapped:add(p,c)});
                }
            }
        }
    }
    best
}
