//! AB3 host/browser delivery policy DTO; no player switch until AB4/AB5.
use serde::{Deserialize,Serialize};
use super::{check,Result};
const MIB:u64=1024*1024;
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="kebab-case")]
pub enum DeliveryMode{FullFile,Range}
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct NetworkPolicy{
    pub version:u32,pub mode:DeliveryMode,pub memory_bytes:u64,pub persistent_bytes:u64,
    pub timeout_ms:u32,pub attempts:u8,pub backoff_ms:u32,pub max_concurrent:u8,pub max_in_flight_bytes:u64,
}
impl Default for NetworkPolicy{
    fn default()->Self{Self{version:1,mode:DeliveryMode::FullFile,memory_bytes:64*MIB,persistent_bytes:256*MIB,timeout_ms:15_000,attempts:3,backoff_ms:250,max_concurrent:4,max_in_flight_bytes:256*MIB}}
}
impl NetworkPolicy{
    pub fn validate(&self)->Result<()>{
        check(self.version==1&&self.memory_bytes<=256*MIB&&self.persistent_bytes<=256*MIB&&(50..=120_000).contains(&self.timeout_ms)&&(1..=5).contains(&self.attempts)&&self.backoff_ms<=10_000&&(1..=8).contains(&self.max_concurrent)&&(MIB..=256*MIB).contains(&self.max_in_flight_bytes),"AB3 network policy bounds")
    }
    pub fn decode(bytes:&[u8])->Result<Self>{
        check(bytes.len()<=4096,"AB3 policy quota")?;
        let p:Self=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;p.validate()?;Ok(p)
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn ab3_shared_network_policy(){
        let g:serde_json::Value=serde_json::from_str(include_str!("../../../tests/fixtures/ab3/ab3-policy.json")).unwrap();
        for c in g["cases"].as_array().unwrap(){
            let r=NetworkPolicy::decode(&serde_json::to_vec(&c["policy"]).unwrap());
            assert_eq!(r.is_ok(),c["accept"].as_bool().unwrap(),"{}",c["name"]);
            if c["name"]=="default"{assert_eq!(r.unwrap(),NetworkPolicy::default());}
        }
    }
}
