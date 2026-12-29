use std::collections::{BTreeMap,BTreeSet};
use serde_json::{Value as Json,json};
use crate::domain::{Scene,Value,NodeId};
use super::{Diagnostic,error,finite,vec3,reference};
use super::graph::Graph;
use super::registry::{ExportResolver,FieldRule};

pub(super) struct Encoder<'a> {
    pub scene: &'a Scene,
    pub graph: &'a Graph,
    pub resolver: &'a dyn ExportResolver,
}
impl Encoder<'_> {
    pub fn fields(&self, values:&BTreeMap<String,Value>, rules:&BTreeMap<String,FieldRule>, path:&str)
        -> Result<BTreeMap<String,Json>,Diagnostic> {
        let mut output=BTreeMap::new();
        let mut flags=BTreeMap::<String,u32>::new();
        let mut flag_bits=BTreeSet::new();
        for (name,value) in values {
            let field=format!("{path}.{name}");
            let rule=rules.get(name).ok_or_else(||error(&field,"unsupported property"))?;
            if rule.target.is_empty() || rule.target.starts_with("__") { return Err(error(&field,"invalid serialized field name")); }
            if rule.kind=="flag" {
                let bit=rule.bit.filter(|b|b.is_power_of_two()).ok_or_else(||error(&field,"invalid flag bit"))?;
                if !flag_bits.insert((rule.target.clone(),bit)) { return Err(error(&field,"duplicate flag bit")); }
                let Value::Bool(enabled)=value else { return Err(error(&field,"expected bool flag")); };
                let mask=flags.entry(rule.target.clone()).or_default();
                if *enabled { *mask|=bit; }
            } else {
                let encoded=self.value(value,rule,&field)?;
                if output.insert(rule.target.clone(),encoded).is_some() { return Err(error(&field,"duplicate mapped field")); }
            }
        }
        for (name,mask) in flags {
            if output.insert(name.clone(),json!(mask)).is_some() { return Err(error(path,format!("conflicting flag target {name}"))); }
        }
        Ok(output)
    }

    fn node_ref(&self,id:NodeId,path:&str)->Result<Json,Diagnostic> {
        self.graph.nodes.get(&id).map(|i|reference(*i)).ok_or_else(||error(path,format!("unresolved node {}",id.0)))
    }
    fn value(&self,value:&Value,rule:&FieldRule,path:&str)->Result<Json,Diagnostic> {
        if matches!(value,Value::Null) && matches!(rule.kind.as_str(),"asset-ref"|"node-ref"|"component-ref"|"object"|"null") { return Ok(Json::Null); }
        let result=match (rule.kind.as_str(),value) {
            ("bool",Value::Bool(v))=>json!(v),
            ("string",Value::String(v))=>json!(v),
            ("int",Value::Int(v))|("enum",Value::Enum(v))=>{
                if v.unsigned_abs()>9_007_199_254_740_991 { return Err(error(path,"integer exceeds JavaScript safe range")); }
                json!(v)
            },
            ("float",Value::Float(v))=>json!(finite(*v,path)?),
            ("vec2",Value::Vec2(v))=>json!({"__type__":"cc.Vec2","x":finite(v.x,path)?,"y":finite(v.y,path)?}),
            ("size",Value::Vec2(v))=>json!({"__type__":"cc.Size","width":finite(v.x,path)?,"height":finite(v.y,path)?}),
            ("vec3",Value::Vec3(v))=>vec3(*v,path)?,
            ("color",Value::Color(v))=>json!({"__type__":"cc.Color","r":v.r,"g":v.g,"b":v.b,"a":v.a}),
            ("node-ref"|"component-ref",Value::Node(None))|("asset-ref",Value::Asset(None))=>Json::Null,
            ("node-ref",Value::Node(Some(id)))=>self.node_ref(*id,path)?,
            ("component-ref",Value::Node(Some(id)))=>{
                let class=rule.component.as_deref().ok_or_else(||error(path,"missing target component type"))?;
                let node=self.scene.node(*id).ok_or_else(||error(path,"unresolved component owner"))?;
                let mut matches=node.components.iter().filter(|c|c.type_id==class);
                let target=matches.next().ok_or_else(||error(path,format!("node has no {class}")))?;
                if matches.next().is_some() { return Err(error(path,format!("ambiguous {class} reference"))); }
                reference(*self.graph.components.get(&target.id).ok_or_else(||error(path,"unallocated component"))?)
            },
            ("asset-ref",Value::Asset(Some(id)))=>{
                let class=rule.asset_class.as_deref().ok_or_else(||error(path,"missing expected asset class"))?;
                let uuid=self.resolver.asset(id,class).ok_or_else(||error(path,format!("unresolved runtime {class} asset {id}")))?;
                json!({"__uuid__":uuid,"__expectedType__":class})
            },
            ("button-signal-list",Value::Array(_))=>{
                use crate::domain::signals::{self,Action};
                let list=signals::decode(Some(value)).map_err(|e|error(path,e))?;
                signals::validate(self.scene,&list).map_err(|e|error(path,e))?;
                let mut records=Vec::with_capacity(list.len());
                for binding in list{
                    let target=match signals::resolve(self.scene,&binding){
                        Ok(id)=>reference(*self.graph.components.get(&id).ok_or_else(||error(path,"Unallocated signal component"))?),
                        Err(_) if !binding.enabled=>Json::Null,
                        Err(e)=>return Err(error(path,e)),
                    };
                    let mut row=json!({"__type__":"cc.SerializedSignalBinding","id":binding.id,"enabled":binding.enabled,
                        "action":binding.action.id(),"target":target});
                    match (binding.action,binding.arg){
                        (Action::LabelText,Value::String(v))=>{row["textValue"]=json!(v);},
                        (Action::LabelFontSize,Value::Float(v))=>{row["numberValue"]=json!(finite(v,path)?);},
                        (_,Value::Bool(v))=>{row["boolValue"]=json!(v);},
                        _=>return Err(error(path,"Invalid typed signal argument")),
                    }
                    records.push(row);
                }
                Json::Array(records)
            },
            ("array",Value::Array(items))=>{
                let element=rule.element.as_deref().ok_or_else(||error(path,"missing array element rule"))?;
                Json::Array(items.iter().enumerate().map(|(i,v)|self.value(v,element,&format!("{path}[{i}]"))).collect::<Result<_,_>>()?)
            },
            ("object",Value::Object{type_id,fields})=>{
                if rule.object_type.as_deref()!=Some(type_id.as_str()) { return Err(error(path,"unexpected nested object type")); }
                let class=self.resolver.class(type_id).ok_or_else(||error(path,"unregistered nested class"))?;
                if class.class_id.trim().is_empty() { return Err(error(path,"empty nested class ID")); }
                let mut props=self.fields(fields,&class.fields,path)?;
                props.insert("__type__".into(),json!(class.class_id));
                json!(props)
            },
            _=>return Err(error(path,format!("value does not match mapping kind {}",rule.kind))),
        };
        Ok(result)
    }
}
