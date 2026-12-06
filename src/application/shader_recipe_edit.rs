//! Portable recipe editing contracts. No filesystem or UI dependencies.
use std::collections::{BTreeMap,BTreeSet};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use super::{shader_batch::{ShaderBatchBuildOptions,ShaderBatchRecipe},shader_discovery::ShaderPreparationMode};

#[derive(Clone,Debug)]
pub struct ShaderRecipeDocument {
    pub config:ShaderBatchBuildOptions,
    /// Exact on-disk byte identity, not the serialized draft identity.
    pub sha256:String,
    pub recipe:ShaderBatchRecipe,
}
pub trait ShaderRecipeStore:Send+Sync{
    fn load(&self,config:&ShaderBatchBuildOptions)->Result<ShaderRecipeDocument,String>;
    fn save(&self,document:&ShaderRecipeDocument)->Result<ShaderRecipeDocument,String>;
}

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct RetainedShaderVariant {
    pub package:String,
    pub id:String,
    pub effect_uuid:String,
    pub technique:usize,
    pub defines:Vec<BTreeMap<String,Value>>,
}
fn identifier(s:&str)->bool{
    let mut b=s.bytes();
    s.len()<=128&&b.next().is_some_and(|x|x.is_ascii_alphabetic()||x==b'_')
        &&b.all(|x|x.is_ascii_alphanumeric()||x==b'_')
}
fn token(s:&str)->bool{
    !s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'|b':'|b'/'))
}
fn uuid(s:&str)->bool{
    s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})
}
fn macros(values:&BTreeMap<String,Value>)->Result<(),String>{
    const MAX_SAFE:f64=9_007_199_254_740_991.0;
    if values.len()>64{return Err("Too many shader macros".into());}
    for (name,value) in values{
        let valid=value.is_boolean()||value.as_f64().is_some_and(|n|n.fract()==0.0&&(-MAX_SAFE..=MAX_SAFE).contains(&n))
            ||value.as_str().is_some_and(identifier);
        if !identifier(name)||matches!(name.as_str(),"__proto__"|"constructor"|"prototype")||!valid{
            return Err(format!("Invalid shader macro: {name}"));
        }
    }
    Ok(())
}
impl RetainedShaderVariant {
    pub fn validate(&self)->Result<(),String>{
        if !token(&self.package)||!token(&self.id)||!uuid(&self.effect_uuid)||self.technique>255||self.defines.len()>1024{
            return Err("Invalid retained shader variant identity or pass count".into());
        }
        for pass in &self.defines{macros(pass)?;}
        Ok(())
    }
}
pub fn validate_preparation_shape(mode:&ShaderPreparationMode)->Result<(),String>{
    let (object,stages,flags)=match mode{
        ShaderPreparationMode::Reflected{policy}=>(policy,None,None),
        ShaderPreparationMode::Material{context}=>(context,None,None),
        ShaderPreparationMode::UiMask{context,stages}=>(context,Some(stages),None),
        ShaderPreparationMode::DynamicMaterial{context,flags}=>(context,None,Some(*flags)),
        ShaderPreparationMode::DynamicUiMask{context,stages,flags}=>(context,Some(stages),Some(*flags)),
    };
    if !object.is_object(){return Err("Shader preparation policy/context must be a JSON object".into());}
    if flags.is_some_and(|f|f==0||(f&!50)!=0){return Err("Unsupported dynamic state flags".into());}
    if let Some(stages)=stages{
        let stages=stages.as_array().filter(|a|!a.is_empty()&&a.len()<=41).ok_or("Invalid UI mask stages")?;
        let mut seen=BTreeSet::new();
        for s in stages{
            let stage=s["stage"].as_str().ok_or("Missing UI mask stage")?;
            let depth=s["depth"].as_u64().ok_or("Missing UI mask depth")?;
            if s.as_object().is_none_or(|o|o.len()!=2)
                ||!matches!(stage,"disabled"|"clear"|"clear-inverted"|"enter"|"enter-inverted"|"enabled")
                ||(if stage=="disabled"{depth!=0}else{!(1..=8).contains(&depth)})
                ||!seen.insert((stage,depth)){
                return Err("Invalid or duplicate UI mask stage".into());
            }
        }
    }
    Ok(())
}
/// Cheap structural validation shared by discovery/build and recipe save.
pub fn validate_recipe_variants(recipe:&ShaderBatchRecipe)->Result<(),String>{
    if recipe.retained.len()>4096||recipe.effects.len()>512{return Err("Shader recipe variant limit exceeded".into());}
    let mut seen=BTreeSet::new();
    for value in &recipe.retained{
        let retained:RetainedShaderVariant=serde_json::from_value(value.clone()).map_err(|e|format!("Invalid retained variant: {e}"))?;
        retained.validate()?;
        if !recipe.packages.iter().any(|p|p.id==retained.package)||!seen.insert((retained.package,retained.id)){
            return Err("Unknown package or duplicate retained variant".into());
        }
    }
    for effect in recipe.effects.values(){macros(&effect.defaults)?;}
    for policy in &recipe.policies{validate_preparation_shape(&policy.preparation)?;}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn retained_macros_match_engine_scalar_contract(){
        let mut v=RetainedShaderVariant{package:"base".into(),id:"runtime".into(),
            effect_uuid:"60f7195c-ec2a-45eb-ba94-8955f60e81d0".into(),technique:0,
            defines:vec![BTreeMap::from([("USE_GPU".into(),Value::Bool(true))])]};
        assert!(v.validate().is_ok());
        for bad in [serde_json::json!(1.5),serde_json::json!(9007199254740992i64),serde_json::json!("foo bar"),serde_json::json!([])]{
            v.defines[0].insert("USE_GPU".into(),bad);
            assert!(v.validate().is_err());
        }
        v.defines[0].clear();v.defines[0].insert("__proto__".into(),Value::Bool(true));
        assert!(v.validate().is_err());
    }
}
