//! Bounded existing-file recipe editing with a cooperative writer lock.
use std::{fs::{self,OpenOptions},io::Write,path::{Path,PathBuf}};
use crate::application::{
    semantic_generation::valid_fingerprint,
    shader_batch::{ShaderBatchBuildOptions,ShaderBatchRecipe},
    shader_recipe_edit::ShaderRecipeDocument,
};
use crate::infrastructure::{shader_artifacts::MAX_JSON,shader_discovery::digest,web_compilation::read_plain};

pub(super) fn recipe_path(root:&Path,config:&ShaderBatchBuildOptions)->Result<PathBuf,String>{
    config.validate()?;
    let mut file=fs::canonicalize(root).map_err(|e|e.to_string())?;
    let mut parts=config.recipe.split('/').peekable();
    while let Some(part)=parts.next(){
        file.push(part);
        let kind=fs::symlink_metadata(&file).map_err(|e|format!("Shader recipe {}: {e}",file.display()))?.file_type();
        if (parts.peek().is_some()&&!kind.is_dir())||(parts.peek().is_none()&&!kind.is_file()){
            return Err("Expected plain project-local shader recipe".into());
        }
    }
    Ok(file)
}
pub(super) fn read_document(root:&Path,config:&ShaderBatchBuildOptions)->Result<ShaderRecipeDocument,String>{
    let bytes=read_plain(&recipe_path(root,config)?,MAX_JSON)?;
    let recipe:ShaderBatchRecipe=serde_json::from_slice(&bytes).map_err(|e|format!("Invalid shader recipe: {e}"))?;
    Ok(ShaderRecipeDocument{config:config.clone(),sha256:digest(&bytes),recipe})
}
struct EditLock(PathBuf);
impl Drop for EditLock{
    fn drop(&mut self){let _=fs::remove_file(self.0.join("next"));let _=fs::remove_dir(&self.0);}
}
pub(super) fn save_document(root:&Path,document:&ShaderRecipeDocument)->Result<ShaderRecipeDocument,String>{
    if !valid_fingerprint(&document.sha256){return Err("Invalid recipe revision".into());}
    document.recipe.inspection_resolver()?;
    let mut bytes=serde_json::to_vec_pretty(&document.recipe).map_err(|e|e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() as u64>MAX_JSON{return Err("Shader recipe metadata budget exceeded".into());}
    let file=recipe_path(root,&document.config)?;
    let name=file.file_name().and_then(|n|n.to_str()).ok_or("Invalid shader recipe filename")?;
    let lock_path=file.with_file_name(format!(".{name}.edit"));
    fs::create_dir(&lock_path).map_err(|e|format!("Cannot acquire shader recipe edit lock: {e}"))?;
    let lock=EditLock(lock_path);
    let check=||->Result<(),String>{
        let current=recipe_path(root,&document.config)?;
        if current!=file||digest(&read_plain(&current,MAX_JSON)?)!=document.sha256{
            return Err("Shader recipe changed on disk; reload before saving".into());
        }
        Ok(())
    };
    check()?;
    let next=lock.0.join("next");
    {
        let mut output=OpenOptions::new().write(true).create_new(true).open(&next).map_err(|e|e.to_string())?;
        output.write_all(&bytes).map_err(|e|e.to_string())?;
        output.set_permissions(fs::metadata(&file).map_err(|e|e.to_string())?.permissions()).map_err(|e|e.to_string())?;
        output.sync_all().map_err(|e|e.to_string())?;
    }
    check()?;
    // Same-volume replacement, with no delete-before-rename fallback.
    // The digest checks are optimistic; non-cooperating writers can race.
    fs::rename(&next,&file).map_err(|e|format!("Cannot replace shader recipe: {e}"))?;
    Ok(ShaderRecipeDocument{config:document.config.clone(),sha256:digest(&bytes),recipe:document.recipe.clone()})
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    #[test]
    fn save_revision_and_reject_stale_or_invalid_edits(){
        let run=RunDirectory::create().unwrap();
        let config=ShaderBatchBuildOptions::default();
        let file=run.0.join(&config.recipe);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let original=serde_json::json!({"version":1,"features":{"version":1,"target":"linux-vulkan","enable":["ui"]},
            "boot":["base"],"onDemand":[],"packages":[{"id":"base","assetRoot":"","dependencies":[],"chunkRoot":null}],
            "effects":{},"policies":[]});
        fs::write(&file,serde_json::to_vec(&original).unwrap()).unwrap();
        let mut draft=read_document(&run.0,&config).unwrap();
        let stale=draft.clone();
        draft.recipe.retained.push(serde_json::json!({"package":"base","id":"keep","effectUuid":"60f7195c-ec2a-45eb-ba94-8955f60e81d0","technique":0,"defines":[{"USE_GPU":true}]}));
        let saved=save_document(&run.0,&draft).unwrap();
        assert_ne!(saved.sha256,stale.sha256);
        assert_eq!(read_document(&run.0,&config).unwrap().sha256,saved.sha256);
        let bytes=fs::read(&file).unwrap();
        assert!(save_document(&run.0,&stale).unwrap_err().contains("changed on disk"));
        assert_eq!(fs::read(&file).unwrap(),bytes);
        let mut bad=saved.clone();bad.recipe.retained.push(bad.recipe.retained[0].clone());
        assert!(save_document(&run.0,&bad).unwrap_err().contains("duplicate"));
        let lock=file.with_file_name(".build.json.edit");fs::create_dir(&lock).unwrap();
        assert!(save_document(&run.0,&saved).unwrap_err().contains("edit lock"));
        fs::remove_dir(lock).unwrap();
        assert_eq!(fs::read(&file).unwrap(),bytes);
        fs::write(&file,b"external change").unwrap();
        assert!(save_document(&run.0,&saved).unwrap_err().contains("changed on disk"));
        assert_eq!(fs::read(&file).unwrap(),b"external change");
    }
}
