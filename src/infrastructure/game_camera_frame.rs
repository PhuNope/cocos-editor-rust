//! Decode at most one bounded PNG per worker in its private control directory.
use std::{io::Cursor, path::Path};
use crate::application::managed_game_lifecycle::{CameraFrame, GameFailure, GameSessionId};
use super::web_compilation::read_plain;

const MAX_BYTES: u64 = 512 * 1024;
const MAX_SIDE: u32 = 1024;

pub(super) fn read(control: &Path, session: GameSessionId) -> Result<CameraFrame, GameFailure> {
    let bytes = read_plain(&control.join("editor-frame.png"), MAX_BYTES)
        .map_err(|_| GameFailure::Protocol)?;
    decode(&bytes, session)
}

fn decode(bytes: &[u8], session: GameSessionId) -> Result<CameraFrame, GameFailure> {
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| GameFailure::Protocol)?.into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Ok(CameraFrame { session, size, rgba: image.into_raw() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::managed_game_lifecycle::ManagedGameLifecycle;

    #[test]
    fn bounded_camera_png_preserves_pixels_and_rejects_bad_input() {
        let id = ManagedGameLifecycle::default().begin().unwrap();
        let png = |width| {
            let mut output = Cursor::new(Vec::new());
            let image = image::RgbaImage::from_pixel(width, 1, image::Rgba([31, 42, 53, 255]));
            image.write_to(&mut output, image::ImageFormat::Png).unwrap();
            output.into_inner()
        };
        let frame = decode(&png(2), id).unwrap();
        assert_eq!(frame.size, [2, 1]);
        assert_eq!(frame.rgba, [31, 42, 53, 255].repeat(2));
        assert!(decode(&png(MAX_SIDE + 1), id).is_err());
        assert!(decode(b"invalid", id).is_err());
    }
}
