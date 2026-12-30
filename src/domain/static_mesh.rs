//! The bounded indexed triangle geometry used by Camera V2 and native
//! layout. No filesystem, UI, material or runtime handle dependencies.
use serde::Deserialize;
use super::{Affine2, Vec2, Vec3};

pub(crate) const MESH_LIMIT: u64 = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StaticMesh {
    pub(crate) positions: Vec<f32>,
    pub(crate) indices: Vec<u16>,
    pub(crate) colors: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshBounds {
    pub min: Vec2,
    pub max: Vec2,
}

impl MeshBounds {
    pub(crate) fn translated(self, position: Vec3) -> Result<Self, String> {
        let result=Self {
            min: Vec2::new(self.min.x+position.x,self.min.y+position.y),
            max: Vec2::new(self.max.x+position.x,self.max.y+position.y),
        };
        if [result.min.x,result.min.y,result.max.x,result.max.y].into_iter().all(finite_f32) {
            Ok(result)
        } else { Err("World mesh bounds exceed finite Float32 range".into()) }
    }
}

fn finite_f32(value: f64) -> bool { value.is_finite() && (value as f32).is_finite() }

impl StaticMesh {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MESH_LIMIT { return Err("Triangle mesh exceeds byte limit".into()); }
        let mesh: Self = serde_json::from_slice(bytes).map_err(|e| format!("Invalid triangle mesh: {e}"))?;
        let count = mesh.positions.len();
        if !(9..=4096*3).contains(&count) || count%3!=0 || mesh.colors.len()!=count
            || mesh.positions.iter().any(|p| !p.is_finite() || p.abs()>10000.)
            || !(3..=8192*3).contains(&mesh.indices.len()) || mesh.indices.len()%3!=0
            || mesh.indices.iter().any(|&i| usize::from(i)>=count/3)
        {
            return Err("Invalid triangle mesh bounds, colors or indices".into());
        }
        Ok(mesh)
    }

    /// Exact extrema of referenced vertices after XY scale and Z rotation,
    /// relative to the pivot. No unreferenced vertices or fake box corners.
    pub(crate) fn xy_bounds(&self, scale: Vec3, rotation: Vec3) -> Result<MeshBounds,String> {
        if rotation.x != 0. || rotation.y != 0.
            || ![scale.x,scale.y,scale.z,rotation.z].into_iter().all(finite_f32)
            || scale.x == 0. || scale.y == 0.
        {
            return Err("Mesh bounds require nonzero XY scale and Z-only rotation".into());
        }
        let transform=Affine2::from_trs(Vec2::new(0.,0.),rotation.z%360.,Vec2::new(scale.x,scale.y));
        let mut min=Vec2::new(f64::INFINITY,f64::INFINITY);
        let mut max=Vec2::new(f64::NEG_INFINITY,f64::NEG_INFINITY);
        for &idx in &self.indices {
            let i=usize::from(idx)*3;
            let v=transform.apply(Vec2::new(f64::from(self.positions[i]),f64::from(self.positions[i+1])));
            if !finite_f32(v.x)||!finite_f32(v.y) { return Err("Transformed mesh bounds exceed finite Float32 range".into()); }
            min.x=min.x.min(v.x);min.y=min.y.min(v.y);
            max.x=max.x.max(v.x);max.y=max.y.max(v.y);
        }
        Ok(MeshBounds {min,max})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_use_only_indexed_vertices_and_affine_trs() {
        let raw=br#"{"positions":[0,0,0,2,0,0,0,3,0,999,999,0],"indices":[0,1,2],"colors":[1,2,3,1,2,3,1,2,3,1,2,3]}"#;
        let mesh=StaticMesh::parse(raw).unwrap();
        let bound=mesh.xy_bounds(Vec3::new(-2.,3.,1.),Vec3::new(0.,0.,90.)).unwrap();
        assert!((bound.min.x+9.).abs()<1e-10 && (bound.min.y+4.).abs()<1e-10);
        assert!(bound.max.x.abs()<1e-10 && bound.max.y.abs()<1e-10);
        assert!(mesh.xy_bounds(Vec3::ONE,Vec3::new(1.,0.,0.)).is_err());
        assert!(mesh.xy_bounds(Vec3::new(0.,1.,1.),Vec3::ZERO).is_err());
        assert!(StaticMesh::parse(br#"{"positions":[0,0,0,1,0,0,0,1,0],"indices":[0,1,3],"colors":[1,2,3,1,2,3,1,2,3]}"#).is_err());
    }
}
