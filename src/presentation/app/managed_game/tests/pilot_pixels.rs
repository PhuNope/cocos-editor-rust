//! Pixel-only assertion for the opt-in Camera Pilot.

// camera-pilot.mjs paints an opaque teal cockpit at the hull's center.
const COCKPIT: [u8; 4] = [53, 227, 204, 255];

pub(super) fn ship_center([width, height]: [usize; 2], rgba: &[u8], background: &[u8]) -> Option<(f32, f32)> {
    assert!(width > 0 && height > 0 && rgba.len() == width * height * 4);
    assert_eq!(rgba.len(), background.len(), "Pilot baseline size changed");
    let (mut count, mut x, mut y) = (0usize, 0usize, 0usize);
    for (index, (p, before)) in rgba.chunks_exact(4).zip(background.chunks_exact(4)).enumerate() {
        if p != before && p == COCKPIT {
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
    // Authored Coral resembles the orange hull, but not the cockpit.
    paint(&mut background, [26, 5], [255, 90, 78, 255]);
    assert_eq!(ship_center(size, &background, &background), None);

    // Pilot can cover Coral or move over the blue clear. The old position
    // must stop contributing when the frame restores the authored pixels.
    for (origin, expected) in [
        ([26, 5], (0.6875_f32, 0.325_f32)),
        ([8, 11], (0.2375_f32, 0.625_f32)),
    ] {
        let mut live = background.clone();
        paint(&mut live, origin, COCKPIT);
        assert_eq!(ship_center(size, &live, &background), Some(expected));
    }
    assert_eq!(ship_center(size, &background, &background), None);
}

#[test]
fn changed_coral_still_cannot_pull_the_pilot_cockpit_center() {
    let size = [80, 40];
    let mut background = [36, 66, 149, 255].repeat(size[0] * size[1]);
    let set = |rgba: &mut [u8], x, y, color: [u8; 4]| {
        let offset: usize = (y * size[0] + x) * 4;
        rgba[offset..offset + 4].copy_from_slice(&color);
    };
    for y in 12..28 {
        for x in 40..60 {
            set(&mut background, x, y, [255, 90, 78, 255]);
        }
    }
    let mut live = background.clone();
    // Even changed red/orange coverage must not be treated as Pilot.
    for y in 12..28 {
        set(&mut live, 40, y, [248, 91, 79, 255]);
    }
    assert_eq!(ship_center(size, &live, &background), None);
    for y in 18..22 {
        for x in 18..22 {
            set(&mut live, x, y, [53, 227, 204, 255]);
        }
    }
    assert_eq!(ship_center(size, &live, &background), Some((0.24375, 0.4875)));
}
