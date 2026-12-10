//! Independent debugger camera and clipping in f64 game/screen units.
//! No dependency on egui, scene camera or worker lifecycle.
use crate::application::physics_debug_session::DebugPoint;
use super::physics_debugger::DebugBounds;

const MIN_SCALE: f64 = 1e-9;
const MAX_SCALE: f64 = 256.;
const MAX_CENTER: f64 = 2e9;

fn finite(point: DebugPoint) -> bool { point.x.is_finite() && point.y.is_finite() }
fn point(x: f64, y: f64) -> DebugPoint { DebugPoint { x, y } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportSize {
    width: f64,
    height: f64,
}

impl ViewportSize {
    pub fn new(width: f64, height: f64) -> Option<Self> {
        (width.is_finite() && height.is_finite() && width > 0. && height > 0.
            && width <= 1e6 && height <= 1e6).then_some(Self { width, height })
    }
    pub fn center(self) -> DebugPoint { point(self.width / 2., self.height / 2.) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DebugViewport {
    center: DebugPoint,
    scale: f64,
}

impl Default for DebugViewport {
    fn default() -> Self { Self { center: point(0., 0.), scale: 1. } }
}

impl DebugViewport {
    pub fn reset(&mut self) { *self = Self::default(); }
    pub fn scale(&self) -> f64 { self.scale }

    pub fn project(&self, world: DebugPoint, size: ViewportSize) -> Option<DebugPoint> {
        let c = size.center();
        let screen = point(c.x + (world.x - self.center.x) * self.scale,
            c.y - (world.y - self.center.y) * self.scale);
        finite(screen).then_some(screen)
    }

    pub fn unproject(&self, screen: DebugPoint, size: ViewportSize) -> Option<DebugPoint> {
        let c = size.center();
        let world = point(self.center.x + (screen.x - c.x) / self.scale,
            self.center.y - (screen.y - c.y) / self.scale);
        finite(world).then_some(world)
    }

    fn set_center(&mut self, center: DebugPoint) {
        if finite(center) {
            self.center = point(center.x.clamp(-MAX_CENTER, MAX_CENTER),
                center.y.clamp(-MAX_CENTER, MAX_CENTER));
        }
    }

    /// Screen-space drag, positive Y down. Consume a per-tick delta.
    pub fn pan(&mut self, delta: DebugPoint) {
        if !finite(delta) { return; }
        self.set_center(point(self.center.x - delta.x / self.scale,
            self.center.y + delta.y / self.scale));
    }

    /// Keep the game point under the cursor fixed unless camera limits
    /// prevent it. Ignore nonpositive and nonfinite zoom factors.
    pub fn zoom_at(&mut self, anchor: DebugPoint, factor: f64, size: ViewportSize) {
        if !factor.is_finite() || factor <= 0. { return; }
        let Some(before) = self.unproject(anchor, size) else { return; };
        let scale = (self.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        let c = size.center();
        self.scale = scale;
        self.set_center(point(before.x - (anchor.x - c.x) / scale,
            before.y + (anchor.y - c.y) / scale));
    }

    /// Fit visible geometry, with padding and a minimum one-game-unit
    /// span for point/axis-aligned degeneracy. Invalid bounds do nothing.
    pub fn fit(&mut self, bounds: DebugBounds, size: ViewportSize) -> bool {
        let (min, max) = (bounds.min, bounds.max);
        if !finite(min) || !finite(max) || min.x > max.x || min.y > max.y { return false; }
        let span = point(max.x - min.x, max.y - min.y);
        if !finite(span) { return false; }
        let center = point(min.x + span.x / 2., min.y + span.y / 2.);
        if !finite(center) || center.x.abs() > MAX_CENTER || center.y.abs() > MAX_CENTER { return false; }
        let padding = 24f64.min(size.width / 4.).min(size.height / 4.);
        self.scale = ((size.width - 2. * padding) / span.x.max(1.))
            .min((size.height - 2. * padding) / span.y.max(1.)).clamp(MIN_SCALE, MAX_SCALE);
        self.set_center(center);
        true
    }

    /// Clip the projected segment to viewport-local bounds before f32
    /// conversion/tessellation. Offscreen segments require no paint call.
    pub fn segment(&self, from: DebugPoint, to: DebugPoint, size: ViewportSize) -> Option<[DebugPoint; 2]> {
        let a = self.project(from, size)?;
        let b = self.project(to, size)?;
        clip_segment(a, b, size)
    }
}

pub(crate) fn clip_segment(a: DebugPoint, b: DebugPoint, size: ViewportSize) -> Option<[DebugPoint; 2]> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    if !dx.is_finite() || !dy.is_finite() { return None; }
    let (mut enter, mut leave) = (0f64, 1f64);
    for (p, q) in [(-dx, a.x), (dx, size.width - a.x), (-dy, a.y), (dy, size.height - a.y)] {
        if p == 0. {
            if q < 0. { return None; }
        } else {
            let t = q / p;
            if p < 0. { enter = enter.max(t); } else { leave = leave.min(t); }
            if enter > leave { return None; }
        }
    }
    let at = |t: f64| point((a.x + t * dx).clamp(0., size.width),
        (a.y + t * dy).clamp(0., size.height));
    Some([at(enter), at(leave)])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn size() -> ViewportSize { ViewportSize::new(400., 200.).unwrap() }
    fn close(a: DebugPoint, b: DebugPoint) {
        assert!((a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6, "{a:?} != {b:?}");
    }

    #[test]
    fn projection_inverts_y_and_pan_uses_screen_delta() {
        let mut camera = DebugViewport::default();
        let world = point(12., 34.);
        close(camera.project(world, size()).unwrap(), point(212., 66.));
        close(camera.unproject(point(212., 66.), size()).unwrap(), world);
        camera.pan(point(20., -10.));
        close(camera.project(world, size()).unwrap(), point(232., 56.));
    }

    #[test]
    fn zoom_preserves_cursor_anchor_and_bounds_scale() {
        let mut camera = DebugViewport::default();
        let anchor = point(80., 150.);
        let world = camera.unproject(anchor, size()).unwrap();
        camera.zoom_at(anchor, 4., size());
        close(camera.project(world, size()).unwrap(), anchor);
        camera.zoom_at(anchor, f64::MAX, size());
        assert_eq!(camera.scale(), MAX_SCALE);
        camera.zoom_at(anchor, 1e-100, size());
        assert_eq!(camera.scale(), MIN_SCALE);
        let previous = camera;
        camera.zoom_at(anchor, f64::NAN, size());
        camera.pan(point(f64::INFINITY, 0.));
        assert_eq!(camera, previous);
    }

    #[test]
    fn fit_handles_large_and_degenerate_bounds_and_invalid_size() {
        let mut camera = DebugViewport::default();
        let bounds = DebugBounds { min: point(-1e9, -1e9), max: point(1e9, 1e9) };
        assert!(camera.fit(bounds, size()));
        let a = camera.project(bounds.min, size()).unwrap();
        let b = camera.project(bounds.max, size()).unwrap();
        assert!(a.x >= 24. && b.x <= 376. && b.y >= 24. - 1e-6 && a.y <= 176. + 1e-6);
        assert!(camera.fit(DebugBounds { min: point(4., 8.), max: point(4., 8.) }, size()));
        close(camera.project(point(4., 8.), size()).unwrap(), size().center());
        assert!(camera.scale().is_finite());
        assert!(!camera.fit(DebugBounds { min: point(2., 0.), max: point(1., 1.) }, size()));
        assert!(ViewportSize::new(0., 1.).is_none());
        assert!(ViewportSize::new(f64::NAN, 1.).is_none());
    }

    #[test]
    fn clips_crossing_segments_and_rejects_offscreen_or_nonfinite_geometry() {
        let mut camera = DebugViewport::default();
        camera.zoom_at(size().center(), MAX_SCALE, size());
        let [a, b] = camera.segment(point(-1e9, 0.), point(1e9, 0.), size()).unwrap();
        assert!(a.x.abs() < 1e-3 && (b.x - 400.).abs() < 1e-3);
        assert_eq!(a.y, 100.); assert_eq!(b.y, 100.);
        assert!(camera.segment(point(-1e9, 1e9), point(1e9, 1e9), size()).is_none());
        assert!(camera.segment(point(f64::NAN, 0.), point(0., 0.), size()).is_none());
        assert!(camera.segment(point(0., 0.), point(0., 0.), size()).is_some());
    }
}
