//! Pixel oracle for the authored crystal fixture. The imported mesh colors
//! and material tints identify owners, not arbitrary non-clear pixels.

// Distinguish the two authored crystal materials using their flat triangle
// colors, excluding colors that could belong to either material. This does
// not label arbitrary foreground or a letterbox row as mesh geometry.
fn palettes() -> [Vec<[u8;3]>;2] {
    let mesh: serde_json::Value=serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/crystal.mesh"))).unwrap();
    let colors=mesh["colors"].as_array().unwrap();
    let jade=colors.chunks_exact(3).map(|c|[c[0].as_u64().unwrap() as u8,c[1].as_u64().unwrap() as u8,c[2].as_u64().unwrap() as u8]).collect::<Vec<_>>();
    let blue=jade.iter().map(|c|[c[0],((u16::from(c[1])*128+127)/255) as u8,c[2]]).collect::<Vec<_>>();
    let separated=|a:&[[u8;3]],b:&[[u8;3]]| a.iter().copied().filter(|c| !b.iter().any(|d| c.iter().zip(d).all(|(x,y)|x.abs_diff(*y)<=10))).collect();
    [separated(&blue,&jade),separated(&jade,&blue)]
}

#[derive(Debug,PartialEq)]
pub(super) struct PixelBounds {pub min_x:usize,pub max_x:usize,pub min_y:usize,pub max_y:usize}
pub(super) fn crystal_bounds(size:[usize;2], rgba:&[u8], owners:&[(bool,usize,usize)]) -> Result<Vec<PixelBounds>,String> {
    let [w,h]=size;
    if w==0 || h==0 || rgba.len()!=w*h*4 {return Err("Invalid crystal frame".into());}
    let colors=palettes();
    let mut result=Vec::new();
    for &(blue,start,end) in owners {
        if start>=end || end>w {return Err("Invalid owner region".into());}
        let mut min=w;
        let mut max=0;
        let mut min_y=h;
        let mut max_y=0;
        let mut count=0;
        for (i,p) in rgba.chunks_exact(4).enumerate() {
            let x=i%w;
            if x>=start && x<end && colors[if blue {0} else {1}].iter().any(|c|c.iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5)) {
                min=min.min(x);max=max.max(x);min_y=min_y.min(i/w);max_y=max_y.max(i/w);count+=1;
            }
        }
        if count<=40 {return Err(format!("Missing crystal silhouette: blue={blue}, region={start}..{end}, pixels={count}"));}
        result.push(PixelBounds {min_x:min,max_x:max,min_y,max_y});
    }
    Ok(result)
}

/// The projection is measured at the render Camera, independent of mesh
/// color pixels. Convert Camera window coordinates (bottom-up) through
/// the CSS canvas rect and exact crop into top-down PNG pixel cells.
#[derive(Debug,serde::Deserialize)]
pub(super) struct Projection {
    source:String, output:[usize;2], rect:[f64;4], clip:[f64;4],
    camera:[f64;2], buffer:[f64;2], drawing:[f64;2],
    points:[[f64;2];3],
}
impl Projection {
    pub(super) fn parse(value:&serde_json::Value,size:[usize;2])->Result<Self,String> {
        let p:Self=serde_json::from_value(value.clone()).map_err(|e|e.to_string())?;
        if !matches!(p.source.as_str(),"cdp"|"readback") || p.output!=size
            || !p.rect.iter().chain(&p.clip).chain(&p.camera).chain(&p.buffer).chain(&p.drawing).chain(p.points.iter().flatten()).all(|x|x.is_finite())
            || p.rect[2..].iter().chain(&p.clip[2..]).chain(&p.camera).chain(&p.buffer).chain(&p.drawing).any(|x|*x<=0.)
            || p.clip[0]<p.rect[0]-1e-6 || p.clip[1]<p.rect[1]-1e-6
            || p.clip[0]+p.clip[2]>p.rect[0]+p.rect[2]+1e-6 || p.clip[1]+p.clip[3]>p.rect[1]+p.rect[3]+1e-6 {
            return Err("Invalid measured Camera crop".into());
        }
        let origin=p.project(0.,0.);
        let x=p.project(1.,0.);
        let y=p.project(0.,1.);
        if !(x.0>origin.0 && y.1<origin.1 && (x.1-origin.1).abs()<1e-3 && (y.0-origin.0).abs()<1e-3) {
            return Err("Fixture Camera not an axis-aligned XY projection".into());
        }
        Ok(p)
    }
    pub(super) fn project(&self,x:f64,y:f64)->(f64,f64) {
        let coordinate=|i:usize|self.points[0][i]+x*(self.points[1][i]-self.points[0][i])+y*(self.points[2][i]-self.points[0][i]);
        let css_x=self.rect[0]+coordinate(0)*self.rect[2]/self.camera[0];
        let css_y=self.rect[1]+(1.-coordinate(1)/self.camera[1])*self.rect[3];
        ((css_x-self.clip[0])*self.output[0] as f64/self.clip[2],(css_y-self.clip[1])*self.output[1] as f64/self.clip[3])
    }
}

pub(super) fn verify_gap(left_max:usize,right_min:usize,expected:f64,tolerance:f64)->bool {
    right_min.checked_sub(left_max+1).is_some_and(|gap|(gap as f64-expected).abs()<=tolerance)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn synthetic(left_end: usize, right_start: usize) -> Vec<u8> {
        let (w,h)=(120,60);
        let mut rgba=[14,26,46,255].repeat(w*h);
        for y in 12..45 {
            for x in 12..=left_end { rgba[(y*w+x)*4..(y*w+x+1)*4].copy_from_slice(&[54,113,182,255]); }
            for x in right_start..90 { rgba[(y*w+x)*4..(y*w+x+1)*4].copy_from_slice(&[54,226,182,255]); }
        }
        // A foreign non-clear strip across the entire image would make
        // the old split/non-background oracle report zero gap.
        for x in 0..w { rgba[x*4..x*4+4].copy_from_slice(&[0,0,0,255]); }
        rgba
    }
    #[test]
    fn gap_oracle_ignores_non_mesh_pixels_and_rejects_overlap_or_wrong_distance() {
        let rgba=synthetic(40,46);
        let bounds=crystal_bounds([120,60],&rgba,&[(true,0,60),(false,0,120)]).unwrap();
        let edges=bounds.iter().map(|b|(b.min_x,b.max_x)).collect::<Vec<_>>();
        assert_eq!(edges,vec![(12,40),(46,89)]);
        assert!(verify_gap(edges[0].1,edges[1].0,5.,0.));
        assert!(!verify_gap(edges[0].1,edges[1].0,10.,0.));
        assert!(!verify_gap(45,43,5.,0.));
        assert!(crystal_bounds([120,60],&[14,26,46,255].repeat(120*60),&[(true,0,60)]).is_err());
    }

    #[test]
    fn bounds_y_rejects_unequal_mesh_tips_even_with_foreign_bottom_strip() {
        let mut rgba=synthetic(40,46);
        for x in 0..120 {rgba[(59*120+x)*4..(59*120+x+1)*4].copy_from_slice(&[252,252,252,255]);}
        let bounds=crystal_bounds([120,60],&rgba,&[(true,0,120),(false,0,120)]).unwrap();
        assert_eq!(bounds[0].max_y,bounds[1].max_y);
        for y in 39..45 {for x in 46..90 {rgba[(y*120+x)*4..(y*120+x+1)*4].copy_from_slice(&[14,26,46,255]);}}
        let bounds=crystal_bounds([120,60],&rgba,&[(true,0,120),(false,0,120)]).unwrap();
        assert_eq!(bounds[0].max_y-bounds[1].max_y,6);
        assert!(bounds[0].max_y.abs_diff(bounds[1].max_y)>3);
    }

    #[test]
    fn projection_maps_offset_canvas_and_scaled_crop_without_pixel_fitting() {
        let metric=serde_json::json!({"source":"readback","output":[640,350],"rect":[-40,10,800,450],"clip":[0,10,640,350],
            "camera":[1600,900],"buffer":[1600,900],"drawing":[1600,900],"points":[[800,450],[845,450],[800,495]]});
        let p=Projection::parse(&metric,[640,350]).unwrap();
        assert_eq!(p.project(0.,0.),(360.,225.));
        let (x,y)=p.project(1.,1.);
        assert!((x-382.5).abs()<1e-9 && (y-202.5).abs()<1e-9);
        assert!(Projection::parse(&metric,[640,360]).is_err());
    }
}
