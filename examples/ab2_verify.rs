//! Independent native readback of an AB2 package (not a player).
use cocos_editor_rs::domain::content_addressables::{validate_catalog,validate_pins,archive::verify_archive};
use sha2::{Digest,Sha256};
use std::{fs,io::Read,path::Path,collections::BTreeSet};
fn fail(e:impl std::fmt::Display)->String{e.to_string()}
fn read(path:&Path)->Result<Vec<u8>,String>{
    let m=fs::symlink_metadata(path).map_err(fail)?;
    if !m.is_file()||m.file_type().is_symlink()||m.len()>4*1024*1024{return Err("invalid AB2 metadata".into())}
    let mut b=Vec::new();fs::File::open(path).map_err(fail)?.take(4*1024*1024+1).read_to_end(&mut b).map_err(fail)?;
    if b.len() as u64!=m.len(){return Err("AB2 metadata drift".into())} Ok(b)
}
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn run()->Result<(),String>{
    let args:Vec<_>=std::env::args_os().collect();if args.len()!=3{return Err("usage: ab2_verify <package directory> <receipt sha256>".into())}
    let root=Path::new(&args[1]);let m=fs::symlink_metadata(root).map_err(fail)?;
    if !m.is_dir()||m.file_type().is_symlink(){return Err("invalid package root".into())}
    let receipt=read(&root.join("ab2-receipt.json"))?;if args[2].to_str()!=Some(sha(&receipt).as_str()){return Err("receipt pin mismatch".into())}
    let r:serde_json::Value=serde_json::from_slice(&receipt).map_err(fail)?;
    let cb=read(&root.join("catalog.json"))?;let pb=read(&root.join("pins.json"))?;
    if r["version"]!=1||r["status"]!="archived-content-candidate"||r["buildQualified"]!=false||r["catalogSha256"]!=sha(&cb)||r["pinsSha256"]!=sha(&pb){return Err("AB2 identity drift".into())}
    let c=validate_catalog(&cb)?;let pins=validate_pins(&pb,&c)?;
    let expected:BTreeSet<_>=["ab2-receipt.json".to_owned(),"catalog.json".to_owned(),"pins.json".to_owned()].into_iter().chain(c.archives.iter().map(|x|x.alias.clone())).collect();
    let actual=fs::read_dir(root).map_err(fail)?.map(|x|x.map_err(fail).and_then(|d|d.file_name().into_string().map_err(|_|"invalid name".into()))).collect::<Result<BTreeSet<_>,_>>()?;
    if expected!=actual{return Err("AB2 unexpected loose/missing payload".into())}
    let mut seen=BTreeSet::new();let mut bytes=0;let mut payload=0;
    for (route,pin) in c.archives.iter().zip(&pins.archives){
        let p=root.join(&route.alias);let m=fs::symlink_metadata(&p).map_err(fail)?;
        if !m.is_file()||m.file_type().is_symlink(){return Err("invalid archive path".into())}
        let mut fd=fs::File::open(p).map_err(fail)?;let index=verify_archive(&mut fd,route,pin,&c)?;
        for object in index.objects{if !seen.insert((route.id.clone(),object.id)){return Err("duplicate physical object".into())}payload+=object.encoded_length;}
        bytes+=pin.bytes;if bytes>256*1024*1024{return Err("AB2 total quota".into())}
    }
    if r["summary"]["archives"]!=c.archives.len()||r["summary"]["objects"]!=seen.len()||r["summary"]["archiveBytes"]!=bytes||r["summary"]["payloadBytes"]!=payload||r["summary"]["loosePayloadFiles"]!=0{return Err("AB2 measured totals differ".into())}
    println!("AB2 native readback: {} archives, {} objects, {} bytes, no loose payload",c.archives.len(),seen.len(),bytes);
    Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}}
