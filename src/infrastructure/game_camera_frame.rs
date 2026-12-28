//! Bounded Camera bootstrap and live frames in the private control directory.
use std::{fs, io::{Cursor, ErrorKind}, path::Path, time::{Duration, Instant}};
use crate::application::managed_game_lifecycle::{CameraFrame, GameFailure, GameSessionId};
use super::web_compilation::read_plain;

const MAX_BYTES: u64 = 512 * 1024;
const MAX_SIDE: u32 = 1024;

pub(super) fn read(control: &Path, session: GameSessionId) -> Result<CameraFrame, GameFailure> {
    let bytes = read_plain(&control.join("editor-frame.png"), MAX_BYTES)
        .map_err(|_| GameFailure::Protocol)?;
    #[allow(unused_mut)]
    let mut frame=decode(&bytes, session)?;
    #[cfg(test)]
    {frame.projection=projection(&control.join("editor-frame.projection.json"),None)?;}
    Ok(frame)
}

#[cfg(test)]
fn projection(path:&Path, packet:Option<u64>)->Result<Option<serde_json::Value>,GameFailure> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind()==ErrorKind::NotFound=>return Ok(None),
        Ok(meta) if meta.is_file()=>{},
        _=>return Err(GameFailure::Protocol),
    }
    let data=read_plain(path,8192).map_err(|_|GameFailure::Protocol)?;
    let value:serde_json::Value=serde_json::from_slice(&data).map_err(|_|GameFailure::Protocol)?;
    if value["packet"].as_u64()!=packet {return Err(GameFailure::Protocol);}
    fs::remove_file(path).map_err(|_|GameFailure::Protocol)?;
    Ok(Some(value))
}

const HEADER: usize = 16;
const MAX_GAP: Duration = Duration::from_secs(10);

pub(super) struct LiveFrames {
    session: GameSessionId,
    last: u64,
    received: Instant,
    previous: Option<(Vec<u8>, CameraFrame)>,
}

impl LiveFrames {
    pub(super) fn subscribe(control: &Path, session: GameSessionId) -> Result<Self, GameFailure> {
        // Acknowledge the bootstrap only after admission and successful decode.
        fs::remove_file(control.join("editor-frame.png")).map_err(|_| GameFailure::Protocol)?;
        Ok(Self { session, last: 0, received: Instant::now(), previous: None })
    }

    pub(super) fn poll(&mut self, control: &Path) -> Result<Option<CameraFrame>, GameFailure> {
        let path = control.join("editor-live.frame");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound && self.received.elapsed() < MAX_GAP => return Ok(None),
            Ok(meta) if meta.is_file() => {}
            _ => return Err(GameFailure::Protocol),
        }
        let packet = read_plain(&path, MAX_BYTES + HEADER as u64).map_err(|_| GameFailure::Protocol)?;
        let (header, png) = packet.split_first_chunk::<HEADER>().ok_or(GameFailure::Protocol)?;
        let session = u64::from_be_bytes(header[..8].try_into().unwrap());
        let number = u64::from_be_bytes(header[8..].try_into().unwrap());
        if session != self.session.get() || number <= self.last || number > ((1 << 53) - 1) {
            return Err(GameFailure::Protocol);
        }
        // Only exact matches against the last successfully decoded PNG
        // can reuse pixels. Session and monotonicity checks always run first.
        let mut frame = match &self.previous {
            Some((bytes, image)) if bytes.as_slice() == png => image.clone(),
            _ => {
                let image = decode(png, self.session)?;
                self.previous = Some((png.to_vec(), image.clone()));
                image
            }
        };
        frame.director_frame = number;
        #[cfg(test)]
        {frame.projection=projection(&control.join("editor-live.frame.projection.json"),Some(number))?;}
        fs::remove_file(path).map_err(|_| GameFailure::Protocol)?;
        self.last = number;
        self.received = Instant::now();
        Ok(Some(frame))
    }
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
    Ok(CameraFrame { session, director_frame: 0, size, rgba: std::sync::Arc::new(image.into_raw()), #[cfg(test)] projection: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::managed_game_lifecycle::ManagedGameLifecycle;

    fn png(width: u32) -> Vec<u8> {
        let mut output = Cursor::new(Vec::new());
        let image = image::RgbaImage::from_pixel(width, 1, image::Rgba([31, 42, 53, 255]));
        image.write_to(&mut output, image::ImageFormat::Png).unwrap();
        output.into_inner()
    }

    #[test]
    fn stream_consumes_complete_monotonic_packets_for_only_the_current_session() {
        let root = crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let dir = &root.0;
        let id = ManagedGameLifecycle::default().begin().unwrap();
        let initial = dir.join("editor-frame.png");
        let slot = dir.join("editor-live.frame");
        let temp = dir.join("editor-live.frame.tmp");
        fs::write(&initial, png(1)).unwrap();
        let mut stream = LiveFrames::subscribe(dir, id).unwrap();
        assert!(!initial.exists());
        let packet = |session: u64, number: u64| {
            let mut data = session.to_be_bytes().to_vec();
            data.extend(number.to_be_bytes());
            data.extend(png(2));
            data
        };
        fs::write(&temp, packet(id.get(), 17)).unwrap();
        assert!(stream.poll(dir).unwrap().is_none());
        fs::rename(temp, &slot).unwrap();
        let live = stream.poll(dir).unwrap().unwrap();
        assert_eq!((live.session, live.director_frame, live.size), (id, 17, [2, 1]));
        assert!(!slot.exists());
        for invalid in [vec![0; 15], packet(id.get() + 1, 18), packet(id.get(), 17),
            packet(id.get(), 12), packet(id.get(), 1 << 53), vec![0; MAX_BYTES as usize + HEADER + 1]] {
            fs::write(&slot, invalid).unwrap();
            assert!(matches!(stream.poll(dir), Err(GameFailure::Protocol)));
            assert!(slot.exists());
        }
        fs::write(&slot, packet(id.get(), 38)).unwrap();
        let repeated = stream.poll(dir).unwrap().unwrap();
        assert_eq!(repeated.director_frame, 38);
        assert!(std::sync::Arc::ptr_eq(&live.rgba, &repeated.rgba));
        let mut changed = packet(id.get(), 39);
        changed.truncate(HEADER);
        changed.extend(png(3));
        fs::write(&slot, changed).unwrap();
        let new_image = stream.poll(dir).unwrap().unwrap();
        assert_eq!(new_image.size, [3, 1]);
        assert!(!std::sync::Arc::ptr_eq(&repeated.rgba, &new_image.rgba));
        stream.received = Instant::now() - MAX_GAP;
        assert!(matches!(stream.poll(dir), Err(GameFailure::Protocol)));
    }

    #[test]
    fn fixture_projection_is_bound_to_the_exact_packet_and_consumed() {
        let root=crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let dir=&root.0;
        let id=ManagedGameLifecycle::default().begin().unwrap();
        fs::write(dir.join("editor-frame.png"),png(1)).unwrap();
        fs::write(dir.join("editor-frame.projection.json"),br#"{"source":"cdp"}"#).unwrap();
        assert_eq!(read(dir,id).unwrap().projection.unwrap()["source"],"cdp");
        let mut stream=LiveFrames::subscribe(dir,id).unwrap();
        let slot=dir.join("editor-live.frame");
        let meta=dir.join("editor-live.frame.projection.json");
        let mut packet=id.get().to_be_bytes().to_vec();
        packet.extend(2u64.to_be_bytes());
        packet.extend(png(1));
        fs::write(&slot,packet).unwrap();
        fs::write(&meta,br#"{"source":"readback","packet":3}"#).unwrap();
        assert!(stream.poll(dir).is_err());
        assert!(slot.exists()&&meta.exists());
        fs::write(&meta,br#"{"source":"readback","packet":2}"#).unwrap();
        assert_eq!(stream.poll(dir).unwrap().unwrap().projection.unwrap()["packet"],2);
        assert!(!slot.exists()&&!meta.exists());
    }

    #[test]
    fn bounded_camera_png_preserves_pixels_and_rejects_bad_input() {
        let id = ManagedGameLifecycle::default().begin().unwrap();
        let frame = decode(&png(2), id).unwrap();
        assert_eq!(frame.size, [2, 1]);
        assert_eq!(*frame.rgba, [31, 42, 53, 255].repeat(2));
        assert!(decode(&png(MAX_SIDE + 1), id).is_err());
        assert!(decode(b"invalid", id).is_err());
    }
}
