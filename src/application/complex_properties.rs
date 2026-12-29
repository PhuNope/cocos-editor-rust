//! Typed detached edits over existing Array/Object Value wire format; no new
//! Engine types. Only changed subtrees are validated so opaque legacy fields
//! survive ordinary editing, but unknown data is never silently replaced.
use crate::domain::{Color,Vec2,Value,ValueKind,NodeId,PropertySchema,SchemaRegistry,scriptable::ScriptableAsset};
use super::{EditorContext,Selection,inspector_properties::{component_snapshot,PropertySnapshot,apply_component,EditMode,validate_value}};
pub const MAX_ELEMENTS:usize=256;
const MAX_DEPTH:usize=16;
const MAX_VALUES:usize=4096;

pub fn element_schema(p:&PropertySchema)->Result<PropertySchema,String>{
    let kind=p.element_kind.ok_or("Array element type missing")?;
    if kind==ValueKind::Array{return Err("Nested arrays need a declared record element type".into())}
    let mut e=p.clone();e.name="element".into();e.kind=kind;e.default=None;e.element_kind=None;e.group=None;e.header=None;e.space=None;e.tooltip=None;e.display_name=None;e.visible_if=None;e.hidden=false;e.ui=None;
    Ok(e)
}
pub fn element_default(schemas:&SchemaRegistry,p:&PropertySchema)->Result<Value,String>{
    let e=element_schema(p)?;
    if e.kind==ValueKind::Object{
        let ty=e.object_type.as_deref().ok_or("Record type missing")?;
        let schema=schemas.get(ty).filter(|s|s.serializable).ok_or("Unknown serializable record")?;
        Ok(Value::Object{type_id:ty.into(),fields:schema.default_props()})
    }else{Ok(e.default_value())}
}
fn bounds(value:&Value,depth:usize,budget:&mut usize)->Result<(),String>{
    if depth>MAX_DEPTH||*budget==0{return Err("Nested property budget exceeded".into())}
    *budget-=1;
    match value{
        Value::Array(a)=>{if a.len()>MAX_ELEMENTS{return Err("Array element limit exceeded".into())}for v in a{bounds(v,depth+1,budget)?}},
        Value::Object{fields,..}=>{if fields.len()>MAX_ELEMENTS{return Err("Record field limit exceeded".into())}for v in fields.values(){bounds(v,depth+1,budget)?}},
        _=>{}
    }Ok(())
}
pub fn validate_edit(ctx:&EditorContext,p:&PropertySchema,before:&Value,next:&Value)->Result<(),String>{
    if p.hidden||p.readonly{return Err("Property is hidden/read-only".into())}
    let mut budget=MAX_VALUES;bounds(next,0,&mut budget)?;
    validate_changed(ctx,p,Some(before),next,0)
}
fn validate_changed(ctx:&EditorContext,p:&PropertySchema,before:Option<&Value>,next:&Value,depth:usize)->Result<(),String>{
    if before==Some(next){return Ok(())}
    if depth>MAX_DEPTH||p.hidden||p.readonly{return Err(format!("Cannot modify protected field {}",p.name))}
    match (&p.kind,next){
        (ValueKind::Array,Value::Array(items))=>{
            let ep=element_schema(p)?;
            if p.ui.as_deref()==Some("curve"){curve_keys(next)?;}
            if p.ui.as_deref()==Some("gradient"){gradient_keys(next,p.object_type.as_deref().ok_or("Gradient stop record type missing")?)?;}
            let old=match before{Some(Value::Array(a))=>a.as_slice(),_=>&[]};
            for (i,v) in items.iter().enumerate(){
                // Reordering or duplicating exact values retains the complete
                // record payload rather than comparing unknown fields by index.
                if old.contains(v){continue}
                validate_changed(ctx,&ep,old.get(i),v,depth+1)?;
            }Ok(())
        }
        (ValueKind::Object,Value::Object{type_id,fields})=>{
            let ty=p.object_type.as_ref().ok_or("Object schema must declare record type")?;
            if ty!=type_id{return Err("Unexpected record type".into())}
            let schema=ctx.schemas.get(ty).filter(|s|s.serializable).ok_or("Unknown serializable record")?;
            let old=match before{Some(Value::Object{type_id,fields}) if type_id==ty=>Some(fields),Some(Value::Object{..})=>return Err("Cannot silently replace different record type".into()),_=>None};
            if let Some(old)=old{for (name,value) in old{if !fields.contains_key(name)||schema.property(name).is_none()&&fields.get(name)!=Some(value){return Err(format!("Opaque/removed record field {name} must be preserved"))}}}
            for (name,value) in fields{
                let previous=old.and_then(|m|m.get(name));
                if previous==Some(value){continue}
                let field=schema.property(name).ok_or_else(||format!("Unknown new record field {name}"))?;
                if field.hidden||field.readonly{
                    // New records may carry precisely the declared default.
                    if old.is_none()&&*value==field.default_value(){continue}
                    return Err(format!("Protected record field {name}"))
                }
                if field.visible_if.as_ref().is_some_and(|cond|!cond.holds(fields.get(&cond.property).cloned().or_else(||old.and_then(|m|m.get(&cond.property).cloned())).or_else(||schema.property(&cond.property).map(|p|p.default_value())).as_ref())){
                    if old.is_none()&&*value==field.default_value(){continue}
                    return Err(format!("Conditional field {name} is not visible"))
                }
                validate_changed(ctx,field,previous,value,depth+1)?;
            }
            Ok(())
        }
        _=>validate_value(ctx,p,next)
    }
}
pub fn curve_keys(value:&Value)->Result<Vec<Vec2>,String>{
    let Value::Array(a)=value else{return Err("Curve requires Vec2 array".into())};
    if a.len()>MAX_ELEMENTS||a.len()==1{return Err("Curve needs zero or at least two points".into())}
    let mut points=vec![];
    for v in a{let Value::Vec2(p)=v else{return Err("Curve point must be Vec2".into())};
        if !p.x.is_finite()||!p.y.is_finite()||!(0.0..=1.0).contains(&p.x)||points.last().is_some_and(|prev:&Vec2|prev.x>=p.x){return Err("Curve time must be finite and strictly ordered in [0,1]".into())}
        points.push(*p);
    }Ok(points)
}
pub fn sample_curve(keys:&[Vec2],t:f64)->f64{
    let Some(first)=keys.first()else{return 0.};if t<=first.x{return first.y}
    for k in keys.windows(2){if t<=k[1].x{let u=(t-k[0].x)/(k[1].x-k[0].x);return k[0].y+(k[1].y-k[0].y)*u}}
    keys.last().unwrap().y
}
pub fn gradient_keys(value:&Value,ty:&str)->Result<Vec<(f64,Color)>,String>{
    let Value::Array(a)=value else{return Err("Gradient requires record array".into())};
    if a.len()>MAX_ELEMENTS||a.len()==1{return Err("Gradient needs zero or at least two stops".into())}
    let mut stops=vec![];
    for v in a{
        let Value::Object{type_id,fields}=v else{return Err("Gradient stop must be a record".into())};
        if type_id!=ty{return Err("Wrong gradient stop type".into())}
        let Some(Value::Float(t))=fields.get("position")else{return Err("Gradient stop needs float position".into())};
        let Some(Value::Color(c))=fields.get("color")else{return Err("Gradient stop needs Color".into())};
        if !t.is_finite()||!(0.0..=1.0).contains(t)||stops.last().is_some_and(|p:&(f64,Color)|p.0>=*t){return Err("Gradient positions must be strictly ordered in [0,1]".into())}
        stops.push((*t,*c));
    }Ok(stops)
}
pub fn sample_gradient(keys:&[(f64,Color)],t:f64)->Color{
    let Some(first)=keys.first()else{return Color::WHITE};if t<=first.0{return first.1}
    for k in keys.windows(2){if t<=k[1].0{
        let u=(t-k[0].0)/(k[1].0-k[0].0);
        let lerp=|a:u8,b:u8|((a as f64)+(b as f64-a as f64)*u).round().clamp(0.,255.) as u8;
        return Color::rgba(lerp(k[0].1.r,k[1].1.r),lerp(k[0].1.g,k[1].1.g),lerp(k[0].1.b,k[1].1.b),lerp(k[0].1.a,k[1].1.a))
    }}keys.last().unwrap().1
}

#[derive(Clone,Debug,PartialEq)]
pub enum ComplexRequest{Component{nodes:Vec<NodeId>,type_id:String,nth:usize,property:String},Scriptable{url:String,property:String}}
#[derive(Clone,Debug,PartialEq)]
enum Binding{Component(PropertySnapshot),Scriptable{url:String,uuid:String,raw:String}}
#[derive(Clone,Debug)]
pub struct ComplexDraft{
    pub request:ComplexRequest,pub prop:PropertySchema,pub value:Value,pub original:Value,pub mixed:bool,pub replace_all:bool,
    binding:Binding,epoch:u64,version:u64,selection:Selection
}
impl ComplexDraft{
    pub fn capture(ctx:&EditorContext,request:ComplexRequest)->Result<Self,String>{
        if ctx.asset_identity_busy(){return Err("Complex property edit unavailable while busy".into())}
        let (binding,prop,original,mixed)=match &request{
            ComplexRequest::Component{nodes,type_id,nth,property}=>{
                let s=ctx.schemas.get(type_id).ok_or("Missing component schema")?;let p=s.property(property).ok_or("Missing property")?.clone();
                let snap=component_snapshot(ctx,nodes,s,*nth,&p)?;let original=snap.first.clone();let mixed=snap.mixed;
                (Binding::Component(snap),p,original,mixed)
            }
            ComplexRequest::Scriptable{url,property}=>{
                let scan=ctx.assets_repo().scan()?;let a=scan.iter().find(|a|a.url==*url&&!a.is_dir&&a.asset_type=="scriptable").ok_or("Data asset missing")?;
                let raw=ctx.assets_repo().read_dependency_text(url,512*1024)?;let doc=ScriptableAsset::from_json(&raw)?;
                let s=ctx.schemas.get(&doc.type_id).filter(|s|s.scriptable).ok_or("Missing ScriptableObject schema")?;
                let p=s.property(property).ok_or("Missing property")?.clone();
                if p.visible_if.as_ref().is_some_and(|c|!c.holds(doc.get(Some(s),&c.property).as_ref())){return Err("Property hidden by condition".into())}
                let original=doc.get(Some(s),property).ok_or("Missing value")?;
                (Binding::Scriptable{url:url.clone(),uuid:a.uuid.clone(),raw},p,original,false)
            }
        };
        if prop.hidden||prop.readonly||!matches!(prop.kind,ValueKind::Array|ValueKind::Object){return Err("Expected editable array/record".into())}
        let mut budget=MAX_VALUES;bounds(&original,0,&mut budget)?;
        Ok(Self{request,prop,value:original.clone(),original,mixed,replace_all:false,binding,epoch:ctx.scene_document_epoch(),version:ctx.history.version(),selection:ctx.selection.current().clone()})
    }
    pub fn apply(&self,ctx:&mut EditorContext)->Result<bool,String>{
        let current=Self::capture(ctx,self.request.clone())?;
        if self.binding!=current.binding||self.prop!=current.prop||self.epoch!=current.epoch||self.version!=current.version||self.selection!=current.selection{return Err("Complex draft stale; reopen".into())}
        if self.mixed&&!self.replace_all{return Err("Confirm replacement of mixed values before applying".into())}
        match &self.binding{
            Binding::Component(snap)=>apply_component(ctx,snap,&self.prop,self.value.clone(),EditMode::Replace,None),
            Binding::Scriptable{url,raw,..}=>{
                if self.value==self.original{return Ok(false)}
                validate_edit(ctx,&self.prop,&self.original,&self.value)?;
                let mut doc=ScriptableAsset::from_json(raw)?;doc.props.insert(self.prop.name.clone(),self.value.clone());
                if ctx.save_renderer_asset(url,raw,doc.to_json()){Ok(true)}else{Err("Data source changed; no edit applied".into())}
            }
        }
    }
}
