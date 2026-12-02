//! Theme colours and sizes as data (no GUI dependency), so the editor's profile and settings can
//! hold them. [`crate::theme`] turns them into an egui look.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeProfile {
    pub fill: [u8; 3],
    pub fill_emphasis: [u8; 3],
    pub fill_important: [u8; 3],
    pub border: [u8; 3],
    pub text: [u8; 3],
    pub text_weak: [u8; 3],
    pub focus: [u8; 3],
    pub warn: [u8; 3],
    pub error: [u8; 3],
    pub info: [u8; 3],
    pub font_size: f32,
    pub tab_height: f32,
    pub label_width: f32,
}

impl Default for ThemeProfile {
    fn default() -> Self {
        Self {
            fill: [44, 44, 44],
            fill_emphasis: [33, 33, 33],
            fill_important: [58, 58, 58],
            border: [20, 20, 20],
            text: [204, 204, 204],
            text_weak: [140, 140, 140],
            focus: [36, 145, 230],
            warn: [233, 187, 54],
            error: [228, 85, 85],
            info: [80, 170, 240],
            font_size: 12.0,
            tab_height: 24.0,
            label_width: 0.3,
        }
    }
}
