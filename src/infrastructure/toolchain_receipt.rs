//! TS7.1a legacy semantic host evidence; paths are derived from trusted host
//! configuration, never from a receipt or project-controlled executable field.
use std::{collections::BTreeMap,fs,io::Read,path::{Path,PathBuf}};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use crate::application::build::BuildControl;

const TS:&str="5.8.3";const EMITTER:&str="0.25.12";const MAX:u64=256*1024*1024;
const BASE:[&str;9]=["host-lock","host-package","node","receipt-tool","typescript-api","typescript-cli","typescript-cli-engine","typescript-cli-wrapper","typescript-package"];
const WEB:[&str;4]=["esbuild-api","esbuild-native","esbuild-native-package","esbuild-package"];
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ToolchainReceipt {
    version:u32,profile:String,platform:String,arch:String,node_version:String,
    typescript_version:String,esbuild_version:Option<String>,artifacts:Vec<Record>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {role:String,bytes:u64,sha256:String}

impl ToolchainReceipt{
    pub(crate) fn validate(&self,web:bool)->Result<(),String>{
        let allowed_version=|s:&str|{
            let Some(v)=s.strip_prefix('v') else{return false};
            let parts=v.split('.').collect::<Vec<_>>();
            parts.len()==3&&parts.iter().all(|p|!p.is_empty()&&p.len()<=5&&p.bytes().all(|b|b.is_ascii_digit()))
                &&parts[0].parse::<u32>().is_ok_and(|v|v>=18)
        };
        if self.version!=1||self.profile!=if web{"web-generated-v1"}else{"semantic-v1"}||self.typescript_version!=TS
            ||self.esbuild_version.as_deref()!=if web{Some(EMITTER)}else{None}
            ||!allowed_version(&self.node_version)||!matches!(self.platform.as_str(),"win32"|"linux"|"darwin")
            ||!matches!(self.arch.as_str(),"x64"|"arm64"){
            return Err("Unsupported host compiler receipt version, platform, profile or pinned compiler".into());
        }
        let mut wanted=BASE.to_vec();if web{wanted.extend(WEB)}wanted.sort_unstable();
        if self.artifacts.iter().map(|r|r.role.as_str()).ne(wanted)
            ||self.artifacts.iter().any(|r|r.bytes==0||r.bytes>MAX||!crate::application::semantic_generation::valid_fingerprint(&r.sha256)){
            return Err("Invalid, duplicate, missing or oversized host compiler receipt role".into());
        }
        Ok(())
    }
    pub(crate) fn verify_host(&self,node:&Path,tool:&Path,typescript:Option<&Path>,web:bool,control:Option<&BuildControl>)->Result<(),String>{
        self.validate(web)?;
        let platform=if cfg!(windows){"win32"}else if cfg!(target_os="macos"){"darwin"}else{"linux"};
        let arch=if cfg!(target_arch="x86_64"){"x64"}else if cfg!(target_arch="aarch64"){"arm64"}else{return Err("Unsupported host architecture".into())};
        if self.platform!=platform||self.arch!=arch{return Err("Compiler receiver host platform differs from receipt".into())}
        let tools=tool.parent().ok_or("Missing trusted tool directory")?;
        let default=tools.join("node_modules/typescript");
        let explicit=typescript.unwrap_or(&default);
        let ts_root=if explicit.is_dir(){explicit.to_path_buf()}else{
            if explicit.file_name().and_then(|n|n.to_str())!=Some("typescript.js"){
                return Err("Expected explicit TypeScript package root or lib/typescript.js".into());
            }
            explicit.parent().and_then(|p|p.parent()).ok_or("Missing TypeScript package root")?.to_path_buf()
        };
        let mut files=BTreeMap::<&str,PathBuf>::from([
            ("node",node.to_owned()),("host-lock",tools.join("package-lock.json")),("host-package",tools.join("package.json")),
            ("receipt-tool",tools.join("toolchain-receipt.cjs")),("typescript-package",ts_root.join("package.json")),
            ("typescript-api",ts_root.join("lib/typescript.js")),("typescript-cli",ts_root.join("bin/tsc")),
            ("typescript-cli-wrapper",ts_root.join("lib/tsc.js")),("typescript-cli-engine",ts_root.join("lib/_tsc.js")),
        ]);
        if web{
            let emitter=tools.join("node_modules/esbuild");
            let native=tools.join("node_modules/@esbuild").join(format!("{platform}-{arch}"));
            files.extend([("esbuild-package",emitter.join("package.json")),("esbuild-api",emitter.join("lib/main.js")),
                ("esbuild-native-package",native.join("package.json")),
                ("esbuild-native",native.join(if cfg!(windows){"esbuild.exe"}else{"bin/esbuild"}))]);
        }
        for artifact in &self.artifacts {
            let path=files.get(artifact.role.as_str()).ok_or("Unexpected compiler role")?.canonicalize().map_err(|e|e.to_string())?;
            let meta=fs::symlink_metadata(&path).map_err(|e|e.to_string())?;
            if !meta.is_file()||meta.len()!=artifact.bytes{return Err(format!("Host compiler artifact changed: {}",artifact.role))}
            let mut reader=fs::File::open(path).map_err(|e|e.to_string())?;
            let mut hash=Sha256::new();let mut buffer=[0;64*1024];let mut total=0;
            loop {
                if let Some(c)=control{c.checkpoint()?;}
                let n=reader.read(&mut buffer).map_err(|e|e.to_string())?;
                if n==0{break}total+=n as u64;
                if total>artifact.bytes{return Err("Host compiler artifact changed size".into())}
                hash.update(&buffer[..n]);
            }
            if total!=artifact.bytes||format!("{:x}",hash.finalize())!=artifact.sha256{
                return Err(format!("Host compiler artifact SHA-256 mismatch: {}",artifact.role))
            }
        }
        if let Some(c)=control{c.checkpoint()?;}Ok(())
    }
    #[cfg(test)]
    pub(crate) fn fixture(web:bool)->Self{
        let mut roles=BASE.to_vec();if web{roles.extend(WEB)}roles.sort_unstable();
        Self{version:1,profile:if web{"web-generated-v1"}else{"semantic-v1"}.into(),
            platform:if cfg!(windows){"win32"}else if cfg!(target_os="macos"){"darwin"}else{"linux"}.into(),
            arch:if cfg!(target_arch="aarch64"){"arm64"}else{"x64"}.into(),
            node_version:"v22.16.0".into(),typescript_version:TS.into(),esbuild_version:web.then(||EMITTER.into()),
            artifacts:roles.into_iter().map(|role|Record{role:role.into(),bytes:1,sha256:format!("{:x}",Sha256::digest(b"x"))}).collect()}
    }
}

#[cfg(test)]
#[test]
fn ts71_receipt_rejects_wrong_version_missing_duplicate_and_extra_roles(){
    let r=ToolchainReceipt::fixture(true);assert!(r.validate(true).is_ok());assert!(r.validate(false).is_err());
    let mut bad=r.clone();bad.typescript_version="7.0.2".into();assert!(bad.validate(true).is_err());
    let mut bad=r.clone();bad.artifacts.pop();assert!(bad.validate(true).is_err());
    let mut bad=r.clone();bad.artifacts.push(bad.artifacts[0].clone());assert!(bad.validate(true).is_err());
    let mut bad=r.clone();bad.artifacts[0].role="../outside".into();assert!(bad.validate(true).is_err());
}
#[cfg(test)]
#[test]
fn ts71_host_receipt_checks_actual_bytes_and_cancel_without_project_mutation(){
    use crate::infrastructure::host_process::RunDirectory;
    let run=RunDirectory::create().unwrap();let node=run.0.join("node.exe");let tool=run.0.join("snapshot.cjs");
    for p in ["node.exe","snapshot.cjs","package.json","package-lock.json","toolchain-receipt.cjs","node_modules/typescript/package.json",
        "node_modules/typescript/lib/typescript.js","node_modules/typescript/bin/tsc","node_modules/typescript/lib/tsc.js","node_modules/typescript/lib/_tsc.js"]{
        let f=run.0.join(p);fs::create_dir_all(f.parent().unwrap()).unwrap();fs::write(f,b"x").unwrap();
    }
    let r=ToolchainReceipt::fixture(false);
    assert!(r.verify_host(&node,&tool,None,false,None).is_ok());
    fs::write(run.0.join("node_modules/typescript/lib/typescript.js"),b"y").unwrap();
    assert!(r.verify_host(&node,&tool,None,false,None).unwrap_err().contains("SHA-256"));
    let c=BuildControl::default();c.cancel();assert!(r.verify_host(&node,&tool,None,false,Some(&c)).unwrap_err().contains("cancelled"));
}
