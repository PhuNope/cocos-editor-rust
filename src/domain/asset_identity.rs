//! Project metadata authoring surface. Runtime asset IDs remain plain strings.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct IdentityRow {
    pub url:String,
    pub uuid:String,
    pub is_dir:bool,
    pub status:IdentityStatus,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum IdentityStatus { Tracked,Legacy,Missing,Collision }
#[derive(Clone,Debug,Default)]
pub struct IdentityReport {
    pub migrated:bool,
    pub rows:Vec<IdentityRow>,
}
