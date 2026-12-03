//! Project camera bookmarks: named world-space views, independent of UI and scene history.

use serde::{Deserialize, Serialize};

use crate::domain::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraView {
    pub center: Vec2,
    pub zoom: f32,
}

impl CameraView {
    pub fn validate(self) -> Result<Self, String> {
        if !self.center.x.is_finite() || !self.center.y.is_finite()
            || !self.zoom.is_finite() || self.zoom <= 0.0
        {
            return Err("Camera center and positive zoom must be finite".into());
        }
        Ok(self)
    }

    /// The panel's pan is a screen-space offset with inverted Y.
    pub fn from_pan(pan: Vec2, zoom: f32) -> Result<Self, String> {
        Self {
            center: Vec2::new(-pan.x / f64::from(zoom), pan.y / f64::from(zoom)),
            zoom,
        }.validate()
    }

    /// Preserve the world center when zoom is limited by current preferences.
    pub fn to_pan(self, min_zoom: f32, max_zoom: f32) -> Result<(Vec2, f32), String> {
        self.validate()?;
        if !min_zoom.is_finite() || !max_zoom.is_finite() || min_zoom <= 0.0 || max_zoom < min_zoom {
            return Err("Invalid scene zoom limits".into());
        }
        let zoom = self.zoom.clamp(min_zoom, max_zoom);
        let pan = Vec2::new(-self.center.x * f64::from(zoom), self.center.y * f64::from(zoom));
        if !(pan.x as f32).is_finite() || !(pan.y as f32).is_finite() {
            return Err("Camera pan is outside the supported range".into());
        }
        Ok((pan, zoom))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraBookmark {
    pub name: String,
    pub view: CameraView,
}

#[derive(Clone, Debug)]
pub enum BookmarkEdit {
    Add { name: String, view: CameraView },
    Update { name: String, view: CameraView },
    Remove { name: String },
}

impl BookmarkEdit {
    pub fn apply(self, bookmarks: &mut Vec<CameraBookmark>) -> Result<(), String> {
        match self {
            Self::Add { name, view } => {
                let name = name.trim();
                if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
                    return Err("Bookmark name must contain 1–80 non-control characters".into());
                }
                if bookmarks.iter().any(|b| b.name.to_lowercase() == name.to_lowercase()) {
                    return Err("A bookmark with this name already exists; use Update".into());
                }
                bookmarks.push(CameraBookmark { name: name.into(), view: view.validate()? });
            }
            Self::Update { name, view } => {
                let bookmark = bookmarks.iter_mut().find(|b| b.name == name)
                    .ok_or("Camera bookmark not found")?;
                bookmark.view = view.validate()?;
            }
            Self::Remove { name } => {
                let index = bookmarks.iter().position(|b| b.name == name)
                    .ok_or("Camera bookmark not found")?;
                bookmarks.remove(index);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_roundtrip_preserves_world_center() {
        let view = CameraView::from_pan(Vec2::new(-180.0, 90.0), 0.5).unwrap();
        assert_eq!(view.center, Vec2::new(360.0, 180.0));
        assert_eq!(view.to_pan(0.05, 20.0).unwrap(), (Vec2::new(-180.0, 90.0), 0.5));
        assert_eq!(view.to_pan(1.0, 20.0).unwrap(), (Vec2::new(-360.0, 180.0), 1.0));
    }

    #[test]
    fn invalid_camera_values_are_rejected() {
        assert!(CameraView::from_pan(Vec2::default(), 0.0).is_err());
        assert!(CameraView::from_pan(Vec2::new(f64::NAN, 0.0), 1.0).is_err());
        let view = CameraView { center: Vec2::new(f64::MAX, 0.0), zoom: 1.0 };
        assert!(view.to_pan(0.05, 20.0).is_err());
        assert!(view.to_pan(2.0, 1.0).is_err());
    }

    #[test]
    fn add_update_remove_and_duplicate_validation() {
        let mut list = Vec::new();
        let view = CameraView { center: Vec2::default(), zoom: 1.0 };
        BookmarkEdit::Add { name: "  HUD  ".into(), view }.apply(&mut list).unwrap();
        assert_eq!(list[0].name, "HUD");
        assert!(BookmarkEdit::Add { name: "hud".into(), view }.apply(&mut list).is_err());
        assert!(BookmarkEdit::Add { name: " ".into(), view }.apply(&mut list).is_err());
        let next = CameraView { zoom: 2.0, ..view };
        BookmarkEdit::Update { name: "HUD".into(), view: next }.apply(&mut list).unwrap();
        assert_eq!(list[0].view, next);
        BookmarkEdit::Remove { name: "HUD".into() }.apply(&mut list).unwrap();
        assert!(list.is_empty());
        assert!(BookmarkEdit::Remove { name: "HUD".into() }.apply(&mut list).is_err());
    }
}
