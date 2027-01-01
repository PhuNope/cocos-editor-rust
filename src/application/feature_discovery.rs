//! An explicit host operation. The project cannot choose executable tools.
use crate::domain::feature_discovery::Snapshot;
use std::{path::Path,sync::Arc};
pub trait FeatureDiscovery:Send+Sync {
    fn scan(&self,root:&Path,target:&str)->Result<Snapshot,String>;
}
pub type HostPort=Arc<dyn FeatureDiscovery>;
