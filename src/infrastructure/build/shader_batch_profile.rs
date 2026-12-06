//! Load a portable recipe and run the existing verified batch transaction.
use std::{fs,path::PathBuf};
use crate::application::{
    build::BuildControl,shader_batch::{ShaderBatchBuildOptions,ShaderBatchRecipe,ShaderBatchReport},
    shader_catalog::{ShaderCatalogCollector,ShaderCatalogOptions},
};
use crate::infrastructure::{
    fs_repos::ProjectPaths,shader_catalog::{FsShaderCatalogCollector,EngineShaderAssets},
    shader_compiler::NodeShaderCompiler,shader_artifacts::MAX_JSON,web_compilation::read_plain,
};
use super::shader_batches::publish_shader_batches;

pub(super) fn build_from_recipe(paths:&ProjectPaths,config:&ShaderBatchBuildOptions,control:&BuildControl)
    ->Result<ShaderBatchReport,String>{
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
    let policy=recipe.resolver()?;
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
    publish_shader_batches(&root,&snapshot,&compiler,&compiler,&compiler,&policy,control)
}
