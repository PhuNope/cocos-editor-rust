//! EV4 checked detached listener editing; no code invocation or reflection.
use super::{serializable_event as ev,callable_catalog::{Callable,CallableCatalog}};
use std::{collections::BTreeMap,sync::OnceLock};

pub const BUILTIN_SOURCE:&str="engine/ev4-builtins.ts";
type Builtins=BTreeMap<String,BTreeMap<String,Vec<(String,ev::ScalarType)>>>;
fn builtins()->&'static Builtins{
    static DATA:OnceLock<Builtins>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../../../cocos-shared/engine-features/ev4-builtins.json")).expect("EV4 audited builtin schema"))
}
pub fn builtin_host(id:&str)->bool{builtins().contains_key(id)}
pub fn builtin_bases(id:&str)->Vec<String>{match id{"cc.Toggle"=>vec!["cc.Button".into()],"cc.PageView"=>vec!["cc.ScrollView".into()],_=>vec![]}}
fn native_callables()->&'static Vec<(String,String,ev::ScalarType)>{
    static DATA:OnceLock<Vec<(String,String,ev::ScalarType)>>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../../../cocos-shared/engine-features/ev4-callables.json")).expect("EV4 audited callables"))
}
pub fn native_type(class:&super::callable_catalog::Class)->bool{
    (native_callables().iter().any(|(id,_,_)|id==&class.id)||class.id=="cc.Toggle")&&class.kind==super::callable_catalog::ClassKind::Component&&class.file==BUILTIN_SOURCE&&class.name==class.id.trim_start_matches("cc.")&&class.base_ids==builtin_bases(&class.id)
}
pub fn native_callable(m:&Callable)->bool{
    use super::callable_catalog::{Member,Access,Exposure,ReturnType};
    native_callables().iter().any(|(class,name,scalar_type)|{
        let type_name=match scalar_type{ev::ScalarType::Boolean=>"boolean",ev::ScalarType::Number=>"number",ev::ScalarType::String=>"string"};
        m.method.id==format!("ev4:{class}.{name}")&&m.method.signature_id==format!("ev4:{class}.{name}:{type_name}")&&m.method.declaring_type_id==*class&&m.method.parameters==vec![ev::Parameter{id:"value".into(),scalar_type:*scalar_type}]
        &&m.file==BUILTIN_SOURCE&&m.class_name==class.trim_start_matches("cc.")&&m.name==*name&&m.kind==ev::TargetKind::Component&&m.aliases.is_empty()
        &&m.member==Member::Method&&m.access==Access::Public&&m.exposure==Exposure::Public&&m.return_type==ReturnType::Void&&m.parameter_names==["value"]
    })
}
pub fn builtin_declarations(id:&str)->Option<BTreeMap<String,ev::Declaration>>{
    Some(builtins().get(id)?.iter().map(|(name,tuple)|(name.clone(),ev::Declaration{
        version:1,event_id:format!("ev4:{id}.{name}"),parameters:tuple.iter().map(|(id,scalar_type)|ev::Parameter{id:id.clone(),scalar_type:*scalar_type}).collect()
    })).collect())
}
pub fn default_constant(p:&ev::Parameter)->ev::Argument{
    ev::Argument::Constant{parameter_id:p.id.clone(),value:match p.scalar_type{
        ev::ScalarType::Boolean=>ev::Scalar::Boolean(false),ev::ScalarType::Number=>ev::Scalar::Number(0.0),ev::ScalarType::String=>ev::Scalar::String(String::new())
    }}
}
pub fn argument_choices(catalog:&CallableCatalog,event:&ev::Declaration,p:&ev::Parameter)->Vec<(String,ev::Argument)>{
    let mut result=vec![("Constant".into(),default_constant(p))];
    for from in &event.parameters{
        let name=catalog.wire().events.iter().find(|e|e.declaration==*event)
            .and_then(|e|event.parameters.iter().position(|q|q.id==from.id).and_then(|i|e.parameter_names.get(i))).unwrap_or(&from.id);
        if from.scalar_type==p.scalar_type{
            result.push((format!("Dynamic · {name}"),ev::Argument::Event{parameter_id:p.id.clone(),event_parameter_id:from.id.clone()}));
        }
        for converter_id in catalog.converter_candidates(from.scalar_type,p.scalar_type){
            result.push((format!("Convert · {name} → {converter_id}"),ev::Argument::Converted{parameter_id:p.id.clone(),event_parameter_id:from.id.clone(),converter_id:converter_id.into()}));
        }
    }
    result
}
pub fn next_listener(doc:&ev::Document)->Result<String,String>{
    if doc.bindings.len()>=ev::MAX_BINDINGS{return Err("Maximum 64 listeners".into())}
    // Random 128-bit listener identity is stable after insertion. Avoid reuse
    // after removal or in separately authored prefab variants.
    let mut bytes=[0u8;16];
    getrandom::fill(&mut bytes).map_err(|_|"Cannot allocate stable listener ID")?;
    Ok(format!("ev4:{}",bytes.iter().map(|b|format!("{b:02x}")).collect::<String>()))
}
pub fn replacement(catalog:&CallableCatalog,doc:&ev::Document,old:Option<&ev::Binding>,target:ev::Target,callable:&Callable)->Result<ev::Binding,String>{
    if callable.kind!=target.kind{return Err("Callable target kind mismatch".into())}
    let row=ev::Binding{listener_id:match old{Some(r)=>r.listener_id.clone(),None=>next_listener(doc)?},
        enabled:old.is_none_or(|o|o.enabled),target,method:callable.method.clone(),
        arguments:old.filter(|o|o.method==callable.method).map(|o|o.arguments.clone()).unwrap_or_else(||callable.method.parameters.iter().map(default_constant).collect())};
    if old.is_some_and(|o|!doc.bindings.iter().any(|r|r.listener_id==o.listener_id)){return Err("Stale listener".into())}
    let trial=ev::Document{declaration:doc.declaration.clone(),bindings:vec![row.clone()]};
    catalog.validate_document(&trial)?;
    Ok(row)
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn stable_ids_typed_sources_and_explicit_repair(){
        let catalog=CallableCatalog::parse(&serde_json::to_vec(&json!({
            "version":1,"typescript":"5.8.3",
            "types":[{"id":"Game.C","kind":"component","file":"assets/c.ts","name":"C","baseIds":[]}],
            "methods":[{"method":{"id":"set","declaringTypeId":"Game.C","signatureId":"sig","parameters":[{"id":"text","type":"string"}]},"kind":"component","aliases":[],"file":"assets/c.ts","className":"C","name":"Set","member":"method","access":"public","exposure":"public","returnType":"void","parameterNames":["text"]}],
            "converters":[]
        })).unwrap()).unwrap();
        let mut doc=ev::Document{declaration:builtin_declarations("cc.Slider").unwrap()["slideEvent"].clone(),bindings:vec![]};
        let method=catalog.method("set").unwrap();let target=ev::Target{kind:ev::TargetKind::Component,id:"component:23".into()};
        let a=replacement(&catalog,&doc,None,target.clone(),method).unwrap();doc.bindings.push(a.clone());
        let choices=argument_choices(&catalog,&doc.declaration,&method.method.parameters[0]);
        assert_eq!(choices.len(),2);assert!(matches!(&choices[1].1,ev::Argument::Converted{converter_id,..} if converter_id=="ev2:number-to-string"));
        doc.bindings[0].arguments[0]=choices[1].1.clone();assert!(catalog.validate_document(&doc).is_ok());
        let b=replacement(&catalog,&doc,Some(&doc.bindings[0]),ev::Target{kind:ev::TargetKind::Component,id:"component:24".into()},method).unwrap();
        assert_eq!(a.listener_id,b.listener_id);assert_eq!(b.arguments,doc.bindings[0].arguments);
        doc.bindings.clear();let c=replacement(&catalog,&doc,None,target,method).unwrap();assert_ne!(c.listener_id,a.listener_id);
        assert!(builtin_declarations("cc.Button").unwrap()["clickEvent"].parameters.is_empty());
        assert!(!builtin_host("cc.Unknown"));
    }
}
