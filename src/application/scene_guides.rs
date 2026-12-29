//! Session-local Scene View guide and snap preferences, not serialized into content.
//! Parked with EditorNodeState by the existing document/prefab stage machinery.

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn guide_mutations_are_bounded_finite_and_stable(){
        let mut s=SceneGuides::default();
        assert!(s.add(GuideAxis::X,f64::NAN).is_none());
        let a=s.add(GuideAxis::X,12.).unwrap();
        let b=s.add(GuideAxis::Y,-9.).unwrap();
        assert_ne!(a,b);
        assert!(s.move_to(a,20.));
        assert!(!s.move_to(a,f64::INFINITY));
        assert_eq!(s.lines()[0].value,20.);
        assert!(s.remove(a));
        assert_eq!(s.lines()[0].id,b);
        for i in 1..MAX_GUIDES{assert!(s.add(GuideAxis::X,i as f64).is_some());}
        assert!(s.add(GuideAxis::Y,0.).is_none());
        s.clear();assert!(s.lines().is_empty());
    }
}

pub const MAX_GUIDES:usize=128;
const MAX_COORD:f64=1.0e9;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum GuideAxis{X,Y}
impl GuideAxis{
    pub fn label(self)->&'static str{match self{Self::X=>"Vertical X",Self::Y=>"Horizontal Y"}}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Guide{pub id:u64,pub axis:GuideAxis,pub value:f64}
#[derive(Clone,Debug)]
pub struct SceneGuides{
    lines:Vec<Guide>,
    next:u64,
    pub rulers:bool,
    pub visible:bool,
    pub grid_snap:bool,
    pub vertex_snap:bool,
    pub edge_snap:bool,
    pub guide_snap:bool,
    pub smart_snap:bool,
    pub radius:f32,
}
impl Default for SceneGuides{
    fn default()->Self{Self{lines:vec![],next:1,rulers:true,visible:true,grid_snap:false,vertex_snap:false,edge_snap:false,guide_snap:true,smart_snap:false,radius:12.}}
}
impl SceneGuides{
    pub fn lines(&self)->&[Guide]{&self.lines}
    fn valid(value:f64)->bool{value.is_finite()&&value.abs()<=MAX_COORD}
    pub fn add(&mut self,axis:GuideAxis,value:f64)->Option<u64>{
        if self.lines.len()>=MAX_GUIDES||!Self::valid(value){return None}
        let id=self.next;self.next=self.next.checked_add(1)?;
        self.lines.push(Guide{id,axis,value});Some(id)
    }
    pub fn move_to(&mut self,id:u64,value:f64)->bool{
        if !Self::valid(value){return false}
        let Some(g)=self.lines.iter_mut().find(|g|g.id==id)else{return false};
        g.value=value;true
    }
    pub fn remove(&mut self,id:u64)->bool{
        let before=self.lines.len();self.lines.retain(|g|g.id!=id);self.lines.len()!=before
    }
    pub fn clear(&mut self){self.lines.clear();}
}
