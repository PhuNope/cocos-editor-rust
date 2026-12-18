//! In-memory color oracle for the authored Aurora Outside / Prism Inside scene.

pub(super) fn verify_material_stack(width: usize, rgba: &[u8]) -> Result<(), String> {
    if width == 0 || !rgba.len().is_multiple_of(4) || !(rgba.len() / 4).is_multiple_of(width) {
        return Err("Invalid Game View RGBA dimensions".into());
    }
    let colors = [[255u8, 75, 158], [242, 231, 65], [48, 235, 152]];
    let mut hits = [(0usize, 0usize, 0usize); 3];
    for (i, pixel) in rgba.chunks_exact(4).enumerate() {
        if pixel[3] >= 250
            && let Some(color) = colors.iter().position(|c| c.iter().zip(pixel)
                .all(|(a, b)| a.abs_diff(*b) <= 5))
        {
            hits[color].0 += 1;
            hits[color].1 += i % width;
            hits[color].2 += i / width;
        }
    }
    if hits.iter().any(|&(count, _, _)| count <= 20) {
        return Err(format!("Missing Aurora or Prism pixels: {hits:?}"));
    }
    let [(rose_x, _), (yellow_x, yellow_y), (mint_x, mint_y)] =
        hits.map(|(count, x, y)| (x / count, y / count));
    if rose_x >= yellow_x.min(mint_x) || yellow_y >= mint_y {
        return Err(format!("Unexpected stencil split or Prism Pass 1 orientation: {hits:?}"));
    }
    Ok(())
}

#[test]
fn material_stack_oracle_rejects_missing_swapped_and_inverted_passes() {
    let mut rgba = vec![0u8; 24 * 16 * 4];
    let paint = |rgba: &mut [u8], x: usize, y: usize, color: [u8; 3]| {
        for dy in 0..5 {
            for dx in 0..5 {
                let i = ((y + dy) * 24 + x + dx) * 4;
                rgba[i..i + 3].copy_from_slice(&color);
                rgba[i + 3] = 255;
            }
        }
    };
    let rose = [255, 75, 158];
    let yellow = [242, 231, 65];
    let mint = [48, 235, 152];
    paint(&mut rgba, 3, 5, rose);
    paint(&mut rgba, 16, 1, yellow);
    paint(&mut rgba, 16, 10, mint);
    assert_eq!(verify_material_stack(24, &rgba), Ok(()));
    let mut bad = rgba.clone();
    paint(&mut bad, 3, 5, [0; 3]);
    assert!(verify_material_stack(24, &bad).is_err());
    let mut bad = rgba.clone();
    paint(&mut bad, 3, 5, [0; 3]);
    paint(&mut bad, 19, 5, rose);
    assert!(verify_material_stack(24, &bad).is_err());
    paint(&mut rgba, 16, 1, mint);
    paint(&mut rgba, 16, 10, yellow);
    assert!(verify_material_stack(24, &rgba).is_err());
}
