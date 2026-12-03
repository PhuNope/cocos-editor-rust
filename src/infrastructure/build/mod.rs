//! Build pipeline over the project folder: copy assets, transform scripts (strip editor code,
//! rewrite `getComponent<T>()`), generate the interface registry and runtime helpers, export the
//! open scene, and write a web page that previews it.

pub mod ts_transform;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::application::build::{BuildInput, BuildOptions, BuildReport, Builder};
use crate::infrastructure::fs_repos::ProjectPaths;
use crate::infrastructure::scene_export::{SceneExport, export_scene, registry::ProjectRegistry};
use ts_transform::{TransformContext, TransformReport, interface_registry_ts, transform};

const PREVIEW_RUNTIME_JS: &str = include_str!("../../../data/templates/preview-runtime.js");
const PREVIEW_HTML: &str = include_str!("../../../data/templates/preview.html");

pub struct FsBuilder {
    pub paths: ProjectPaths,
}

impl FsBuilder {
    fn out_dir(&self, opts: &BuildOptions) -> PathBuf {
        let name = if opts.preview { format!("{}-preview", opts.platform) } else { opts.platform.clone() };
        self.paths.root.join("build").join(name)
    }
}

/// Files to build; editor-only folders (named `editor` or marked) are collected separately.
fn walk(dir: &Path, out: &mut Vec<PathBuf>, editor_dirs: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with('.') || n.ends_with(".tmp") {
                continue;
            }
            if p.is_dir() {
                if crate::domain::asset::is_editor_folder_name(&n) || p.join(crate::domain::asset::EDITOR_ONLY_MARKER).exists() {
                    editor_dirs.push(p);
                } else {
                    walk(&p, out, editor_dirs);
                }
            } else {
                out.push(p);
            }
        }
    }
}

/// Relative import specifiers of a script that point into an editor-only folder.
fn imports_into(script: &Path, text: &str, editor_dirs: &[PathBuf]) -> Vec<String> {
    let mut bad = Vec::new();
    for (i, _) in text.match_indices("from ") {
        let rest = text[i + 5..].trim_start();
        let Some(q) = rest.chars().next().filter(|c| *c == '\'' || *c == '"') else { continue };
        let Some(end) = rest[1..].find(q) else { continue };
        let spec = &rest[1..1 + end];
        if !spec.starts_with('.') {
            continue;
        }
        let mut p = script.parent().map(Path::to_path_buf).unwrap_or_default();
        for seg in spec.split('/') {
            match seg {
                "." => {}
                ".." => {
                    p.pop();
                }
                s => p.push(s),
            }
        }
        if editor_dirs.iter().any(|d| p.starts_with(d)) {
            bad.push(spec.to_owned());
        }
    }
    bad
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Explicit project mapping is optional for built-in-only scenes. It is never inferred
/// from a URL-derived editor UUID. Only assets in the build walk may be resolved.
fn prepare_native_scene(paths: &ProjectPaths, input: &BuildInput, files: &[PathBuf]) -> Result<SceneExport,String> {
    let config = paths.root.join("settings").join("cocos-export.json");
    let mut registry: ProjectRegistry = match fs::read_to_string(&config) {
        Ok(text) => serde_json::from_str(&text).map_err(|e|format!("{}: {e}",config.display()))?,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound => ProjectRegistry::default(),
        Err(e) => return Err(format!("{}: {e}",config.display())),
    };
    registry.restrict_assets(files.iter()
        .filter(|p| !p.extension().and_then(|e|e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ts") || e.eq_ignore_ascii_case("meta")))
        .map(|p|crate::domain::asset::uuid_for_url(&paths.to_url(p))).collect());
    let namespace = input.scene_url.clone().unwrap_or_else(||format!("unsaved:{}",input.scene.name));
    export_scene(input.scene,&namespace,&registry).map_err(|e|format!("Native scene export: {e}"))
}

impl Builder for FsBuilder {
    fn build(&self, input: &BuildInput, opts: &BuildOptions) -> Result<BuildReport, String> {
        let started = Instant::now();
        let out = self.out_dir(opts);
        let assets_dir = self.paths.assets_dir();
        let mut files = Vec::new();
        let mut editor_dirs = Vec::new();
        walk(&assets_dir, &mut files, &mut editor_dirs);
        // Validate before clearing the previous build, so export errors do not destroy it.
        let native = if opts.native_scene && !opts.preview {
            Some(prepare_native_scene(&self.paths,input,&files)?)
        } else { None };
        // Start clean: only this build's own output folder inside the project is replaced.
        if out.exists() {
            fs::remove_dir_all(&out).map_err(|e| format!("can't clear {}: {e}", out.display()))?;
        }
        fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        let defines = opts.effective_defines();
        let mut report = BuildReport { out_dir: out.clone(), defines: defines.iter().cloned().collect(), ..Default::default() };
        let mut tr = TransformReport::default();

        report.editor_folders_skipped = editor_dirs.len();
        let mut asset_urls: BTreeMap<String, String> = BTreeMap::new();
        for f in &files {
            let rel = f.strip_prefix(&assets_dir).unwrap_or(f).to_string_lossy().replace('\\', "/");
            let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "ts" {
                // Scripts: strip editor code, rewrite getComponent<T>().
                let text = fs::read_to_string(f).map_err(|e| e.to_string())?;
                for spec in imports_into(f, &text, &editor_dirs) {
                    tr.warnings.push(format!("{rel}: imports '{spec}' from an editor-only folder; it isn't in the build"));
                }
                let depth = rel.matches('/').count();
                let up = if depth == 0 { "./".to_owned() } else { "../".repeat(depth) };
                let cx = TransformContext { defines: &defines, interfaces: &input.interfaces, helper_import: format!("{up}__generated__/EngineFeatures") };
                let (code, r) = transform(&text, &rel, &cx);
                tr.add(&r);
                write(&out.join("scripts").join(&rel), &code)?;
                report.scripts += 1;
            } else {
                let to = out.join("assets").join(&rel);
                if let Some(d) = to.parent() {
                    fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                fs::copy(f, &to).map_err(|e| format!("{}: {e}", f.display()))?;
                report.files_copied += 1;
                if ext == "scene" {
                    report.scenes += 1;
                }
            }
            let url = format!("db://assets/{rel}");
            asset_urls.insert(crate::domain::asset::uuid_for_url(&url), format!("assets/{rel}"));
        }

        // Runtime helpers the transformed scripts import, and the interface registry.
        let generated = out.join("scripts").join("__generated__");
        // Engine features (also part of a custom engine's 'cc'); scripts' 'cc' imports of them
        // are pointed here so builds work with the built-in engine too.
        for (name, text) in crate::infrastructure::engine::FEATURE_FILES {
            if name.ends_with(".ts") {
                write(&generated.join("engine-features").join(name), text)?;
            }
        }
        write(&generated.join("interfaces.gen.ts"), &interface_registry_ts(&input.implementations))?;
        write(&generated.join("EngineFeatures.ts"), "// Generated by the editor. Engine features + this project's interface registry.\nimport './interfaces.gen';\nexport * from './engine-features/index';\n")?;

        // The open scene as the editor has it now (unsaved changes included).
        let scene_json = serde_json::to_string(input.scene).map_err(|e| e.to_string())?;
        write(&out.join("scenes").join("current.scene.json"), &scene_json)?;
        if let Some(native) = native {
            let path=out.join("scenes").join("current.cocos.scene");
            write(&path,&serde_json::to_string_pretty(&native.table).map_err(|e|e.to_string())?)?;
            report.native_scene=Some(path);
            tr.warnings.extend(native.warnings.iter().map(|w|format!("Native scene: {w}")));
        }

        if opts.platform == "web" {
            let data = serde_json::json!({
                "project": input.project_name,
                "design": { "width": input.design.0, "height": input.design.1 },
                "scene": serde_json::from_str::<serde_json::Value>(&scene_json).unwrap_or_default(),
                "assets": asset_urls,
                "preview": opts.preview,
                "defines": report.defines,
            });
            // Data is embedded so the page also works from file:// (no fetch needed).
            let html = PREVIEW_HTML
                .replace("{{TITLE}}", &escape_html(&input.project_name))
                .replace("{{DATA}}", &serde_json::to_string(&data).unwrap_or_default().replace("</", "<\\/"));
            write(&out.join("index.html"), &html)?;
            write(&out.join("preview-runtime.js"), PREVIEW_RUNTIME_JS)?;
            report.entry = Some(out.join("index.html"));
        }

        report.directive_lines_removed = tr.directive_lines_removed;
        report.editor_blocks_removed = tr.editor_blocks_removed;
        report.generic_calls_rewritten = tr.generic_calls_rewritten;
        report.interface_calls_rewritten = tr.interface_calls_rewritten;
        report.warnings = tr.warnings;
        report.millis = started.elapsed().as_millis();
        write(&out.join("build-report.json"), &serde_json::to_string_pretty(&report).unwrap_or_default())?;
        Ok(report)
    }
}
