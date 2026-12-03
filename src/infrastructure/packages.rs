//! npm adapter for the game project, never for the engine checkout.
use std::{fs,io::Write,path::{Path,PathBuf},process::{Command,Stdio},sync::mpsc::{self,Receiver}};
use serde_json::{Value,json};
use crate::application::packages::{PackageAction,PackageManager,PackageStatus,valid_name,valid_version};

pub struct NpmPackages { pub root:PathBuf }

fn read_manifest(root:&Path)->Result<Option<Value>,String>{
    match fs::read_to_string(root.join("package.json")){
        Ok(text)=>{
            let value:Value=serde_json::from_str(&text).map_err(|e|format!("package.json: {e}"))?;
            if !value.is_object(){return Err("package.json must be an object".into());}
            Ok(Some(value))
        },
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
        Err(e)=>Err(format!("package.json: {e}")),
    }
}

fn status(root:&Path)->Result<PackageStatus,String>{
    let manifest=read_manifest(root)?;
    let mut result=PackageStatus{manifest:manifest.is_some(),lockfile:root.join("package-lock.json").is_file(),
        installed_directory:root.join("node_modules").is_dir(),..Default::default()};
    if let Some(value)=manifest {
        for (key,out) in [("dependencies",&mut result.dependencies),("devDependencies",&mut result.dev_dependencies)] {
            if let Some(deps)=value.get(key){
                for (name,spec) in deps.as_object().ok_or_else(||format!("package.json {key} must be an object"))?{
                    out.insert(name.clone(),spec.as_str().ok_or_else(||format!("Invalid dependency {name}"))?.to_owned());
                }
            }
        }
    }
    Ok(result)
}

fn npm_args(action:&PackageAction)->Result<Vec<String>,String>{
    let mut args:Vec<String>=match action{
        PackageAction::Initialize=>return Err("Initialize does not invoke npm".into()),
        PackageAction::Lock=>vec!["install".into(),"--package-lock-only".into()],
        PackageAction::Restore=>vec!["ci".into()],
        PackageAction::Add{name,version}=>{
            if !valid_name(name)||!valid_version(version){return Err("Use a registry package name and exact version x.y.z".into());}
            vec!["install".into(),"--save-exact".into()]
        },
        PackageAction::Remove{name}=>{
            if !valid_name(name){return Err("Invalid registry package name".into());}
            vec!["uninstall".into()]
        }
    };
    // Explicitly override npm config; no project lifecycle scripts.
    args.extend(["--ignore-scripts","--no-audit","--no-fund","--workspaces=false","--global=false","--package-lock=true"].map(str::to_owned));
    match action {
        PackageAction::Add{name,version}=>args.extend(["--".into(),format!("{name}@{version}")]),
        PackageAction::Remove{name}=>args.extend(["--".into(),name.clone()]),
        _=>{}
    }
    Ok(args)
}

fn execute(root:&Path,action:PackageAction)->Result<(),String>{
    if matches!(action,PackageAction::Initialize){
        if !root.is_dir(){return Err("Project directory does not exist".into());}
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(root.join("package.json"))
            .map_err(|e|format!("Initialize package.json: {e}"))?;
        let manifest=json!({"name":"cocos-game","version":"0.1.0","private":true,"dependencies":{}});
        return file.write_all(serde_json::to_string_pretty(&manifest).map_err(|e|e.to_string())?.as_bytes()).map_err(|e|e.to_string());
    }
    if !status(root)?.manifest{return Err("Initialize or create project package.json first".into());}
    if matches!(action,PackageAction::Restore)&&!root.join("package-lock.json").is_file(){
        return Err("Create package-lock.json before restoring with npm ci".into());
    }
    let args=npm_args(&action)?;
    // Windows npm is a .cmd launcher; only fixed flags and validated registry
    // identifiers reach cmd. Project paths are passed as current_dir, not shell text.
    let mut cmd=if cfg!(windows){let mut c=Command::new("cmd.exe");c.args(["/D","/C","npm.cmd"]);c}else{Command::new("npm")};
    let output=cmd.args(&args).current_dir(root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map_err(|e|format!("npm: {e} (install Node.js/npm on the host)"))?;
    if output.success(){Ok(())}else{
        // Do not echo arbitrary npm output (may contain private registry credentials).
        Err(format!("npm operation failed ({}); run the corresponding command in a trusted project terminal for details",output))
    }
}

impl PackageManager for NpmPackages {
    fn status(&self)->Result<PackageStatus,String>{status(&self.root)}
    fn start(&self,action:PackageAction)->Result<Receiver<Result<(),String>>,String>{
        if !matches!(action,PackageAction::Initialize){npm_args(&action)?;}
        let root=self.root.clone();
        let (tx,rx)=mpsc::channel();
        std::thread::Builder::new().name("project-packages".into()).spawn(move||{let _=tx.send(execute(&root,action));})
            .map_err(|e|e.to_string())?;
        Ok(rx)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn every_npm_operation_disables_scripts(){
        for action in [PackageAction::Lock,PackageAction::Restore,PackageAction::Add{name:"@scope/lib".into(),version:"1.2.3".into()},PackageAction::Remove{name:"dayjs".into()}]{
            let args=npm_args(&action).unwrap();
            assert!(args.iter().any(|a|a=="--ignore-scripts"));
            assert!(args.iter().any(|a|a=="--global=false"));
        }
        assert!(npm_args(&PackageAction::Add{name:"a&b".into(),version:"1.2.3".into()}).is_err());
    }
    #[test]
    fn initialization_never_overwrites_and_restore_requires_lock(){
        let root=std::env::temp_dir().join(format!("cocos-packages-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&root).unwrap();
        execute(&root,PackageAction::Initialize).unwrap();
        let before=fs::read(root.join("package.json")).unwrap();
        assert!(execute(&root,PackageAction::Initialize).is_err());
        assert_eq!(fs::read(root.join("package.json")).unwrap(),before);
        assert!(execute(&root,PackageAction::Restore).unwrap_err().contains("package-lock"));
        assert!(status(&root).unwrap().manifest);
        fs::remove_dir_all(root).unwrap();
    }
}
