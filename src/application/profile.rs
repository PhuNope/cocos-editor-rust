//! Editor settings read from data (`data/profile.json`), mirroring the original's
//! `contributions.profile` defaults. Nothing here is hard-coded in the UI.

use serde::{Deserialize, Serialize};

use super::camera_bookmarks::CameraBookmark;

/// Theme colours live in the shared crate (the Dashboard uses them too).
pub use cocos_shared::style::ThemeProfile;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorProfile {
    /// Per-user editor UI scale, relative to native monitor DPI.
    pub ui_scale: String,
    pub scene: SceneProfile,
    pub console: ConsoleProfile,
    pub project: ProjectProfile,
    pub history: HistoryProfile,
    pub theme: ThemeProfile,
    pub programs: ProgramsProfile,
    pub ide: IdeProfile,
}

/// How the editor prepares projects for code editors (Preferences > Project Setup).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IdeProfile {
    /// Write WebStorm / JetBrains project settings (.idea: excluded folders).
    pub webstorm: bool,
    /// Write VS Code settings (.vscode/settings.json: search and watcher excludes).
    pub vscode: bool,
    /// Generated folders the IDE must ignore (build output holds copies of the scripts).
    pub excluded_folders: Vec<String>,
    /// Raise JetBrains' code-insight file size limit so the engine's large cc.d.ts is indexed
    /// (needed for auto-import and full completions such as `update(dt: number): void`).
    pub raise_webstorm_file_limit: bool,
}

impl Default for IdeProfile {
    fn default() -> Self {
        Self { webstorm: true, vscode: true, excluded_folders: vec!["build".into(), "library".into(), "local".into()], raise_webstorm_file_limit: true }
    }
}

/// External programs (the original's Preferences > Program Manager).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgramsProfile {
    /// Browser executable for web previews; empty = the system's default browser.
    pub browser: String,
    pub browser_args: String,
    /// `auto`, `vscode`, `webstorm` or `custom`.
    pub script_editor: String,
    pub script_editor_path: String,
    /// For `custom`: arguments, with ${project} and ${file}.
    pub script_editor_args: String,
    /// Installed Cocos Creator (its built-in engine gives API declarations); empty = auto-detect.
    pub cocos_creator_path: String,
}

impl Default for ProgramsProfile {
    fn default() -> Self {
        Self {
            browser: String::new(),
            browser_args: String::new(),
            script_editor: "auto".into(),
            script_editor_path: String::new(),
            script_editor_args: "${project} ${file}".into(),
            cocos_creator_path: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneProfile {
    pub is_2d: bool,
    pub grid_visible: bool,
    pub grid_color: [u8; 4],
    pub camera_color: [u8; 4],
    pub origin_axis_x_visible: bool,
    pub origin_axis_y_visible: bool,
    pub wheel_speed: f32,
    pub wander_speed: f32,
    pub camera_fov: f32,
    pub camera_near: f32,
    pub camera_far: f32,
    pub icon_size: f32,
    pub grid_step: f32,
    pub min_zoom: f32,
    pub max_zoom: f32,
    pub snap_step: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ConsoleProfile {
    pub font_size: f32,
    pub line_height: f32,
    pub display_date: bool,
    pub filter_type: String,
    pub max_entries: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectProfile {
    pub name: String,
    /// Folder of the custom Cocos engine (TypeScript), absolute or relative to the project;
    /// empty = an `engine` folder beside the project or editor, else the installed Creator's engine.
    pub engine_path: String,
    /// Stable scene asset UUID for explicit F5 managed Game launch.
    pub game_start_scene: Option<String>,
    pub runtime_systems: crate::domain::runtime_systems::Config,
    pub audio_mixer:crate::domain::audio_mixer::Mixer,
    pub export_presets:super::export_presets::Catalog,
    pub design_width: f64,
    pub design_height: f64,
    pub fit_width: bool,
    pub fit_height: bool,
    /// Node layers (name + bit), shown in the Inspector's Layer field.
    pub layers: Vec<LayerDef>,
    pub tags: Vec<String>,
    /// Named Scene View cameras shared with this project (not runtime camera nodes).
    pub camera_bookmarks: Vec<CameraBookmark>,
    /// Editor-only names keyed by stable physics category bit (not Node Layers).
    #[serde(default)]
    pub physics_group_names: crate::domain::physics::CollisionGroupNames,
    /// Last explicitly saved shader artifact input paths; never host executable settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_build: Option<super::build::ShaderArtifactBuildOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_batch_build: Option<super::shader_batch::ShaderBatchBuildOptions>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LayerDef {
    pub name: String,
    pub value: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryProfile {
    pub limit: usize,
    pub merge_window_ms: u64,
}


/// One source of truth for the accepted relative UI scales.
pub fn ui_scale_factor(value: &str) -> Option<f32> {
    Some(match value {
        "75%" => 0.75, "100%" => 1.0, "125%" => 1.25,
        "150%" => 1.5, "175%" => 1.75, "200%" => 2.0,
        _ => return None,
    })
}

impl EditorProfile {
    pub fn ui_zoom_factor(&self) -> f32 { ui_scale_factor(&self.ui_scale).unwrap_or(1.0) }
}

impl Default for EditorProfile {
    fn default() -> Self {
        Self {
            ui_scale: "100%".into(),
            scene: SceneProfile::default(),
            console: ConsoleProfile::default(),
            project: ProjectProfile::default(),
            history: HistoryProfile::default(),
            theme: ThemeProfile::default(),
            programs: ProgramsProfile::default(),
            ide: IdeProfile::default(),
        }
    }
}

impl Default for SceneProfile {
    fn default() -> Self {
        Self {
            is_2d: true,
            grid_visible: true,
            grid_color: [166, 166, 166, 255],
            camera_color: [48, 48, 48, 255],
            origin_axis_x_visible: true,
            origin_axis_y_visible: true,
            wheel_speed: 0.01,
            wander_speed: 10.0,
            camera_fov: 45.0,
            camera_near: 0.01,
            camera_far: 10000.0,
            icon_size: 2.0,
            grid_step: 50.0,
            min_zoom: 0.05,
            max_zoom: 20.0,
            snap_step: 1.0,
        }
    }
}

impl Default for ConsoleProfile {
    fn default() -> Self {
        Self { font_size: 12.0, line_height: 24.0, display_date: false, filter_type: "all".into(), max_entries: 2000 }
    }
}

impl Default for ProjectProfile {
    fn default() -> Self {
        let layer = |n: &str, v: i64| LayerDef { name: n.into(), value: v };
        Self {
            name: "sample-project".into(),
            engine_path: String::new(),
            game_start_scene: None,
            runtime_systems: Default::default(),
            audio_mixer:Default::default(),
            export_presets:Default::default(),
            design_width: 1280.0,
            design_height: 720.0,
            fit_width: true,
            fit_height: false,
            layers: vec![
                layer("DEFAULT", 1 << 30),
                layer("UI_2D", 1 << 25),
                layer("UI_3D", 1 << 23),
                layer("GIZMOS", 1 << 21),
                layer("EDITOR", 1 << 20),
                layer("IGNORE_RAYCAST", 1),
            ],
            tags: vec!["Player".into(), "Enemy".into()],
            camera_bookmarks: Vec::new(),
            physics_group_names: Default::default(),
            shader_build: None,
            shader_batch_build: None,
        }
    }
}

impl Default for HistoryProfile {
    fn default() -> Self {
        Self { limit: 200, merge_window_ms: 800 }
    }
}

