//! Pixel-only assertion for the opt-in Camera Pilot.

pub(super) fn ship_center([width, height]: [usize; 2], rgba: &[u8], background: &[u8]) -> Option<(f32, f32)> {
    assert!(width > 0 && height > 0 && rgba.len() == width * height * 4);
    assert_eq!(rgba.len(), background.len(), "Pilot baseline size changed");
    let (mut count, mut x, mut y) = (0usize, 0usize, 0usize);
    for (index, (p, before)) in rgba.chunks_exact(4).zip(background.chunks_exact(4)).enumerate() {
        if p != before && p[0] > 215 && (85..=180).contains(&p[1]) && p[2] < 95 && p[3] == 255 {
            count += 1;
            x += index % width;
            y += index / width;
        }
    }
    (count >= 10).then(|| (x as f32 / (width * count) as f32, y as f32 / (height * count) as f32))
}

#[test]
fn static_coral_is_not_pilot_and_does_not_pull_the_centroid() {
    let size = [40, 20];
    let mut background = [36, 66, 149, 255].repeat(size[0] * size[1]);
    let paint = |rgba: &mut [u8], at: [usize; 2], color: [u8; 4]| {
        for row in at[1]..at[1]+4 {
            for col in at[0]..at[0]+4 {
                let index = (row * size[0] + col) * 4;
                rgba[index..index + 4].copy_from_slice(&color);
            }
        }
    };
    // Authored Coral is within the same broad orange range as Pilot.
    paint(&mut background, [26, 5], [255, 90, 78, 255]);
    assert_eq!(ship_center(size, &background, &background), None);

    // Pilot can cover Coral or move over the blue clear. The old position
    // must stop contributing when the frame restores the authored pixels.
    for (origin, expected) in [
        ([26, 5], (0.6875_f32, 0.325_f32)),
        ([8, 11], (0.2375_f32, 0.625_f32)),
    ] {
        let mut live = background.clone();
        paint(&mut live, origin, [245, 125, 56, 255]);
        assert_eq!(ship_center(size, &live, &background), Some(expected));
    }
    assert_eq!(ship_center(size, &background, &background), None);
}
