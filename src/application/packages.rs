//! Project dependency use cases, independent of npm and filesystem.
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, Default)]
pub struct PackageStatus {
    pub manifest: bool,
    pub lockfile: bool,
    pub installed_directory: bool,
    pub dependencies: BTreeMap<String,String>,
    pub dev_dependencies: BTreeMap<String,String>,
}

#[derive(Clone, Debug)]
pub enum PackageAction {
    Initialize,
    Lock,
    Restore,
    Add { name: String, version: String },
    Remove { name: String },
}

pub trait PackageManager {
    fn status(&self) -> Result<PackageStatus,String>;
    fn start(&self, action: PackageAction) -> Result<Receiver<Result<(),String>>,String>;
}

/// Registry names only. Reject URLs, paths, aliases, shell metacharacters and flags.
pub fn valid_name(name:&str)->bool {
    fn part(s:&str)->bool {
        !s.is_empty() && s.len()<=214 && s.as_bytes()[0].is_ascii_alphanumeric()
            && s.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||matches!(c,b'-'|b'_'|b'.'))
    }
    if name.len()>214 { return false; }
    match name.strip_prefix('@') {
        Some(scoped)=>scoped.split_once('/').is_some_and(|(scope,name)|part(scope)&&part(name)),
        None=>part(name),
    }
}

/// Initial UI accepts exact stable x.y.z only. Other npm specifications can be
/// authored in package.json and restored explicitly; no shell arguments from it.
pub fn valid_version(version:&str)->bool {
    let parts:Vec<_>=version.split('.').collect();
    parts.len()==3 && parts.iter().all(|p|!p.is_empty()&&p.bytes().all(|c|c.is_ascii_digit())
        && (p.len()==1||!p.starts_with('0')) && p.parse::<u64>().is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_arguments_are_restricted() {
        for name in ["dayjs","@scope/library","gl-matrix"] { assert!(valid_name(name)); }
        for name in ["--help","../x","https://x","@a/b/c","a&b","a%PATH%","UPPER","a b"] { assert!(!valid_name(name)); }
        for version in ["1.2.3","0.0.0"] { assert!(valid_version(version)); }
        for version in ["latest","^1.2.3","1.2","1.2.3&whoami","01.2.3","1.2.3-beta"] { assert!(!valid_version(version)); }
    }
}
