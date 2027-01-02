//! AB0 pure CCDATA v1 contract. No writer, I/O, runtime loader or build switch.
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};
const FILE:u64=256*1024*1024;
const INDEX:u64=4*1024*1024;
const ENTRY:u64=32*1024*1024;
const OBJECTS:usize=8192;
const BUNDLES:usize=128;
const ASSETS:usize=8192;
const SAFE:u64=9_007_199_254_740_991;
pub type Result<T>=std::result::Result<T,String>;
fn check(ok:bool,msg:&str)->Result<()>{if ok{Ok(())}else{Err(format!("AB0 {msg}"))}}
fn slug(s:&str)->bool{
    !s.is_empty()&&s.len()<=40&&s.as_bytes()[0].is_ascii_lowercase()&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'-')&& !matches!(s,"con"|"prn"|"aux"|"nul"|"com1"|"com2"|"com3"|"com4"|"com5"|"com6"|"com7"|"com8"|"com9"|"lpt1"|"lpt2"|"lpt3"|"lpt4"|"lpt5"|"lpt6"|"lpt7"|"lpt8"|"lpt9")
}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn uuid(s:&str)->bool{s.len()==36&&s.bytes().enumerate().all(|(i,b)|if [8,13,18,23].contains(&i){b==b'-'}else{b.is_ascii_digit()||matches!(b,b'a'..=b'f')})}
fn child(s:&str)->bool{!s.is_empty()&&s.len()<=64&&s.as_bytes()[0].is_ascii_alphanumeric()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))}
fn ty(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.as_bytes()[0].is_ascii_alphabetic()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.:-".contains(&b))}
fn address(s:&str)->bool{!s.is_empty()&&s.len()<=256&&!s.contains('\\')&&s.chars().all(|c|c>='\u{20}'&&c!='\u{7f}')&&s.split('/').all(|p|!p.is_empty()&&!matches!(p,"."|".."))}
fn asset_id(s:&str)->bool{s.split_once(':').is_some_and(|(u,c)|uuid(u)&&(c.is_empty()||child(c)))}
fn sorted<T>(xs:&[T],key:impl Fn(&T)->&str,valid:impl Fn(&T)->bool,max:usize)->Result<()>{
    check(xs.len()<=max,"list quota")?;
    let mut prev="";for x in xs{let k=key(x);check(valid(x)&&k>prev,"invalid/duplicate/unsorted identity")?;prev=k;}Ok(())
}
fn ids(xs:&[String],max:usize)->Result<()>{sorted(xs,|x|x,|x|slug(x),max)}
fn bounded(v:&serde_json::Value,depth:usize,n:&mut usize)->Result<()>{
    *n+=1;check(depth<=24&&*n<=500_000,"JSON depth/node quota")?;
    match v{
        serde_json::Value::Array(a)=>for x in a{bounded(x,depth+1,n)?},
        serde_json::Value::Object(o)=>for(k,x) in o{check(!matches!(k.as_str(),"__proto__"|"constructor"|"prototype"),"unsafe key")?;bounded(x,depth+1,n)?},
        _=>(),
    }Ok(())
}
fn canonical<T:for<'de>Deserialize<'de>>(raw:&[u8])->Result<T>{
    check(!raw.is_empty()&&raw.len() as u64<=INDEX,"JSON bytes")?;
    let v:serde_json::Value=serde_json::from_slice(raw).map_err(|e|e.to_string())?;
    bounded(&v,0,&mut 0)?;
    check(serde_json::to_vec(&v).map_err(|e|e.to_string())?==raw,"noncanonical/duplicate JSON")?;
    serde_json::from_value(v).map_err(|e|e.to_string())
}
fn align(x:u64)->u64{(x+15)&!15}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Header{pub count:usize,pub index_offset:u64,pub index_length:u64,pub payload_offset:u64,pub file_length:u64}
pub fn parse_header(raw:&[u8],actual:u64)->Result<Header>{
    check(raw.len()==64&&&raw[..8]==b"CCDATA01","magic/header length")?;
    let u16_at=|i|u16::from_le_bytes(raw[i..i+2].try_into().unwrap());
    let u32_at=|i|u32::from_le_bytes(raw[i..i+4].try_into().unwrap());
    let u64_at=|i|u64::from_le_bytes(raw[i..i+8].try_into().unwrap());
    check(u16_at(8)==1&&u16_at(10)==0&&raw[48..].iter().all(|&x|x==0),"version/flags/reserved")?;
    let count=u32_at(12) as usize;check(count>0&&count<=OBJECTS,"entry count")?;
    let (index_offset,index_length,payload_offset,file_length)=(u64_at(16),u64_at(24),u64_at(32),u64_at(40));
    check([index_offset,index_length,payload_offset,file_length].into_iter().all(|x|x<=FILE),"range budget")?;
    check(index_offset==64&&index_length>0&&index_length<=INDEX&&payload_offset==align(index_offset+index_length)&&file_length>=payload_offset&&actual==file_length,"header bounds/length")?;
    Ok(Header{count,index_offset,index_length,payload_offset,file_length})
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Catalog{
    pub version:u32,pub package_id:String,pub generation:u64,pub target:String,pub mode:String,pub abi:String,pub packing_mode:String,
    pub bundles:Vec<Bundle>,pub archives:Vec<Route>,pub assets:Vec<Asset>,
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Bundle{pub id:String,pub archive_id:String,pub dependencies:Vec<String>}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Route{pub id:String,pub alias:String,pub bundle_ids:Vec<String>}
// Nullable fields are required, even though null is a legitimate value.
fn nullable<'de,D:serde::Deserializer<'de>,T:Deserialize<'de>>(d:D)->std::result::Result<Option<T>,D::Error>{Option::<T>::deserialize(d)}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Asset{pub id:String,pub uuid:String,#[serde(deserialize_with="nullable")]pub subasset:Option<String>,#[serde(rename="type")]pub kind:String,#[serde(deserialize_with="nullable")]pub address:Option<String>,pub labels:Vec<String>,pub bundle_id:String,pub object_id:String,pub dependencies:Vec<String>}
fn validate(c:&Catalog)->Result<()>{
    check(c.version==1&&slug(&c.package_id)&&c.generation>0&&c.generation<=SAFE&&c.target=="web-webgl2"&&matches!(c.mode.as_str(),"debug"|"release")&&sha(&c.abi)&&matches!(c.packing_mode.as_str(),"per-bundle"|"pack-all"|"custom"),"catalog identity")?;
    sorted(&c.bundles,|b|&b.id,|b|slug(&b.id)&&slug(&b.archive_id),BUNDLES)?;
    for b in &c.bundles{ids(&b.dependencies,BUNDLES)?;}
    sorted(&c.archives,|a|&a.id,|a|slug(&a.id)&&a.alias.strip_suffix(".data").is_some_and(slug)&&!a.bundle_ids.is_empty(),BUNDLES)?;
    check(!c.bundles.is_empty()&&!c.archives.is_empty()&&(c.packing_mode!="pack-all"||c.archives.len()==1)&&(c.packing_mode!="per-bundle"||c.archives.iter().all(|a|a.bundle_ids.len()==1)),"packing mode structure")?;
    let bm:BTreeMap<_,_>=c.bundles.iter().map(|b|(b.id.as_str(),b)).collect();
    let mut assigned=BTreeSet::new();let mut aliases=BTreeSet::new();
    for a in &c.archives{ids(&a.bundle_ids,BUNDLES)?;check(aliases.insert(a.alias.as_str()),"duplicate archive alias")?;
        for b in &a.bundle_ids{check(assigned.insert(b.as_str())&&bm.get(b.as_str()).is_some_and(|r|r.archive_id==a.id),"archive membership")?}}
    check(assigned.len()==bm.len(),"missing archive assignment")?;
    fn visit<'a>(key:&'a str,bm:&BTreeMap<&'a str,&'a Bundle>,active:&mut BTreeSet<&'a str>,memo:&mut BTreeMap<&'a str,BTreeSet<&'a str>>)->Result<BTreeSet<&'a str>>{
        if let Some(set)=memo.get(key){return Ok(set.clone())}let b=bm.get(key).ok_or("AB0 missing bundle")?;
        check(active.insert(key),"bundle cycle")?;let mut deps=BTreeSet::new();for d in &b.dependencies{deps.insert(d.as_str());deps.extend(visit(d,bm,active,memo)?);}active.remove(key);memo.insert(key,deps.clone());Ok(deps)
    }
    let mut closures=BTreeMap::new();for k in bm.keys(){visit(k,&bm,&mut BTreeSet::new(),&mut closures)?;}
    sorted(&c.assets,|a|&a.id,|a|uuid(&a.uuid)&&a.subasset.as_deref().is_none_or(child)&&a.id==format!("{}:{}",a.uuid,a.subasset.as_deref().unwrap_or(""))&&ty(&a.kind)&&a.address.as_deref().is_none_or(address)&&slug(&a.bundle_id)&&bm.contains_key(a.bundle_id.as_str())&&sha(&a.object_id),ASSETS)?;
    let am:BTreeMap<_,_>=c.assets.iter().map(|a|(a.id.as_str(),a)).collect();
    let mut addresses=BTreeSet::new();
    for a in &c.assets{ids(&a.labels,BUNDLES)?;sorted(&a.dependencies,|x|x,|x|asset_id(x),ASSETS)?;
        if let Some(addr)=&a.address{check(addresses.insert(addr.as_str()),"duplicate address")?;}
        for d in &a.dependencies{check(am.get(d.as_str()).is_some_and(|t|d!=&a.id&&(t.bundle_id==a.bundle_id||closures[a.bundle_id.as_str()].contains(t.bundle_id.as_str()))),"missing/out-of-closure asset dependency")?;}
    }Ok(())
}
pub fn validate_catalog(raw:&[u8])->Result<Catalog>{let c=canonical(raw)?;validate(&c)?;Ok(c)}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Pins{pub version:u32,pub package_id:String,pub generation:u64,pub catalog_sha256:String,pub archives:Vec<ArchivePin>}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ArchivePin{pub id:String,pub bytes:u64,pub sha256:String,pub index_sha256:String}
pub fn validate_pins(raw:&[u8],c:&Catalog)->Result<Pins>{
    validate(c)?;
    let p:Pins=canonical(raw)?;
    let bytes=serde_json::to_vec(&serde_json::to_value(c).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    check(p.version==1&&p.package_id==c.package_id&&p.generation==c.generation&&p.catalog_sha256==format!("{:x}",Sha256::digest(bytes)),"pin identity")?;
    sorted(&p.archives,|a|&a.id,|a|slug(&a.id)&&a.bytes>=64&&a.bytes<=FILE&&sha(&a.sha256)&&sha(&a.index_sha256),BUNDLES)?;
    check(p.archives.len()==c.archives.len()&&p.archives.iter().zip(&c.archives).all(|(a,b)|a.id==b.id),"pin inventory")?;Ok(p)
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct ArchiveIndex{pub version:u32,pub archive_id:String,pub bundle_ids:Vec<String>,pub objects:Vec<Object>,#[serde(deserialize_with="nullable")]pub catalog:Option<Catalog>}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Object{pub id:String,pub kind:String,pub codec:String,pub offset:u64,pub encoded_length:u64,pub decoded_length:u64,pub encoded_sha256:String,pub decoded_sha256:String,pub owners:Vec<String>}
pub fn validate_index(raw:&[u8],h:&Header)->Result<ArchiveIndex>{
    check(raw.len() as u64==h.index_length,"index length")?;
    let ix:ArchiveIndex=canonical(raw)?;
    ids(&ix.bundle_ids,BUNDLES)?;check(ix.version==1&&slug(&ix.archive_id)&&!ix.bundle_ids.is_empty(),"index identity")?;
    sorted(&ix.objects,|o|&o.id,|o|sha(&o.id)&&o.id==o.decoded_sha256&&o.codec=="none"&&o.encoded_sha256==o.decoded_sha256&&matches!(o.kind.as_str(),"scene"|"prefab"|"scriptable"|"texture"|"material"|"effect"|"mesh"|"font"|"audio"|"animation"|"raw"|"metadata")&&o.offset<=FILE&&o.encoded_length<=ENTRY&&o.encoded_length==o.decoded_length,OBJECTS)?;
    let mut next=h.payload_offset;
    for o in &ix.objects{ids(&o.owners,BUNDLES)?;check(!o.owners.is_empty()&&o.owners.iter().all(|b|ix.bundle_ids.binary_search(b).is_ok()),"object owners")?;
        check(o.offset==align(next)&&o.offset<=h.file_length&&o.encoded_length<=h.file_length-o.offset,"object bounds/overlap")?;next=o.offset+o.encoded_length;}
    check(ix.objects.len()==h.count&&next==h.file_length,"object count/end")?;
    if let Some(c)=&ix.catalog{validate(c)?;check(c.packing_mode=="pack-all"&&c.archives[0].id==ix.archive_id&&c.archives[0].bundle_ids==ix.bundle_ids,"embedded catalog scope")?;
        let objects:BTreeMap<_,_>=ix.objects.iter().map(|o|(o.id.as_str(),o)).collect();
        for a in &c.assets{check(objects.get(a.object_id.as_str()).is_some_and(|o|o.owners.binary_search(&a.bundle_id).is_ok()),"embedded asset object missing")?;}
    }Ok(ix)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn hex(s:&str)->Vec<u8>{s.as_bytes().chunks_exact(2).map(|b|u8::from_str_radix(std::str::from_utf8(b).unwrap(),16).unwrap()).collect()}
    #[test]
    fn ab0_shared_golden_catalog_index_pins(){
        let g:serde_json::Value=serde_json::from_str(include_str!("../../../tests/fixtures/ab0/ab0-golden.json")).unwrap();
        assert_eq!(g["version"],1);let mut count=0;
        for c in g["catalogs"].as_array().unwrap(){let r=validate_catalog(c["json"].as_str().unwrap().as_bytes());assert_eq!(r.is_ok(),c["accept"].as_bool().unwrap(),"{} {r:?}",c["name"]);count+=1;}
        for c in g["indices"].as_array().unwrap(){let r=parse_header(&hex(c["headerHex"].as_str().unwrap()),c["actualLength"].as_u64().unwrap()).and_then(|h|validate_index(c["indexJson"].as_str().unwrap().as_bytes(),&h));assert_eq!(r.is_ok(),c["accept"].as_bool().unwrap(),"{} {r:?}",c["name"]);count+=1;}
        for c in g["pins"].as_array().unwrap(){let cat=validate_catalog(c["catalog"].as_str().unwrap().as_bytes()).unwrap();let r=validate_pins(c["json"].as_str().unwrap().as_bytes(),&cat);assert_eq!(r.is_ok(),c["accept"].as_bool().unwrap(),"{} {r:?}",c["name"]);count+=1;}
        assert_eq!(count,50);
    }
    #[test]
    fn ab0_invalid_utf8_limits(){assert!(validate_catalog(&[0xff,0xfe]).is_err());assert!(validate_catalog(&vec![b' ';4*1024*1024+1]).is_err());assert!(parse_header(&[0;63],63).is_err());}
}

pub mod planner;

pub mod archive;

pub mod network_policy;
