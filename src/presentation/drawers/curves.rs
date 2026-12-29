//! Named schema drawers: normalized linear curve and color ramp previews. No
//! new runtime Value kind or animation evaluation path.
use crate::{application::complex_properties::{curve_keys,gradient_keys,sample_curve,sample_gradient,element_default,MAX_ELEMENTS},
    domain::{Color,PropertySchema,Value,ValueKind,Vec2},extension::api::{DrawEnv,PropertyDrawer}};
use egui::{Color32,Ui,Stroke,pos2,vec2};
pub struct CurveDrawer;
pub struct GradientDrawer;
fn color(c:Color)->Color32{Color32::from_rgba_unmultiplied(c.r,c.g,c.b,c.a)}
fn next_time(times:&[f64])->Option<f64>{
    if times.len()<2{return None}
    times.windows(2).max_by(|a,b|(a[1]-a[0]).total_cmp(&(b[1]-b[0]))).and_then(|w|{let mid=(w[0]+w[1])*0.5;(mid>w[0]&&mid<w[1]).then_some(mid)})
}
impl PropertyDrawer for CurveDrawer{
    fn ui(&self,ui:&mut Ui,p:&PropertySchema,v:&mut Value,_env:&DrawEnv)->bool{
        if p.kind!=ValueKind::Array||p.element_kind!=Some(ValueKind::Vec2){ui.weak("Curve needs a Vec2 array schema");return false}
        let Ok(mut keys)=curve_keys(v)else{ui.weak("Invalid curve source; retained unchanged");return false};
        let before=keys.clone();
        ui.strong(p.label());
        let (rect,_)=ui.allocate_exact_size(vec2(ui.available_width().max(130.),110.),egui::Sense::hover());
        let paint=ui.painter_at(rect);paint.rect_filled(rect,4.,Color32::from_rgb(18,28,42));
        if keys.len()>=2{
            let min=keys.iter().map(|k|k.y).fold(f64::INFINITY,f64::min);let max=keys.iter().map(|k|k.y).fold(f64::NEG_INFINITY,f64::max);
            let span=(max-min).max(1e-9);
            let map=|x:f64,y:f64|pos2(rect.left()+rect.width()*x as f32,rect.bottom()-rect.height()*((y-min)/span) as f32);
            for x in 0..64{let a=x as f64/64.;let b=(x+1) as f64/64.;paint.line_segment([map(a,sample_curve(&keys,a)),map(b,sample_curve(&keys,b))],Stroke::new(2.,Color32::LIGHT_GREEN));}
            for k in &keys{paint.circle_filled(map(k.x,k.y),3.,Color32::WHITE);}
        }
        ui.add_enabled_ui(!p.readonly,|ui|{
            if keys.is_empty()&&ui.button("Initialize curve").clicked(){keys=vec![Vec2::new(0.,0.),Vec2::new(1.,1.)];}
            let mut remove=None;
            let len=keys.len();
            for i in 0..len{
                let low=if i==0{0.}else{keys[i-1].x+1e-6};let hi=if i+1==len{1.}else{keys[i+1].x-1e-6};
                ui.push_id(i,|ui|ui.horizontal_wrapped(|ui|{
                    ui.label("T");if low<=hi{ui.add(egui::DragValue::new(&mut keys[i].x).range(low..=hi).speed(0.005));}else{ui.label(format!("{:.6}",keys[i].x));}
                    ui.label("Value");ui.add(egui::DragValue::new(&mut keys[i].y).speed(0.01).range(-1e9..=1e9));
                    if ui.add_enabled(len>2,egui::Button::new("Remove")).clicked(){remove=Some(i);}
                }));
            }
            if let Some(i)=remove{keys.remove(i);}
            if ui.add_enabled(keys.len()>=2&&keys.len()<MAX_ELEMENTS,egui::Button::new("+ Key")).clicked(){
                let times:Vec<_>=keys.iter().map(|k|k.x).collect();if let Some(t)=next_time(&times){let y=sample_curve(&keys,t);let i=keys.partition_point(|k|k.x<t);keys.insert(i,Vec2::new(t,y));}
            }
        });
        if keys!=before{
            let new=Value::Array(keys.into_iter().map(Value::Vec2).collect());
            if curve_keys(&new).is_ok(){*v=new;return true}
        }false
    }
}
fn stop(mut item:Value,t:f64,c:Color)->Value{
    if let Value::Object{fields,..}=&mut item{fields.insert("position".into(),Value::Float(t));fields.insert("color".into(),Value::Color(c));}item
}
impl PropertyDrawer for GradientDrawer{
    fn ui(&self,ui:&mut Ui,p:&PropertySchema,v:&mut Value,env:&DrawEnv)->bool{
        let Some(ty)=p.object_type.as_deref()else{ui.weak("Gradient stop class missing");return false};
        if p.kind!=ValueKind::Array||p.element_kind!=Some(ValueKind::Object){ui.weak("Gradient needs a typed stop record array");return false}
        let valid=env.schemas.get(ty).filter(|s|s.serializable).is_some_and(|s|s.property("position").is_some_and(|p|p.kind==ValueKind::Float&&!p.hidden&&!p.readonly)&&s.property("color").is_some_and(|p|p.kind==ValueKind::Color&&!p.hidden&&!p.readonly));
        if !valid{ui.weak("Gradient stop requires editable position: float and color: Color");return false}
        let Ok(mut keys)=gradient_keys(v,ty)else{ui.weak("Invalid gradient source; retained unchanged");return false};
        let Value::Array(original)=v else{return false};let mut items=original.clone();
        ui.strong(p.label());
        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width().max(130.),36.),egui::Sense::hover());
        let painter=ui.painter_at(r);for i in 0..128{let a=i as f32/128.;let b=(i+1) as f32/128.;painter.rect_filled(egui::Rect::from_min_max(pos2(r.left()+a*r.width(),r.top()),pos2(r.left()+b*r.width(),r.bottom())),0.,color(sample_gradient(&keys,a as f64)));}
        ui.add_enabled_ui(!p.readonly,|ui|{
            if keys.is_empty()&&ui.button("Initialize gradient").clicked()&&let Ok(base)=element_default(env.schemas,p){
                keys=vec![(0.,Color::rgba(0,0,0,255)),(1.,Color::WHITE)];items=keys.iter().map(|(t,c)|stop(base.clone(),*t,*c)).collect();
            }
            let len=keys.len();let mut remove=None;
            for i in 0..len{
                let low=if i==0{0.}else{keys[i-1].0+1e-6};let hi=if i+1==len{1.}else{keys[i+1].0-1e-6};
                ui.push_id(i,|ui|ui.horizontal_wrapped(|ui|{
                    ui.label("T");if low<=hi{ui.add(egui::DragValue::new(&mut keys[i].0).range(low..=hi).speed(0.005));}
                    let c=keys[i].1;let mut rgba=[c.r,c.g,c.b,c.a];
                    for ch in &mut rgba{ui.add(egui::DragValue::new(ch).range(0..=255));}
                    keys[i].1=Color::rgba(rgba[0],rgba[1],rgba[2],rgba[3]);
                    if ui.add_enabled(len>2,egui::Button::new("Remove")).clicked(){remove=Some(i);}
                }));
            }
            if let Some(i)=remove{items.remove(i);keys.remove(i);}
            if ui.add_enabled(keys.len()>=2&&keys.len()<MAX_ELEMENTS,egui::Button::new("+ Stop")).clicked(){
                let times:Vec<_>=keys.iter().map(|k|k.0).collect();
                if let Some(t)=next_time(&times)&&let Ok(base)=element_default(env.schemas,p){let c=sample_gradient(&keys,t);let i=keys.partition_point(|k|k.0<t);keys.insert(i,(t,c));items.insert(i,base);}
            }
        });
        let new=Value::Array(items.into_iter().zip(keys).map(|(item,(t,c))|stop(item,t,c)).collect());
        if new!=*v&&gradient_keys(&new,ty).is_ok(){*v=new;true}else{false}
    }
}
