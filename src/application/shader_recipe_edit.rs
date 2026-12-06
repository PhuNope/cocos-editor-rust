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
/// Stable values from Engine dynamic-raster-state.cjs, not UI indices.
pub const DYNAMIC_STATE_FLAGS: [(u32, &str); 3] = [
    (2, "Depth bias"),
    (16, "Stencil write mask"),
    (32, "Stencil reference / compare mask"),
];
pub const UI_MASK_STAGES: [&str; 5] = [
    "clear", "clear-inverted", "enter", "enter-inverted", "enabled",
];
pub const PREPARATION_MODES: [&str; 5] = [
    "reflected", "material", "ui-mask", "dynamic-material", "dynamic-ui-mask",
];

/// An explicitly selected authoring template, not an inferred renderer policy.
/// Empty policy/context objects must be completed by the author.
pub fn preparation_template(name: &str) -> Option<ShaderPreparationMode> {
    use ShaderPreparationMode::*;
    let empty = || serde_json::json!({});
    Some(match name {
        "reflected" => Reflected { policy: empty() },
        "material" => Material { context: empty() },
        "ui-mask" => UiMask { context: empty(), stages: serde_json::json!([{"stage":"disabled","depth":0}]) },
        "dynamic-material" => DynamicMaterial { context: empty(), flags: 2 },
        "dynamic-ui-mask" => DynamicUiMask {
            context: empty(), stages: serde_json::json!([{"stage":"enabled","depth":1}]), flags: 32,
        },
        _ => return None,
    })
}

pub fn dynamic_flags(mode: &ShaderPreparationMode) -> Option<u32> {
    match mode {
        ShaderPreparationMode::DynamicMaterial { flags, .. }
        | ShaderPreparationMode::DynamicUiMask { flags, .. } => Some(*flags),
        _ => None,
    }
}

/// Mutate only a valid detached mode; never drop its renderer context.
pub fn set_dynamic_flag(mode: &mut ShaderPreparationMode, bit: u32, enabled: bool) -> Result<(), String> {
    validate_preparation_shape(mode)?;
    if !DYNAMIC_STATE_FLAGS.iter().any(|(value, _)| *value == bit) {
        return Err("Unknown dynamic state flag".into());
    }
    let flags = match mode {
        ShaderPreparationMode::DynamicMaterial { flags, .. }
        | ShaderPreparationMode::DynamicUiMask { flags, .. } => flags,
        _ => return Err("Preparation mode has no dynamic flags".into()),
    };
    let next = if enabled { *flags | bit } else { *flags & !bit };
    if next == 0 {
        return Err("Keep at least one dynamic state or choose a fixed preparation mode".into());
    }
    *flags = next;
    Ok(())
}

pub fn mask_stages(mode: &ShaderPreparationMode) -> Option<&[Value]> {
    match mode {
        ShaderPreparationMode::UiMask { stages, .. }
        | ShaderPreparationMode::DynamicUiMask { stages, .. } => stages.as_array().map(Vec::as_slice),
        _ => None,
    }
}

/// Preserve authored order of existing stages; append a new stage only
/// when explicitly selected. The last stage cannot be removed.
pub fn set_mask_stage(mode: &mut ShaderPreparationMode, stage: &str, depth: u64, enabled: bool) -> Result<(), String> {
    validate_preparation_shape(mode)?;
    if !(stage == "disabled" && depth == 0
        || UI_MASK_STAGES.contains(&stage) && (1..=8).contains(&depth)) {
        return Err("Invalid UI mask stage or depth".into());
    }
    let stages = match mode {
        ShaderPreparationMode::UiMask { stages, .. }
        | ShaderPreparationMode::DynamicUiMask { stages, .. } => stages,
        _ => return Err("Preparation mode has no UI mask stages".into()),
    };
    let values = stages.as_array_mut().ok_or("Invalid UI mask stages")?;
    let existing = values.iter().position(|v| v["stage"].as_str() == Some(stage) && v["depth"].as_u64() == Some(depth));
    match (existing, enabled) {
        (None, true) => values.push(serde_json::json!({"stage":stage,"depth":depth})),
        (Some(index), false) => {
            if values.len() == 1 { return Err("Keep at least one UI mask stage".into()); }
            values.remove(index);
        }
        _ => {}
    }
    Ok(())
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
    fn preparation_templates_are_structural_only_and_roundtrip() {
        for name in PREPARATION_MODES {
            let mode = preparation_template(name).unwrap();
            assert_eq!(mode.mode_name(), name);
            assert!(validate_preparation_shape(&mode).is_ok());
            let encoded = serde_json::to_value(mode).unwrap();
            let decoded: ShaderPreparationMode = serde_json::from_value(encoded.clone()).unwrap();
            assert_eq!(serde_json::to_value(decoded).unwrap(), encoded);
        }
        assert!(preparation_template("unsupported").is_none());
    }

    #[test]
    fn visual_policy_edits_preserve_context_and_reject_invalid_changes() {
        let context = serde_json::json!({"vertexBuffers":[{"stride":12}],"colorFormats":["rgba8unorm"],"depthFormat":"depth24plus-stencil8","sampleCount":1});
        let mut mode = ShaderPreparationMode::DynamicUiMask {
            context: context.clone(), flags: 32,
            stages: serde_json::json!([{"stage":"enabled","depth":1}]),
        };
        let original = serde_json::to_value(&mode).unwrap();
        assert!(set_dynamic_flag(&mut mode, 32, false).is_err());
        assert!(set_dynamic_flag(&mut mode, 4, true).is_err());
        assert!(set_mask_stage(&mut mode, "enabled", 1, false).is_err());
        assert!(set_mask_stage(&mut mode, "disabled", 1, true).is_err());
        assert!(set_mask_stage(&mut mode, "exit", 1, true).is_err());
        assert_eq!(serde_json::to_value(&mode).unwrap(), original);
        set_dynamic_flag(&mut mode, 16, true).unwrap();
        set_dynamic_flag(&mut mode, 32, false).unwrap();
        assert_eq!(dynamic_flags(&mode), Some(16));
        set_mask_stage(&mut mode, "enter-inverted", 8, true).unwrap();
        set_mask_stage(&mut mode, "enter-inverted", 8, true).unwrap();
        assert_eq!(mask_stages(&mode).unwrap().len(), 2);
        assert_eq!(mask_stages(&mode).unwrap()[0]["stage"], "enabled");
        set_mask_stage(&mut mode, "enabled", 1, false).unwrap();
        assert_eq!(mask_stages(&mode).unwrap()[0]["depth"], 8);
        assert_eq!(serde_json::to_value(&mode).unwrap()["context"], context);
        assert!(validate_preparation_shape(&mode).is_ok());
    }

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
