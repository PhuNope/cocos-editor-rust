//! Load a portable recipe and run the existing verified batch transaction.
use std::{fs,path::PathBuf};
use crate::application::{
    build::{BuildControl,BuildStage},
    shader_batch::{ShaderBatchBuildOptions,ShaderBatchRecipe,ShaderBatchReport,PassPolicyResolver,
        ShaderGroupPolicy,ShaderVariantInspection,ShaderVariantRow,ShaderVariantGroup,SkippedShaderPass},
    shader_catalog::{ShaderCatalogCollector,ShaderCatalogOptions,ShaderCatalogSnapshot},
    shader_discovery::ShaderDiscoveryService,
};
use crate::infrastructure::{
    fs_repos::ProjectPaths,shader_catalog::{FsShaderCatalogCollector,EngineShaderAssets,with_shader_catalog_input},
    shader_compiler::NodeShaderCompiler,shader_artifacts::MAX_JSON,web_compilation::read_plain,shader_discovery::digest,
};
use super::shader_batches::publish_shader_batches;

struct RecipeInputs {
    root:PathBuf,
    recipe_sha256:String,
    policy:PassPolicyResolver,
    compiler:NodeShaderCompiler,
    snapshot:ShaderCatalogSnapshot,
}
fn load_inputs(paths:&ProjectPaths,config:&ShaderBatchBuildOptions,inspect:bool,control:&BuildControl)
    ->Result<RecipeInputs,String>{
    control.checkpoint()?;
    config.validate()?;
    let root=fs::canonicalize(&paths.root).map_err(|e|e.to_string())?;
    let mut file=root.clone();
    let mut parts=config.recipe.split('/').peekable();
    while let Some(part)=parts.next(){
        file.push(part);
        let kind=fs::symlink_metadata(&file).map_err(|e|format!("Shader recipe {}: {e}",file.display()))?.file_type();
        if (parts.peek().is_some()&&!kind.is_dir())||(parts.peek().is_none()&&!kind.is_file()){
            return Err("Expected plain project-local shader recipe".into());
        }
    }
    let bytes=read_plain(&file,MAX_JSON)?;
    let recipe:ShaderBatchRecipe=serde_json::from_slice(&bytes).map_err(|e|format!("Invalid shader recipe: {e}"))?;
    let policy=if inspect{recipe.inspection_resolver()?}else{recipe.resolver()?};
    let compiler=NodeShaderCompiler::from_host_environment()?;
    let identity=compiler.identify(control)?;
    let options=ShaderCatalogOptions{features:recipe.features,toolchain_sha256:identity.toolchain_sha256,
        boot:recipe.boot,on_demand:recipe.on_demand,packages:recipe.packages,effects:recipe.effects,retained:recipe.retained};
    let collector=FsShaderCatalogCollector{paths:ProjectPaths{root:root.clone()}};
    let snapshot=if recipe.engine_packages.is_empty(){
        collector.collect(&options,control)?
    }else{
        let engine_root=PathBuf::from(std::env::var_os("COCOS_SHADER_ENGINE_ROOT").ok_or("Set trusted COCOS_SHADER_ENGINE_ROOT for builtin shaders")?);
        collector.collect_with_engine_chunks(&options,&EngineShaderAssets{engine_root,packages:recipe.engine_packages},control)?
    };
    control.checkpoint()?;
    Ok(RecipeInputs{root,recipe_sha256:digest(&bytes),policy,compiler,snapshot})
}
pub(super) fn build_from_recipe(paths:&ProjectPaths,config:&ShaderBatchBuildOptions,control:&BuildControl)
    ->Result<ShaderBatchReport,String>{
    let inputs=load_inputs(paths,config,false,control)?;
    publish_shader_batches(&inputs.root,&inputs.snapshot,&inputs.compiler,&inputs.compiler,&inputs.compiler,&inputs.policy,control)
}
pub(super) fn inspect_recipe(paths:&ProjectPaths,config:&ShaderBatchBuildOptions,control:&BuildControl)
    ->Result<ShaderVariantInspection,String>{
    control.advance(BuildStage::Enumerating)?;
    let inputs=load_inputs(paths,config,true,control)?;
    let discovered=with_shader_catalog_input(&inputs.snapshot,control,|input|inputs.compiler.discover(input,control))?;
    let raw:serde_json::Value=serde_json::from_slice(&discovered.report_json).map_err(|e|e.to_string())?;
    let groups=raw["discovery"]["groups"].as_array().ok_or("Missing discovered shader groups")?;
    let skipped:Vec<SkippedShaderPass>=serde_json::from_value(raw["discovery"]["skipped"].clone()).map_err(|e|e.to_string())?;
    let effect_urls:std::collections::BTreeMap<_,_>=inputs.snapshot.assets.iter().filter(|a|a.kind=="effect")
        .map(|a|(a.id.as_str(),a.url.as_str())).collect();
    let mut rows=Vec::with_capacity(groups.len());
    let mut missing=0;
    for group in groups{
        control.checkpoint()?;
        let typed:ShaderVariantGroup=serde_json::from_value(group.clone()).map_err(|e|format!("Invalid discovery group: {e}"))?;
        let effect_url=effect_urls.get(typed.effect_uuid.as_str()).map(|url|(*url).to_owned());
        let (policy_mode,policy_error)=match inputs.policy.resolve(group){
            Ok(mode)=>(Some(mode.mode_name().to_owned()),None),
            Err(error)=>{missing+=1;(None,Some(error))}
        };
        rows.push(ShaderVariantRow{group:typed,effect_url,policy_mode,policy_error});
    }
    control.checkpoint()?;
    Ok(ShaderVariantInspection{recipe:config.recipe.clone(),recipe_sha256:inputs.recipe_sha256,summary:discovered.summary,
        asset_count:inputs.snapshot.assets.len(),source_count:inputs.snapshot.sources.len(),groups:rows,skipped,
        missing_policy_count:missing,group_limit:super::shader_batches::MAX_GROUPS})
}

