//! AB5 detached, saved archive build intent and actual output receipt.
use crate::{domain::content_addressables::planner::{self,Request,Mode,Scope},application::{build::BuildMode,export_presets::Preset}};
use serde::{Serialize,Deserialize};
use std::{collections::{BTreeMap,BTreeSet},path::PathBuf};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="kebab-case")]
pub enum Action{Content,Player,UpdatePrevious}
impl Action{pub fn cli(self)->&'static str{match self{Self::Content=>"content",Self::Player=>"player",Self::UpdatePrevious=>"update-previous"}}pub fn kind(self)->&'static str{if self==Self::Content{"content"}else{"player"}}}
#[derive(Clone,Debug)]
pub struct Intent{pub action:Action,pub saved_revision:String,pub request:Request,pub previous_pin:Option<String>}
fn sha(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))}
impl Intent{
    pub fn validate(&self,preset:&Preset)->Result<(),String>{
        let p=self.request.config.profiles.iter().find(|p|p.id==self.request.profile_id).ok_or("AB5 profile missing")?;
        if !sha(&self.saved_revision)||self.request.version!=1||self.request.config.selected!=self.request.profile_id||planner::digest(&self.request.inventory)?!=self.request.source_fingerprint{return Err("AB5 saved request identity mismatch".into())}
        self.request.config.validate(&self.request.inventory.bundles.iter().map(|b|b.id.clone()).collect())?;
        if p.mode!=if preset.mode==BuildMode::Release{Mode::Release}else{Mode::Debug}{return Err("AB5 Addressables profile mode must match saved export preset".into())}
        if p.policies.iter().any(|p|p.scope==Scope::Remote){return Err("AB5 local player only; remote patch/delivery is AB6".into())}
        if preset.size.full_baseline||preset.size.compare_to.is_some(){return Err("AB5 use a normal clipped preset, not a FC6 baseline/comparison preset".into())}
        if (self.action==Action::UpdatePrevious)!=self.previous_pin.is_some()||self.previous_pin.as_ref().is_some_and(|s|!sha(s)){return Err("AB5 Update Previous requires exact previous player report pin".into())}
        if !self.request.inventory.issues.is_empty(){return Err("AB5 resolve saved dependency audit findings".into())}
        Ok(())
    }
    pub fn selected_packs(&self)->Result<BTreeSet<String>,String>{
        let p=self.request.config.profiles.iter().find(|p|p.id==self.request.profile_id).ok_or("AB5 profile missing")?;
        let bundles:BTreeMap<_,_>=self.request.inventory.bundles.iter().map(|b|(&b.id,b)).collect();
        let assets:BTreeMap<_,_>=self.request.inventory.assets.iter().map(|a|(&a.uuid,a)).collect();
        let mut selected:BTreeSet<String>=if p.selected_bundles.is_empty(){bundles.keys().map(|id|(*id).clone()).collect()}else{p.selected_bundles.iter().cloned().collect()};
        selected.insert("main".into());for e in &self.request.config.entries{if e.address.is_some()||!e.labels.is_empty(){selected.insert(assets.get(&e.uuid).ok_or("AB5 stale addressable entry")?.bundle.clone());}}
        loop{let old=selected.len();for id in selected.clone(){selected.extend(bundles.get(&id).ok_or("AB5 missing selected group")?.dependencies.iter().cloned());}if selected.len()==old{break}if selected.len()>65{return Err("AB5 group quota".into())}}
        Ok(selected)
    }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct Output{pub root:PathBuf,pub report_sha256:String,pub report:serde_json::Value}
impl Output{pub fn player(&self)->bool{self.report["kind"]=="player"}}
