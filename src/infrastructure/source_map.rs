//! S7 Source Map v3 admission. The compiler is trusted, its staged bytes
//! still must refer only to the captured portable module graph.
use serde::Deserialize;
use std::collections::BTreeSet;
#[derive(Deserialize)]
#[serde(deny_unknown_fields,rename_all="camelCase")]
struct Map{
    version:u32,
    #[serde(default)] file:Option<String>,
    #[serde(default)] source_root:Option<String>,
    sources:Vec<String>,
    #[serde(default)] sources_content:Option<Vec<Option<String>>>,
    names:Vec<String>,
    mappings:String,
}
fn index(value:i64,size:usize,label:&str)->Result<usize,String>{
    usize::try_from(value).ok().filter(|n|*n<size).ok_or_else(||format!("Source map {label} out of bounds"))
}
fn add(value:&mut i64,delta:i64)->Result<(),String>{
    *value=value.checked_add(delta).ok_or("Source map delta overflow")?;Ok(())
}
fn digit(b:u8)->Option<u8>{match b{b'A'..=b'Z'=>Some(b-b'A'),b'a'..=b'z'=>Some(b-b'a'+26),b'0'..=b'9'=>Some(b-b'0'+52),b'+'=>Some(62),b'/'=>Some(63),_=>None}}
fn segment(raw:&str)->Result<Vec<i64>,String>{
    let mut result=Vec::with_capacity(5);let mut shift=0;let mut value=0u64;
    for b in raw.bytes(){
        let d=digit(b).ok_or("Invalid source map VLQ character")?;
        if shift>30{return Err("Source map VLQ exceeds 32-bit delta".into())}
        value|=u64::from(d&31)<<shift;shift+=5;
        if d&32==0{
            if value>u64::from(u32::MAX){return Err("Source map VLQ delta exceeds 32 bits".into())}
            let signed=(value>>1) as i64;result.push(if value&1==0{signed}else{-signed});value=0;shift=0;
            if result.len()>5{return Err("Invalid source map segment arity".into())}
        }
    }
    if shift!=0||!matches!(result.len(),1|4|5){return Err("Invalid source map segment arity or truncated VLQ".into())}Ok(result)
}
fn lengths(text:&str)->Vec<usize>{text.split('\n').map(|line|line.trim_end_matches('\r').encode_utf16().count()).collect()}
fn portable(id:&str)->bool{
    (id.starts_with("assets/")||id.starts_with("node_modules/")||id.starts_with("temp/generated/"))
        && !id.contains(['\\',':','\0'])&&!id.chars().any(char::is_control)
        && id.split('/').all(|p|!matches!(p,""|"."|".."))
}
pub(crate) fn validate(raw:&str,code:&str,graph:&serde_json::Value)->Result<(),String>{
    let map:Map=serde_json::from_str(raw).map_err(|e|format!("Invalid source map: {e}"))?;
    if code.is_empty()||map.version!=3||map.file.as_deref().is_some_and(|f|f!="bundle.mjs")||map.source_root.as_deref().is_some_and(|r|!r.is_empty())||map.sources.len()>2048||map.names.len()>100_000{return Err("Invalid source map header".into())}
    let captured:BTreeSet<_>=graph["modules"].as_array().into_iter().flatten().filter_map(|m|m["id"].as_str()).collect();
    let mut seen=BTreeSet::new();
    for source in &map.sources{
        let id=source.strip_prefix("cocos-project:").unwrap_or(source);
        if !portable(id)||!captured.contains(id)||!seen.insert(id){return Err(format!("Uncaptured or unsafe source map source: {source}"))}
    }
    let content=map.sources_content.unwrap_or_default();
    if content.len()!=map.sources.len()||content.iter().any(Option::is_none){return Err("Source map must contain captured source text".into())}
    let source_lines:Vec<_>=content.iter().map(|s|lengths(s.as_deref().unwrap_or(""))).collect();
    let code_lines=lengths(code);
    let(mut source,mut line,mut col,mut name)=(0i64,0i64,0i64,0i64);
    let mut count=0usize;
    for (generated_line,raw_line) in map.mappings.split(';').enumerate(){
        if generated_line>=code_lines.len(){return Err("Source map generated line out of bounds".into())}
        if raw_line.is_empty(){continue}
        let mut generated_col=0i64;
        for raw_segment in raw_line.split(','){
            count+=1;if count>2_000_000{return Err("Source map segment quota exceeded".into())}
            let fields=segment(raw_segment)?;
            if fields[0]<0{return Err("Source map generated columns run backward".into())}
            add(&mut generated_col,fields[0])?;
            if usize::try_from(generated_col).ok().is_none_or(|c|c>code_lines[generated_line]){return Err("Source map generated column out of bounds".into())}
            if fields.len()>1{
                add(&mut source,fields[1])?;add(&mut line,fields[2])?;add(&mut col,fields[3])?;
                let s=index(source,source_lines.len(),"source index")?;let l=index(line,source_lines[s].len(),"original line")?;
                if usize::try_from(col).ok().is_none_or(|c|c>source_lines[s][l]){return Err("Source map original column out of bounds".into())}
                if fields.len()==5{add(&mut name,fields[4])?;index(name,map.names.len(),"name index")?;}
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn s7_source_map_exact_captured_id_and_vlq_bounds(){
        let graph=serde_json::json!({"modules":[{"id":"assets/main.ts"}]});
        let mut m=serde_json::json!({"version":3,"sources":["cocos-project:assets/main.ts"],"sourcesContent":["let a=1;"],"names":[],"mappings":"AAAA"});
        assert!(validate(&m.to_string(),"let a=1;",&graph).is_ok());
        for (field,bad) in [("sources",serde_json::json!(["file:///private"])),("sources",serde_json::json!(["assets/other.ts"])),("sourcesContent",serde_json::json!([null])),("mappings",serde_json::json!("g")),("mappings",serde_json::json!("CAAA,KAAA")),("mappings",serde_json::json!("ACAA")),("mappings",serde_json::json!("AAAAA")),("mappings",serde_json::json!("AAAA;;AAAA"))]{
            let original=m[field].clone();m[field]=bad;assert!(validate(&m.to_string(),"x",&graph).is_err(),"{field}: {m}");m[field]=original;
        }
    }
}
