//! AB2 bounded native CCDATA verifier. Does not execute or deserialize gameplay.
use super::{check,parse_header,validate_index,ArchiveIndex,ArchivePin,Catalog,Route,Result,FILE,sha};
use sha2::{Digest,Sha256};
use std::io::{Read,Seek,SeekFrom};

fn read_and_hash<R:Read>(reader:&mut R, bytes:&mut [u8], full:&mut Sha256)->Result<()>{
    reader.read_exact(bytes).map_err(|e|e.to_string())?;
    full.update(&*bytes);
    Ok(())
}

/// Verify the complete archive against a trusted catalog and archive pin.
/// Only the verified index is returned; no payload is exposed on failure.
pub fn verify_archive<R:Read+Seek>(reader:&mut R, route:&Route, pin:&ArchivePin, catalog:&Catalog)->Result<ArchiveIndex>{
    let size=reader.seek(SeekFrom::End(0)).map_err(|e|e.to_string())?;
    check(size==pin.bytes&&size<=FILE&&route.id==pin.id&&sha(&pin.sha256)&&sha(&pin.index_sha256),"AB2 pin/size")?;
    reader.seek(SeekFrom::Start(0)).map_err(|e|e.to_string())?;
    let mut full=Sha256::new();let mut header=[0u8;64];read_and_hash(reader,&mut header,&mut full)?;
    let h=parse_header(&header,size)?;
    let mut raw=vec![0;h.index_length as usize];read_and_hash(reader,&mut raw,&mut full)?;
    check(format!("{:x}",Sha256::digest(&raw))==pin.index_sha256,"AB2 index digest")?;
    let ix=validate_index(&raw,&h)?;
    check(ix.archive_id==route.id&&ix.bundle_ids==route.bundle_ids,"AB2 archive membership")?;
    check(if catalog.packing_mode=="pack-all"{ix.catalog.as_ref()==Some(catalog)}else{ix.catalog.is_none()},"AB2 embedded catalog")?;
    let mut at=64+h.index_length;let mut chunk=vec![0u8;64*1024];let mut pad=[0u8;16];
    for o in &ix.objects{
        let n=(o.offset-at) as usize;
        check(n<16,"AB2 padding bounds")?;
        read_and_hash(reader,&mut pad[..n],&mut full)?;
        check(pad[..n].iter().all(|&x|x==0),"AB2 nonzero padding")?;
        at=o.offset;let mut remaining=o.encoded_length;let mut object=Sha256::new();
        while remaining>0{
            let n=remaining.min(chunk.len() as u64) as usize;
            read_and_hash(reader,&mut chunk[..n],&mut full)?;
            object.update(&chunk[..n]);remaining-=n as u64;at+=n as u64;
        }
        check(format!("{:x}",object.finalize())==o.id,"AB2 object digest")?;
    }
    check(at==h.file_length&&format!("{:x}",full.finalize())==pin.sha256&&reader.seek(SeekFrom::End(0)).map_err(|e|e.to_string())?==size,"AB2 full digest/length")?;
    Ok(ix)
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::io::Cursor;
    fn hex(s:&str)->Vec<u8>{s.as_bytes().chunks_exact(2).map(|b|u8::from_str_radix(std::str::from_utf8(b).unwrap(),16).unwrap()).collect()}
    #[test]
    fn ab2_shared_physical_golden(){
        let g:serde_json::Value=serde_json::from_str(include_str!("../../../tests/fixtures/ab2/ab2-golden.json")).unwrap();
        let c=super::super::validate_catalog(g["catalog"].as_str().unwrap().as_bytes()).unwrap();
        let route=&c.archives[0];
        let mut total=0;
        for row in g["cases"].as_array().unwrap(){
            let pin:ArchivePin=serde_json::from_value(row["pin"].clone()).unwrap();
            let mut reader=Cursor::new(hex(row["hex"].as_str().unwrap()));
            let result=verify_archive(&mut reader,route,&pin,&c);
            assert_eq!(result.is_ok(),row["accept"].as_bool().unwrap(),"{} {result:?}",row["name"]);
            total+=1;
        }
        assert!(total>=7);
    }
}
