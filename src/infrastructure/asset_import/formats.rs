//! Bounded source catalog adapters. These are not runtime conversion.
use crate::{application::asset_import::ImportCatalog,domain::{Value,material::Material,static_mesh::StaticMesh}};
use image::{Rgba,RgbaImage};
use serde_json::Value as J;
use std::collections::BTreeMap;
const INK:Rgba<u8>=Rgba([90,220,192,255]);
const BG:Rgba<u8>=Rgba([18,28,42,255]);
fn u16le(b:&[u8],p:usize)->Result<u16,String>{Ok(u16::from_le_bytes(b.get(p..p+2).ok_or("Truncated source")?.try_into().unwrap()))}
fn u32le(b:&[u8],p:usize)->Result<u32,String>{Ok(u32::from_le_bytes(b.get(p..p+4).ok_or("Truncated source")?.try_into().unwrap()))}
fn u16be(b:&[u8],p:usize)->Result<u16,String>{Ok(u16::from_be_bytes(b.get(p..p+2).ok_or("Truncated font")?.try_into().unwrap()))}
fn u32be(b:&[u8],p:usize)->Result<u32,String>{Ok(u32::from_be_bytes(b.get(p..p+4).ok_or("Truncated font")?.try_into().unwrap()))}
fn cat(kind:&str,details:Vec<String>)->ImportCatalog{ImportCatalog{kind:kind.into(),details,subassets:vec![]}}
pub(super) fn texture_catalog(uuid:&str,w:u32,h:u32)->Result<ImportCatalog,String>{
    let mut c=cat("texture",vec![format!("{w} × {h} source pixels")]);
    c.add(uuid,"texture","texture","Texture 2D")?;c.add(uuid,"sprite-frame","sprite-frame","Full Image SpriteFrame (preview descriptor)")?;Ok(c)
}
pub(super) fn renderer_catalog(uuid:&str,count:usize)->Result<ImportCatalog,String>{
    let mut c=cat("renderer",vec![format!("{count} renderer features")]);for i in 0..count{c.add(uuid,&format!("feature/{i}"),"renderer-feature",&format!("Feature {}",i+1))?;}Ok(c)
}
fn line(img:&mut RgbaImage,(mut x,mut y):(i32,i32),(x1,y1):(i32,i32)){
    let dx=(x1-x).abs();let dy=-(y1-y).abs();let sx=if x<x1{1}else{-1};let sy=if y<y1{1}else{-1};let mut err=dx+dy;
    loop{if x>=0&&y>=0&&(x as u32)<img.width()&&(y as u32)<img.height(){img.put_pixel(x as u32,y as u32,INK);}
        if x==x1&&y==y1{break}let e=2*err;if e>=dy{err+=dy;x+=sx}if e<=dx{err+=dx;y+=sy}}
}
pub(super) fn mesh(bytes:&[u8],uuid:&str,edge:u32)->Result<(ImportCatalog,RgbaImage),String>{
    let m=StaticMesh::parse(bytes)?;
    let mut min=[f32::INFINITY;3];let mut max=[f32::NEG_INFINITY;3];
    for &idx in &m.indices{for i in 0..3{let v=m.positions[usize::from(idx)*3+i];min[i]=min[i].min(v);max[i]=max[i].max(v);}}
    let mut c=cat("mesh",vec![format!("{} vertices · {} indexed triangles",m.positions.len()/3,m.indices.len()/3),format!("Indexed bounds [{:.3}, {:.3}, {:.3}] → [{:.3}, {:.3}, {:.3}]",min[0],min[1],min[2],max[0],max[1],max[2]),"XY wireframe projection".into()]);c.add(uuid,"mesh","mesh","Indexed mesh")?;
    let mut img=RgbaImage::from_pixel(edge,edge,BG);let margin=6.0;let span=(max[0]-min[0]).max(max[1]-min[1]).max(0.00001);
    let scale=(edge as f32-2.*margin)/span;
    let point=|id:u16|{let i=usize::from(id)*3;((margin+(m.positions[i]-min[0])*scale).round() as i32,(edge as f32-margin-(m.positions[i+1]-min[1])*scale).round() as i32)};
    for tri in m.indices.chunks_exact(3){line(&mut img,point(tri[0]),point(tri[1]));line(&mut img,point(tri[1]),point(tri[2]));line(&mut img,point(tri[2]),point(tri[0]));}
    Ok((c,img))
}
pub(super) fn material(bytes:&[u8],uuid:&str,edge:u32)->Result<(ImportCatalog,RgbaImage),String>{
    let m=Material::parse(std::str::from_utf8(bytes).map_err(|e|e.to_string())?)?;
    let mut c=cat("material",vec![format!("Technique {} · {} passes",m.technique,m.passes.len()),format!("Effect native UUID: {}",m.effect),"MainColor swatches (not shader rendering)".into()]);
    let mut img=RgbaImage::from_pixel(edge,edge,BG);
    for (i,pass) in m.passes.iter().enumerate(){
        c.add(uuid,&format!("pass/{i}"),"material-pass",&format!("Pass {}",i+1))?;
        let color=pass.iter().find(|f|f.name=="mainColor").and_then(|f|match &f.value{Value::Color(c)=>Some(*c),_=>None}).ok_or("Missing mainColor")?;
        let lo=i as u32*edge/m.passes.len() as u32;let hi=(i as u32+1)*edge/m.passes.len() as u32;
        for y in lo..hi{for x in 0..edge{img.put_pixel(x,y,Rgba([color.r,color.g,color.b,color.a]));}}
    }Ok((c,img))
}
pub(super) fn wav(bytes:&[u8],uuid:&str,edge:u32)->Result<(ImportCatalog,RgbaImage),String>{
    if bytes.get(..4)!=Some(b"RIFF")||bytes.get(8..12)!=Some(b"WAVE")||u32le(bytes,4)? as usize!=bytes.len().saturating_sub(8){return Err("Expected complete RIFF/WAVE".into())}
    let mut pos=12;let mut fmt=None;let mut data=None;
    while pos<bytes.len(){
        let tag=bytes.get(pos..pos+4).ok_or("Truncated WAV chunk")?;let len=u32le(bytes,pos+4)? as usize;let start=pos+8;
        let end=start.checked_add(len).ok_or("WAV chunk overflow")?;let chunk=bytes.get(start..end).ok_or("Truncated WAV payload")?;
        match tag{b"fmt "=>{if fmt.replace(chunk).is_some(){return Err("Duplicate WAV format".into())}},b"data"=>{if data.replace(chunk).is_some(){return Err("Duplicate WAV data".into())}},_=>{}}
        pos=end.checked_add(len&1).ok_or("WAV offset overflow")?;if pos>bytes.len(){return Err("Missing WAV pad byte".into())}
    }
    let f=fmt.ok_or("Missing WAV format")?;let data=data.ok_or("Missing WAV samples")?;
    let channels=u16le(f,2)?;let rate=u32le(f,4)?;let align=u16le(f,12)?;
    if u16le(f,0)?!=1||u16le(f,14)?!=16||!(1..=8).contains(&channels)||!(8000..=192000).contains(&rate)||align!=channels*2||u32le(f,8)?!=rate*u32::from(align)||data.is_empty()||data.len()%usize::from(align)!=0{return Err("Only complete PCM16 WAV, 1–8 channels, 8–192 kHz, supported".into())}
    let frames=data.len()/usize::from(align);let h=edge/2;let mut img=RgbaImage::from_pixel(edge,h,BG);
    for x in 0..edge{
        let start=(x as usize*frames/edge as usize).min(frames-1);let end=((x as usize+1)*frames/edge as usize).max(start+1).min(frames);
        let mut lo=0i16;let mut hi=0i16;for s in data[start*usize::from(align)..end*usize::from(align)].chunks_exact(2){let v=i16::from_le_bytes([s[0],s[1]]);lo=lo.min(v);hi=hi.max(v);}
        let y=|v:i16|((h-1) as f64*(1.-(v as f64+32768.)/65535.)).round() as i32;
        line(&mut img,(x as i32,y(hi)),(x as i32,y(lo)));
    }
    let mut c=cat("audio",vec![format!("{rate} Hz · {channels} channels · PCM16"),format!("{:.4} seconds · {frames} frames",frames as f64/rate as f64)]);c.add(uuid,"clip","audio-clip","Audio clip")?;Ok((c,img))
}
pub(super) fn font(bytes:&[u8],uuid:&str)->Result<ImportCatalog,String>{
    let magic=bytes.get(..4).ok_or("Truncated font")?;
    if magic!=b"OTTO"&&magic!=[0,1,0,0]{return Err("Only single-face TrueType/OpenType SFNT supported".into())}
    let count=u16be(bytes,4)? as usize;if !(1..=128).contains(&count)||12+16*count>bytes.len(){return Err("Invalid font table directory".into())}
    let mut tables=BTreeMap::new();
    for i in 0..count{let p=12+i*16;let tag=bytes[p..p+4].to_vec();let start=u32be(bytes,p+8)? as usize;let len=u32be(bytes,p+12)? as usize;
        let table=bytes.get(start..start.checked_add(len).ok_or("Font table overflow")?).ok_or("Font table outside source")?;
        if start<12+16*count||tables.insert(tag,table).is_some(){return Err("Invalid or duplicate font table".into())}
    }
    let head=*tables.get(b"head".as_slice()).ok_or("Missing font head")?;let maxp=*tables.get(b"maxp".as_slice()).ok_or("Missing font maxp")?;
    let cmap=*tables.get(b"cmap".as_slice()).ok_or("Missing font cmap")?;
    let units=u16be(head,18)?;let glyphs=u16be(maxp,4)?;
    if head.len()<54||u32be(head,12)?!=0x5f0f3cf5||!(16..=16384).contains(&units)||glyphs==0||u16be(cmap,0)?!=0{return Err("Invalid font metrics".into())}
    let mut c=cat("font",vec![format!("{} · {count} tables",if magic==b"OTTO"{"OpenType"}else{"TrueType"}),format!("{glyphs} glyphs · {units} units/em"),"Font metrics only; no glyph rasterization".into()]);c.add(uuid,"face/0","font-face","Font face")?;Ok(c)
}

// glTF structural source catalog, not mesh conversion. Explicit URI inventory is
// mapped by the caller to project assets; no network or data URI access.
pub(super) struct Gltf{pub catalog:ImportCatalog,pub uris:BTreeMap<String,u64>}
fn arr<'a>(j:&'a J,key:&str)->Result<&'a [J],String>{match j.get(key){None=>Ok(&[]),Some(v)=>v.as_array().filter(|a|a.len()<=128&&a.iter().all(J::is_object)).map(Vec::as_slice).ok_or_else(||format!("Invalid glTF {key} array"))}}
fn number(j:&J,key:&str)->Result<u64,String>{j.get(key).and_then(J::as_u64).ok_or_else(||format!("Missing integer glTF {key}"))}
fn uri(j:&J)->Result<Option<&str>,String>{match j.get("uri"){None=>Ok(None),Some(v)=>v.as_str().filter(|s|!s.is_empty()&&s.len()<=1024&&!s.contains([':', '\\','%','?','#'])&&s.split('/').all(|p|!p.is_empty()&&p!="."&&p!=".."&&!p.chars().any(char::is_control))).map(Some).ok_or("Unsupported glTF URI (only safe project-relative paths)".into())}}
pub(super) fn gltf(bytes:&[u8],uuid:&str,glb:bool)->Result<Gltf,String>{
    let (json,bin)=if glb{
        if bytes.get(..4)!=Some(b"glTF")||u32le(bytes,4)?!=2||u32le(bytes,8)? as usize!=bytes.len(){return Err("Invalid GLB 2 container".into())}
        let n=u32le(bytes,12)? as usize;if n%4!=0||bytes.get(16..20)!=Some(b"JSON"){return Err("Invalid GLB JSON chunk".into())}
        let end=20usize.checked_add(n).ok_or("GLB overflow")?;let json=bytes.get(20..end).ok_or("Truncated GLB JSON")?;
        let bin=if end==bytes.len(){0}else{let n=u32le(bytes,end)? as usize;
            if n%4!=0||bytes.get(end+4..end+8)!=Some(b"BIN\0")||end.checked_add(8).and_then(|p|p.checked_add(n))!=Some(bytes.len()){return Err("Invalid GLB BIN chunk".into())}n as u64};
        (json,bin)
    }else{(bytes,0)};
    let j:J=serde_json::from_slice(json).map_err(|e|e.to_string())?;
    if j["asset"]["version"]!="2.0"{return Err("Expected glTF 2.0".into())}
    let mut uris=BTreeMap::new();let mut sizes=Vec::new();
    for (i,b) in arr(&j,"buffers")?.iter().enumerate(){let len=number(b,"byteLength")?;if len==0||len>16*1024*1024{return Err("Invalid glTF buffer size".into())}
        if let Some(u)=uri(b)?{uris.entry(u.to_owned()).and_modify(|old:&mut u64|*old=(*old).max(len)).or_insert(len);}
        else if !glb||i!=0||bin<len||bin-len>3{return Err("Missing GLB buffer payload".into())}sizes.push(len);
    }
    let views=arr(&j,"bufferViews")?;
    for v in views{let buf=number(v,"buffer")?;let length=number(v,"byteLength")?;
        let offset=v.get("byteOffset").map(|n|n.as_u64().ok_or("Invalid buffer offset")).transpose()?.unwrap_or(0);
        let size=*sizes.get(usize::try_from(buf).map_err(|_|"Invalid buffer index")?).ok_or("Unknown buffer index")?;
        if length==0||offset.checked_add(length).is_none_or(|end|end>size){return Err("glTF bufferView outside buffer".into())}}
    let accessors=arr(&j,"accessors")?;for a in accessors{
        if let Some(v)=a.get("bufferView"){if v.as_u64().is_none_or(|n|n>=views.len() as u64){return Err("Invalid accessor bufferView".into())}}
        if number(a,"count")?==0{return Err("Invalid accessor count".into())}
    }
    for image in arr(&j,"images")?{if let Some(u)=uri(image)?{uris.entry(u.into()).or_insert(1);}else if image["bufferView"].as_u64().is_none_or(|n|n>=views.len() as u64){return Err("Invalid glTF image source".into())}}
    // Check the local graph's common indexed references; this catalog does
    // not decode accessors, interpolate channels or instantiate scenes.
    let nodes=arr(&j,"nodes")?;let meshes=arr(&j,"meshes")?;let materials=arr(&j,"materials")?;
    let textures=arr(&j,"textures")?;let images=arr(&j,"images")?;let skins=arr(&j,"skins")?;
    let idx=|v:&J,len:usize|v.as_u64().is_some_and(|i|i<len as u64);
    for mesh in meshes{
        let primitives=mesh["primitives"].as_array().filter(|a|!a.is_empty()&&a.len()<=128).ok_or("Invalid mesh primitives")?;
        for p in primitives{
            let attributes=p["attributes"].as_object().filter(|a|a.contains_key("POSITION")).ok_or("Missing mesh POSITION")?;
            if attributes.values().any(|v|!idx(v,accessors.len()))||p.get("indices").is_some_and(|v|!idx(v,accessors.len()))||p.get("material").is_some_and(|v|!idx(v,materials.len())){return Err("Invalid glTF primitive reference".into())}
        }
    }
    for n in nodes{
        if n.get("mesh").is_some_and(|v|!idx(v,meshes.len()))||n.get("skin").is_some_and(|v|!idx(v,skins.len())){return Err("Invalid glTF node resource".into())}
        if let Some(children)=n.get("children"){if children.as_array().is_none_or(|a|a.iter().any(|v|!idx(v,nodes.len()))){return Err("Invalid glTF node children".into())}}
    }
    for scene in arr(&j,"scenes")?{if let Some(refs)=scene.get("nodes"){if refs.as_array().is_none_or(|a|a.iter().any(|v|!idx(v,nodes.len()))){return Err("Invalid glTF scene nodes".into())}}}
    for t in textures{if t.get("source").is_some_and(|v|!idx(v,images.len())){return Err("Invalid glTF texture image".into())}}
    for animation in arr(&j,"animations")?{
        let samplers=arr(animation,"samplers")?;let channels=arr(animation,"channels")?;
        if samplers.is_empty()||channels.is_empty(){return Err("Animation must have samplers and channels".into())}
        for s in samplers{if !idx(&s["input"],accessors.len())||!idx(&s["output"],accessors.len()){return Err("Invalid animation sampler".into())}}
        for c in channels{if !idx(&c["sampler"],samplers.len())||!idx(&c["target"]["node"],nodes.len())||!matches!(c["target"]["path"].as_str(),Some("translation"|"rotation"|"scale"|"weights")){return Err("Invalid animation channel".into())}}
    }
    let mut c=cat("gltf",vec![format!("glTF 2.0 · {} buffers · {} accessors",sizes.len(),accessors.len()),"Structural subasset catalog, not geometry or animation playback".into()]);
    for (field,kind) in [("scenes","scene"),("nodes","node"),("meshes","mesh"),("materials","material"),("textures","texture"),("images","image"),("skins","skin"),("animations","animation")]{
        for (i,item) in arr(&j,field)?.iter().enumerate(){let fallback=format!("{kind} {i}");let name=item["name"].as_str().unwrap_or(&fallback);c.add(uuid,&format!("{field}/{i}"),kind,name)?;}
    }
    Ok(Gltf{catalog:c,uris})
}

/// Native Cocos 3.x AnimationClip header and track descriptors only. The
/// actual Engine owns curve evaluation. Reject external object references
/// rather than fabricate a dependency mapping from native UUIDs.
pub(super) fn animation(bytes:&[u8],uuid:&str)->Result<ImportCatalog,String>{
    let json:J=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    fn has_external(v:&J)->bool{match v{
        J::Object(o)=>o.contains_key("__uuid__")||o.values().any(has_external),
        J::Array(a)=>a.iter().any(has_external),_=>false}}
    if has_external(&json){return Err("Animation asset references require native dependency conversion (unsupported)".into())}
    let array=json.as_array();
    let clip=if let Some(items)=array{
        if items.len()>4096{return Err("Animation object table too large".into())}
        let mut clips=items.iter().filter(|v|v["__type__"]=="cc.AnimationClip");let c=clips.next().ok_or("Missing cc.AnimationClip")?;
        if clips.next().is_some(){return Err("Multiple AnimationClips in source".into())}c
    }else{&json};
    if clip["__type__"]!="cc.AnimationClip"{return Err("Expected cc.AnimationClip".into())}
    let duration=clip["_duration"].as_f64().filter(|n|n.is_finite()&&(0.0..=86400.).contains(n)).ok_or("Invalid AnimationClip duration")?;
    let sample=clip.get("sample").map(|s|s.as_f64().filter(|n|n.is_finite()&&(1.0..=1000.).contains(n)).ok_or("Invalid sample rate")).transpose()?.unwrap_or(60.);
    let tracks=clip.get("_tracks").map(|a|a.as_array().filter(|v|v.len()<=127).ok_or("Invalid animation tracks")).transpose()?;
    let mut catalog=cat("animation",vec![format!("{duration:.3} seconds · {sample:.1} samples/s"),format!("{} tracks",tracks.map_or(0,Vec::len)),"Track descriptors only; no curve playback".into()]);
    catalog.add(uuid,"clip","animation-clip",clip["_name"].as_str().unwrap_or("Animation clip"))?;
    if let Some(tracks)=tracks{for (i,t) in tracks.iter().enumerate(){
        let track=if let Some(index)=t.get("__id__"){let idx=index.as_u64().and_then(|n|usize::try_from(n).ok()).ok_or("Invalid track object index")?;
            array.and_then(|a|a.get(idx)).ok_or("Animation track object missing")?
        }else{t};
        let kind=track["__type__"].as_str().filter(|t|!t.is_empty()&&*t!="cc.AnimationClip").ok_or("Missing animation track type")?;
        catalog.add(uuid,&format!("track/{i}"),"animation-track",&format!("{kind} {}",i+1))?;
    }}Ok(catalog)
}

pub(super) fn reusable_animation(bytes:&[u8],uuid:&str)->Result<ImportCatalog,String>{
    let text=std::str::from_utf8(bytes).map_err(|_|"Invalid UTF-8 animation asset")?;
    let clip=crate::domain::animation_asset::ClipAsset::parse(text)?;
    let mut catalog=cat("animation-clip",vec![format!("{:.3}s · {} tracks · {} explicit slots",clip.clip.duration,clip.clip.tracks.len(),clip.slots.len()),"Detached reusable clip; explicit retarget required".into()]);
    catalog.add(uuid,"clip","animation-clip",&clip.clip.name)?;
    // Only one slot per source node; leave catalog capacity for clip descriptor.
    for (id,label) in clip.slots.iter().take(127){catalog.add(uuid,&format!("slot/{}",id.0),"animation-target",label)?;}
    Ok(catalog)
}
