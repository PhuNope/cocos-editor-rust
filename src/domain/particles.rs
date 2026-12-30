//! Bounded unlit CPU Sprite emitter recipe. Color and size are linear curves.
use serde::{Serialize,Deserialize};
use super::Color;
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emitter{
    pub seed:u32,pub capacity:u16,pub rate:f64,pub burst:u16,pub lifetime:f64,pub looped:bool,
    pub radius:f64,pub direction:f64,pub spread:f64,pub speed_min:f64,pub speed_max:f64,pub gravity:f64,
    pub size_start:f64,pub size_end:f64,pub color_start:Color,pub color_end:Color,
}
impl Default for Emitter{fn default()->Self{Self{seed:1,capacity:64,rate:20.,burst:8,lifetime:2.,looped:true,radius:0.,direction:90.,spread:60.,speed_min:30.,speed_max:80.,gravity:-35.,size_start:15.,size_end:4.,color_start:Color::rgba(255,180,45,255),color_end:Color::rgba(255,70,30,0)}}}
impl Emitter{pub fn validate(&self)->Result<(),String>{
    if !(1..=64).contains(&self.capacity)||self.burst>self.capacity||!(0. ..=120.).contains(&self.rate)||!(0.1..=10.).contains(&self.lifetime)||!(0. ..=500.).contains(&self.radius)||!(-360. ..=360.).contains(&self.direction)||!(0. ..=360.).contains(&self.spread)||!(0. ..=500.).contains(&self.speed_min)||!(self.speed_min..=500.).contains(&self.speed_max)||!(-500. ..=500.).contains(&self.gravity)||!(0.1..=256.).contains(&self.size_start)||!(0. ..=256.).contains(&self.size_end){return Err("Particle recipe outside CPU Sprite budget".into())}Ok(())
}}
