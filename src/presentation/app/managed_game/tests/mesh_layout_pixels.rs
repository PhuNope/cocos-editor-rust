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

pub(super) fn crystal_edges(size:[usize;2], rgba:&[u8], owners:&[(bool,usize,usize)]) -> Result<Vec<(usize,usize)>,String> {
    let [w,h]=size;
    if w==0 || h==0 || rgba.len()!=w*h*4 {return Err("Invalid crystal frame".into());}
    let colors=palettes();
    let mut result=Vec::new();
    for &(blue,start,end) in owners {
        if start>=end || end>w {return Err("Invalid owner region".into());}
        let mut min=w;
        let mut max=0;
        let mut count=0;
        for (i,p) in rgba.chunks_exact(4).enumerate() {
            let x=i%w;
            if x>=start && x<end && colors[if blue {0} else {1}].iter().any(|c|c.iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5)) {
                min=min.min(x);max=max.max(x);count+=1;
            }
        }
        if count<=40 {return Err(format!("Missing crystal silhouette: blue={blue}, region={start}..{end}, pixels={count}"));}
        result.push((min,max));
    }
    Ok(result)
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
        let edges=crystal_edges([120,60],&rgba,&[(true,0,60),(false,0,120)]).unwrap();
        assert_eq!(edges,vec![(12,40),(46,89)]);
        assert!(verify_gap(edges[0].1,edges[1].0,5.,0.));
        assert!(!verify_gap(edges[0].1,edges[1].0,10.,0.));
        assert!(!verify_gap(45,43,5.,0.));
        assert!(crystal_edges([120,60],&[14,26,46,255].repeat(120*60),&[(true,0,60)]).is_err());
    }
}
