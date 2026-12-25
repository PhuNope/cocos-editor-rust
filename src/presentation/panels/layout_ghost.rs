//! Scene-only 2D visualization of a validated layout import. Never creates
//! nodes, commands, textures, selection or hit targets.
use crate::application::layout_import::{LayoutChange, MeshBoundsChange};
use crate::domain::Vec3;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};

const AUTHORED: Color32 = Color32::from_rgb(232, 179, 108);
const IMPORTED: Color32 = Color32::from_rgb(100, 220, 202);

/// Project in f64, rejecting offscreen/non-finite geometry before converting
/// to a painter coordinate. Layout v1 admits the full finite Float32 range.
fn screen_point(rect: Rect, origin: Pos2, zoom: f32, world: Vec3) -> Option<Pos2> {
    let x = f64::from(origin.x) + world.x * f64::from(zoom);
    let y = f64::from(origin.y) - world.y * f64::from(zoom);
    (x.is_finite() && y.is_finite()
        && x >= f64::from(rect.left()) && x <= f64::from(rect.right())
        && y >= f64::from(rect.top()) && y <= f64::from(rect.bottom()))
        .then(|| pos2(x as f32, y as f32))
}

/// Return explicit framing (zoom, pan) using both authored and proposed XY.
/// Retain Scene View's normal zoom limits. Empty/invalid geometry is a no-op.
pub(super) fn frame(changes: &[LayoutChange], rect: Rect) -> Option<(f32, Vec2)> {
    let first = changes.first()?.before;
    if !rect.is_positive() { return None; }
    let (mut lo_x, mut hi_x, mut lo_y, mut hi_y) = (first.x, first.x, first.y, first.y);
    for p in changes.iter().flat_map(|c| [c.before, c.after]) {
        if !p.x.is_finite() || !p.y.is_finite() { return None; }
        lo_x = lo_x.min(p.x); hi_x = hi_x.max(p.x);
        lo_y = lo_y.min(p.y); hi_y = hi_y.max(p.y);
    }
    let cx = lo_x + (hi_x - lo_x) * 0.5;
    let cy = lo_y + (hi_y - lo_y) * 0.5;
    let zoom = (f64::from((rect.width() - 96.0).max(1.0)) / (hi_x - lo_x).max(12.0))
        .min(f64::from((rect.height() - 96.0).max(1.0)) / (hi_y - lo_y).max(12.0))
        .min(f64::from(f32::MAX) * 0.5 / cx.abs().max(cy.abs()).max(1.0))
        .clamp(0.05, 8.0) as f32;
    let pan = vec2((-cx * f64::from(zoom)) as f32, (cy * f64::from(zoom)) as f32);
    (zoom.is_finite() && pan.is_finite()).then_some((zoom, pan))
}

pub(super) fn draw(painter: &Painter, rect: Rect, origin: Pos2, zoom: f32, changes: &[LayoutChange]) {
    draw_named(painter, rect, origin, zoom, changes, "Layout preview", "import");
}

pub(super) fn draw_named(painter: &Painter, rect: Rect, origin: Pos2, zoom: f32, changes: &[LayoutChange], title: &str, kind: &str) {
    if changes.is_empty() { return; }
    let mut outside = 0;
    for change in changes {
        let before = screen_point(rect, origin, zoom, change.before);
        let after = screen_point(rect, origin, zoom, change.after);
        if let (Some(a), Some(b)) = (before, after) {
            let delta = b - a;
            if delta.length_sq() > 1.0 { painter.arrow(a, delta, Stroke::new(1.5, IMPORTED)); }
        }
        if let Some(a) = before {
            painter.circle_stroke(a, 5.0, Stroke::new(1.5, AUTHORED));
        }
        if let Some(b) = after {
            painter.circle_filled(b, 9.0, Color32::from_rgba_unmultiplied(100, 220, 202, 36));
            painter.circle_stroke(b, 9.0, Stroke::new(1.8, IMPORTED));
            painter.line_segment([b - vec2(5.0, 0.0), b + vec2(5.0, 0.0)], Stroke::new(1.0, IMPORTED));
            painter.line_segment([b - vec2(0.0, 5.0), b + vec2(0.0, 5.0)], Stroke::new(1.0, IMPORTED));
            painter.text(b + vec2(11.0, -11.0), Align2::LEFT_BOTTOM, format!("{} ({kind})", change.name),
                FontId::proportional(11.0), IMPORTED);
        } else { outside += 1; }
    }
    let caption = if outside == 0 { format!("{title}: {} changes", changes.len()) }
        else { format!("{title}: {} changes · {outside} destination(s) outside view", changes.len()) };
    painter.text(rect.left_top() + vec2(8.0, 8.0), Align2::LEFT_TOP, caption, FontId::proportional(12.0), IMPORTED);
    painter.text(rect.left_bottom() + vec2(8.0, -6.0), Align2::LEFT_BOTTOM, "Amber: authored", FontId::proportional(11.0), AUTHORED);
    painter.text(rect.left_bottom() + vec2(112.0, -6.0), Align2::LEFT_BOTTOM, format!("Aqua: {kind}"), FontId::proportional(11.0), IMPORTED);
}

/// Frame actual mesh XY extents, not only their pivots.
pub(super) fn frame_bounds(changes: &[MeshBoundsChange], rect: Rect) -> Option<(f32, Vec2)> {
    // Reuse the existing bounded world->screen framing calculation for
    // the min/max extrema of both snapshots.
    let mut extrema = Vec::with_capacity(changes.len()*2);
    for c in changes {
        for (before, after) in [(c.before.min,c.after.min),(c.before.max,c.after.max)] {
            extrema.push(LayoutChange {node:c.node,name:String::new(),
                before:Vec3::new(before.x,before.y,0.),after:Vec3::new(after.x,after.y,0.)});
        }
    }
    frame(&extrema,rect)
}

/// Read-only projected bounds. Offscreen/non-finite coordinates never enter
/// painter shapes. Frame Layout brings the extents into view.
pub(super) fn draw_bounds(painter: &Painter, rect: Rect, origin: Pos2, zoom: f32, changes: &[MeshBoundsChange]) {
    for c in changes {
        for (b,color) in [(c.before,AUTHORED),(c.after,IMPORTED)] {
            if let (Some(a),Some(z))=(screen_point(rect,origin,zoom,Vec3::new(b.min.x,b.max.y,0.)),
                screen_point(rect,origin,zoom,Vec3::new(b.max.x,b.min.y,0.)))
            {
                let outline=Rect::from_two_pos(a,z);
                painter.rect_stroke(outline,0.,Stroke::new(1.5,color),egui::StrokeKind::Inside);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NodeId;
    fn change(x: f64, y: f64) -> LayoutChange {
        LayoutChange { node: NodeId(4), name: "Owner".into(), before: Vec3::new(-7., 0., 0.), after: Vec3::new(x, y, 0.) }
    }
    #[test]
    fn frame_projects_both_positions_without_changing_world_coordinates() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1000., 600.));
        let c = change(90., 2.);
        let (zoom, pan) = frame(std::slice::from_ref(&c), rect).unwrap();
        let origin = rect.center() + pan;
        let a = screen_point(rect, origin, zoom, c.before).unwrap();
        let b = screen_point(rect, origin, zoom, c.after).unwrap();
        assert!(a.x < b.x && a.y > b.y);
        assert!(rect.shrink(10.).contains(a) && rect.shrink(10.).contains(b));
        assert!(frame(&[], rect).is_none());
    }
    #[test]
    fn extreme_and_offscreen_inputs_never_produce_nonfinite_painter_coordinates() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
        let c = change(f32::MAX as f64, -(f32::MAX as f64));
        assert!(screen_point(rect, rect.center(), 8., c.after).is_none());
        let (zoom, pan) = frame(&[c], rect).unwrap();
        assert!(zoom.is_finite() && pan.is_finite());
        assert!(screen_point(rect, rect.center(), 1., Vec3::new(f64::NAN, 0., 0.)).is_none());
    }
}
