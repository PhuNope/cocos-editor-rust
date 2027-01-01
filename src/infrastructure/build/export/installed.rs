//! Exact installed FC5 player capability and immutable resource UUID catalog.
//! Inputs are already independently verified FC3/FC4 physical bytes.
use super::{FileRecord,resources::Plan,digest};
use serde_json::{Value as J,json};
const ABI_FIELDS:[&str;11]=["target","architecture","distribution","mode","catalogFingerprint","mappingSha256","compilerSourceSha256","ccConfigSha256","engineToolVersion","typescriptVersion","flags"];
fn record(files:&[FileRecord],path:&str)->Result<J,String>{
    let r=files.iter().find(|f|f.path==path).ok_or_else(||format!("FC5 missing installed artifact {path}"))?;
    Ok(serde_json::to_value(r).map_err(|e|e.to_string())?)
}
fn sha_value(v:&J)->bool{v.as_str().is_some_and(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')))}
pub(super) fn make(physical:&J,plan:&Plan,files:&[FileRecord],manifest_hash:&str,plan_hash:&str,profile:&str,key:&str)->Result<J,String>{
    if physical["status"]!="compiled-selected-webgl2"||physical["profileId"]!=profile||physical["cacheKey"]!=key
        ||physical["target"]!="web-webgl2"||physical["architecture"]!="browser"||!matches!(physical["distribution"].as_str(),Some("static-web"|"development"))
        ||physical["engineToolVersion"]!="2.3.16"||physical["typescriptVersion"]!="5.8.3"||
        !["catalogFingerprint","mappingSha256","compilerSourceSha256","ccConfigSha256","discoveryFingerprint"].iter().all(|k|sha_value(&physical[*k])){return Err("FC5 compiler ABI mismatch".into())}
    let expected_engine=record(files,"engine/cc.js")?;
    if physical["engineFile"]!=expected_engine{return Err("FC5 engine artifact mismatch".into())}
    let logical=physical["requested"].as_array().ok_or("FC5 logical features missing")?;
    let enabled=logical.iter().any(|v|v=="remote-content");
    if physical["remoteContent"]!=enabled{return Err("FC5 remote capability does not match selected profile".into())}
    let loaders=if enabled{vec![record(files,"fc5-contract.mjs")?,record(files,"fc5-resource-loader.mjs")?]}else{
        if files.iter().any(|r|matches!(r.path.as_str(),"fc5-contract.mjs"|"fc5-resource-loader.mjs")){return Err("FC5 unexpected adapter in clipped output".into())}vec![]
    };
    let mut toolchain=serde_json::Map::new();
    for k in ABI_FIELDS{toolchain.insert(k.to_owned(),physical[k].clone());}
    let mut assets:Vec<J>=plan.rows.iter().filter(|r|r.decision=="keep").map(|r|json!({"uuid":r.uuid,"source":r.path,"bundle":r.bundle,"bytes":r.bytes,"sha256":r.sha256,"dependencies":r.dependencies})).collect();
    assets.sort_by(|a,b|a["uuid"].as_str().cmp(&b["uuid"].as_str()));
    let result=json!({"version":1,"abi":"cocos-fc5-installed-v1","enabled":enabled,"profileId":profile,"cacheKey":key,
        "discoveryFingerprint":physical["discoveryFingerprint"],"toolchain":toolchain,
        "capabilities":{"logical":logical,"compiler":physical["features"],"exports":physical["publicExports"]},
        "engine":expected_engine,"loaders":loaders,"resourceManifestSha256":manifest_hash,"resourcePlanSha256":plan_hash,"resources":assets});
    Ok(result)
}
pub(super) fn config_with_pin(bytes:&[u8],installed:&J,raw:&[u8])->Result<Vec<u8>,String>{
    let mut config:J=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    let obj=config.as_object_mut().ok_or("FC5 invalid trusted config")?;
    if obj.contains_key("fc5InstalledSha256"){return Err("FC5 unexpected preinstalled pin".into())}
    if installed["enabled"]==true{obj.insert("fc5InstalledSha256".into(),json!(digest(raw)));}
    serde_json::to_vec(&config).map_err(|e|e.to_string())
}
