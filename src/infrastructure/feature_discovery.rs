//! Controlled trusted Node child, fresh isolated output, no project mutation.
use std::{fs::{self,File},io::Read,path::{Path,PathBuf},process::{Command,Stdio},time::Duration};
use crate::{application::feature_discovery::FeatureDiscovery,domain::feature_discovery::{self as model,Snapshot}};
use super::host_process::{RunDirectory,diagnostics,wait_controlled_checked};
pub struct Host;
fn trusted(var:&str,dir_ok:bool)->Result<PathBuf,String>{
    let p=PathBuf::from(std::env::var_os(var).ok_or_else(||format!("Set {var} to a trusted absolute host path"))?);
    if !p.is_absolute()||!(p.is_file()||dir_ok&&p.is_dir()){return Err(format!("{var} must name an existing trusted absolute path"))}
    Ok(p)
}
impl FeatureDiscovery for Host{
    fn scan(&self,root:&Path,target:&str)->Result<Snapshot,String>{
        if !model::TARGETS.contains(&target){return Err("Unsupported FC1b catalog target".into())}
        let root=root.canonicalize().map_err(|e|e.to_string())?;
        if !root.join("assets").is_dir(){return Err("Missing project assets".into())}
        let node=trusted("COCOS_SEMANTIC_NODE",false)?;
        let tool=trusted("COCOS_FEATURE_PLAN_TOOL",false)?;
        let compiler=trusted("COCOS_SEMANTIC_TYPESCRIPT",true)?;
        let run=RunDirectory::create()?;
        let out=run.0.join("report.json");let err=run.0.join("stderr.txt");
        let mut child=Command::new(node).arg(&tool).arg(&root).arg(compiler).arg(target)
            .current_dir(tool.parent().ok_or("Missing FC1b tool parent")?).stdin(Stdio::null())
            .stdout(File::create(&out).map_err(|e|e.to_string())?).stderr(File::create(&err).map_err(|e|e.to_string())?)
            .spawn().map_err(|e|format!("Start feature discovery: {e}"))?;
        let status=wait_controlled_checked(&mut child,None,Duration::from_secs(120),"FC1b discovery",||{
            if fs::metadata(&out).map_err(|e|e.to_string())?.len()>(model::MAX_REPORT_BYTES+2) as u64||fs::metadata(&err).map_err(|e|e.to_string())?.len()>1024*1024{return Err("FC1b output quota exceeded".into())}Ok(())
        })?;
        if !status.success(){return Err(format!("Feature discovery failed: {}",diagnostics(&err)))}
        let mut raw=String::new();File::open(out).and_then(|f|f.take((model::MAX_REPORT_BYTES+3) as u64).read_to_string(&mut raw)).map_err(|e|e.to_string())?;
        model::parse(&raw,target)
    }
}
pub fn cli(args:&[String])->Result<String,String>{
    if !(3..=4).contains(&args.len()){return Err("Usage: --feature-discovery <project-directory> [catalog-target]".into())}
    Host.scan(Path::new(&args[2]),args.get(3).map_or("web-webgl2",String::as_str)).map(|s|s.raw)
}
