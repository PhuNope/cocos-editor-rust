//! FC2 ports: explicit saved draft and trusted Engine advisory planner.
use crate::domain::feature_profiles::{Catalog,Profile,Profiles,ProfilesDocument,Snapshot};
use std::{path::Path,sync::Arc};
pub trait FeatureProfilesHost:Send+Sync {
    fn catalog(&self)->Result<Catalog,String>;
    fn load(&self,root:&Path)->Result<ProfilesDocument,String>;
    fn save(&self,root:&Path,original:&ProfilesDocument,draft:&Profiles,catalog:&Catalog)->Result<ProfilesDocument,String>;
    fn evaluate(&self,root:&Path,profile:&Profile,catalog:&Catalog,expected:Option<&str>)->Result<Snapshot,String>;
}
pub type HostPort=Arc<dyn FeatureProfilesHost>;
