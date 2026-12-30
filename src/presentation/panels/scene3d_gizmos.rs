//! 3D component helper geometry. Rendered only by Scene3dPanel via the
//! extension registry, never by the Engine/Game or the 2D scene drawers.
use crate::{domain::{Vec2,Vec3,Value,ValueKind},extension::{api::{SceneDrawer3d,SceneGizmo3d,GizmoLine3d},registry::ExtensionHost},application::scene3d_edit};
use egui::Color32;
use std::rc::Rc;

const CAMERA:Color32=Color32::from_rgb(94,181,255);
const LIGHT:Color32=Color32::from_rgb(255,219,101);
const COLLIDER:Color32=Color32::from_rgb(104,239,135);
const PATH:Color32=Color32::from_rgb(215,157,255);
#[derive(Clone,Copy)]enum Kind{Camera,Light,Box,Circle,Polygon,Line,Path}
struct Builtin(Kind);
pub(crate) fn register(h:&mut ExtensionHost<'_>){
    for (id,kind) in [("cc.Camera",Kind::Camera),("cc.DirectionalLight",Kind::Light),
        ("cc.BoxCollider2D",Kind::Box),("cc.CircleCollider2D",Kind::Circle),("cc.PolygonCollider2D",Kind::Polygon),
        ("cc.Line",Kind::Line),("*",Kind::Path)]{h.register_scene_drawer3d(id,Rc::new(Builtin(kind)));}
}
fn finite(v:Vec3)->bool{[v.x,v.y,v.z].into_iter().all(|x|x.is_finite()&&x.abs()<=2e6)}
fn line(out:&mut Vec<GizmoLine3d>,a:Vec3,b:Vec3,c:Color32){if out.len()<4096&&finite(a)&&finite(b)&&a!=b{out.push(GizmoLine3d{a,b,color:c});}}
fn poly(out:&mut Vec<GizmoLine3d>,p:&[Vec3],closed:bool,color:Color32){
    for w in p.windows(2){line(out,w[0],w[1],color);}
    if closed&&p.len()>=3{line(out,p[p.len()-1],p[0],color);}
}
fn points(v:Option<Value>,kind:ValueKind)->Option<Vec<Vec3>>{
    let Some(Value::Array(a))=v else{return None};if a.len()>256{return None}
    a.into_iter().map(|p|{let p=match(p,kind){(Value::Vec2(v),ValueKind::Vec2)=>Vec3::new(v.x,v.y,0.),(Value::Vec3(v),ValueKind::Vec3)=>v,_=>return None};finite(p).then_some(p)}).collect()
}
fn number(d:&SceneGizmo3d<'_>,name:&str)->Option<f64>{d.value(name)?.as_f64().filter(|v|v.is_finite())}
fn camera(d:&SceneGizmo3d<'_>)->Option<Vec<GizmoLine3d>>{
    let near=number(d,"near")?;let far=number(d,"far")?;
    if near<=0.||far<=near||far>2e6||!d.aspect.is_finite()||d.aspect<=0.||d.aspect>100.{return None}
    let half=match d.value("projection")?{
        Value::Enum(1)=>{let f=number(d,"fov")?;if !(1. ..179.).contains(&f){return None}let slope=(f/2.).to_radians().tan();[near*slope,far*slope]},
        Value::Enum(0)=>{let h=number(d,"orthoHeight")?;if h<=0.||h>1e5{return None}[h,h]},
        _=>return None,
    };
    let corners=|depth:f64,h:f64|[(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)].map(|(x,y)|(d.rigid)(Vec3::new(x*h*d.aspect,y*h,-depth)));
    let a=corners(near,half[0]);let b=corners(far,half[1]);let mut out=vec![];
    poly(&mut out,&a,true,CAMERA);poly(&mut out,&b,true,CAMERA);for i in 0..4{line(&mut out,a[i],b[i],CAMERA);}Some(out)
}
impl SceneDrawer3d for Builtin{
    fn lines(&self,d:&SceneGizmo3d<'_>)->Vec<GizmoLine3d>{
        let mut out=vec![];
        let offset=d.value("offset").and_then(|v|v.as_vec2()).unwrap_or(Vec2::new(0.,0.));
        let p2=|x:f64,y:f64|(d.world)(Vec3::new(x+offset.x,y+offset.y,0.));
        match self.0{
            Kind::Camera=>return camera(d).unwrap_or_default(),
            Kind::Light=>{
                let k=d.icon_scale.clamp(0.15,10.);
                let c=d.value("color").and_then(|v|v.as_color()).map_or(LIGHT,|v|Color32::from_rgb(v.r,v.g,v.b));
                let pos=|x,y,z|(d.rigid)(Vec3::new(x*k,y*k,z*k));
                for (x,y) in [(0.,0.),(0.4,0.),(-0.4,0.),(0.,0.4),(0.,-0.4)]{
                    let end=pos(x,y,-1.8);line(&mut out,pos(x,y,0.),end,c);
                    line(&mut out,end,pos(x-0.16,y,-1.45),c);line(&mut out,end,pos(x+0.16,y,-1.45),c);
                }
            }
            Kind::Box=>if let Some(size)=d.value("size").and_then(|v|v.as_vec2()){
                if size.x>0.&&size.y>0.{let pts=[(-1.,-1.),(1.,-1.),(1.,1.),(-1.,1.)].map(|(x,y)|p2(x*size.x/2.,y*size.y/2.));poly(&mut out,&pts,true,COLLIDER);}
            },
            Kind::Circle=>if let Some(radius)=number(d,"radius").filter(|r|*r>0.){
                let pts=(0..48).map(|i|{let a=i as f64*std::f64::consts::TAU/48.;p2(a.cos()*radius,a.sin()*radius)}).collect::<Vec<_>>();
                poly(&mut out,&pts,true,COLLIDER);
            },
            Kind::Polygon=>if let Some(pts)=points(d.value("points"),ValueKind::Vec2){let pts=pts.into_iter().map(|p|p2(p.x,p.y)).collect::<Vec<_>>();poly(&mut out,&pts,true,COLLIDER);},
            Kind::Line=>if let Some(pts)=points(d.value("positions"),ValueKind::Vec3){
                let world=d.value("worldSpace").and_then(|v|v.as_bool()).unwrap_or(false);
                let pts=pts.into_iter().map(|p|if world{p}else{(d.world)(p)}).collect::<Vec<_>>();poly(&mut out,&pts,false,PATH);
            },
            Kind::Path=>{
                if !d.selected||d.component.type_id.starts_with("cc."){return out}
                if let Some(schema)=d.schema{
                    for field in schema.properties.iter().filter(|p|!p.hidden&&p.kind==ValueKind::Array&&
                        matches!(p.element_kind,Some(ValueKind::Vec2|ValueKind::Vec3))&&
                        matches!(p.name.to_ascii_lowercase().as_str(),"path"|"points"|"positions"|"waypoints")){
                        if let Some(pts)=points(d.value(&field.name),field.element_kind.unwrap()){
                            let pts=pts.into_iter().map(d.world).collect::<Vec<_>>();poly(&mut out,&pts,false,PATH);
                        }
                    }
                }
            }
        }out
    }
}
#[derive(Default,Clone,Copy,Debug,PartialEq,Eq)]pub(crate) enum Mode{Off,#[default]Selected,All}
pub(crate) fn collect(ctx:&crate::application::EditorContext,reg:&crate::extension::registry::Registries,mode:Mode,radius:f64)->Vec<GizmoLine3d>{
    if mode==Mode::Off{return vec![]}
    let mut out=vec![];
    let aspect=ctx.profile.project.design_width/ctx.profile.project.design_height;
    for n in ctx.scene.nodes().filter(|n|ctx.editor_node_visible(n.id)&&ctx.scene.active_in_hierarchy(n.id)){
        let selected=ctx.selection.nodes().contains(&n.id);
        if mode==Mode::Selected&&!selected{continue}
        let Some((world,rigid))=scene3d_edit::world_frames(&ctx.scene,n.id)else{continue};
        for component in n.components.iter().filter(|c|c.enabled){
            let local=|p|world.point(p);let rotate=|p|rigid.point(p);
            let d=SceneGizmo3d{node:n,component,schema:ctx.schemas.get(&component.type_id),world:&local,rigid:&rotate,aspect,icon_scale:radius*0.05,selected};
            for (_,drawer) in reg.scene_drawers3d.get(&component.type_id).into_iter().flatten().chain(reg.scene_drawers3d.get("*").into_iter().flatten()){
                for l in drawer.lines(&d).into_iter().take(4096){
                    if finite(l.a)&&finite(l.b)&&l.a!=l.b{out.push(l);}
                    if out.len()>=8192{return out}
                }
            }
        }
    }out
}

#[cfg(test)]mod tests{
 use super::*;use crate::{domain::{Scene,NodeId,Component,ComponentId},extension::registry::Registries,application::messages::MessageRouter};
 fn component(kind:&str,props:Vec<(&str,Value)>)->Component{Component{id:ComponentId(3),type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()}}
 #[test]fn frustum_extent_and_authored_shape_use_distinct_frames(){
    let scene=Scene::new("fixture");let node=scene.node(scene.root).unwrap();
    let cam=component("cc.Camera",vec![("near",Value::Float(1.)),("far",Value::Float(8.)),("projection",Value::Enum(1)),("fov",Value::Float(90.))]);
    let local=|p:Vec3|Vec3::new(p.x*2.+3.,p.y*3.+4.,p.z);let rigid=|p:Vec3|p;
    let env=SceneGizmo3d{node,component:&cam,schema:None,world:&local,rigid:&rigid,aspect:2.,icon_scale:1.,selected:true};
    let lines=Builtin(Kind::Camera).lines(&env);assert_eq!(lines.len(),12);
    assert!((lines[0].a.x+2.).abs()<1e-8&&(lines[0].a.y+1.).abs()<1e-8&&lines[0].a.z== -1.);
    let circle=component("cc.CircleCollider2D",vec![("radius",Value::Float(1.)),("offset",Value::Vec2(Vec2::new(2.,3.)))]);
    let env=SceneGizmo3d{component:&circle,..env};let c=Builtin(Kind::Circle).lines(&env);
    assert_eq!(c.len(),48);assert_eq!(c[0].a,Vec3::new(9.,13.,0.));
    let path=component("cc.Line",vec![("worldSpace",Value::Bool(true)),("positions",Value::Array(vec![Value::Vec3(Vec3::ZERO),Value::Vec3(Vec3::ONE)]))]);
    let env=SceneGizmo3d{component:&path,..env};let p=Builtin(Kind::Line).lines(&env);
    assert_eq!(p,vec![GizmoLine3d{a:Vec3::ZERO,b:Vec3::ONE,color:PATH}]);
 }
 #[test]fn registry_modes_visibility_and_removal_are_editor_only(){
    let f=crate::infrastructure::layout_save_fixture::LayoutSaveFixture::new();let mut ctx=f.open();
    let mut reg=Registries::default();let mut router=MessageRouter::default();
    register(&mut ExtensionHost{owner:"overlay-test".into(),reg:&mut reg,router:&mut router,ctx:&mut ctx,contributed:vec![]});
    assert!(reg.scene_drawers.is_empty());assert_eq!(reg.scene_drawers3d.len(),7);
    let camera=NodeId(2);ctx.selection.select_node(camera);
    let original=ctx.scene.clone();let before=f.bytes();
    assert_eq!(collect(&ctx,&reg,Mode::Off,10.).len(),0);
    assert_eq!(collect(&ctx,&reg,Mode::Selected,10.).len(),12);
    assert!(ctx.set_editor_node_hidden(camera,true));assert!(collect(&ctx,&reg,Mode::All,10.).is_empty());
    assert!(ctx.set_editor_node_hidden(camera,false));reg.remove_owner("overlay-test");
    assert!(collect(&ctx,&reg,Mode::All,10.).is_empty());
    assert_eq!(ctx.scene,original);assert!(ctx.history.is_empty());f.assert_unchanged(&before);
 }
}
