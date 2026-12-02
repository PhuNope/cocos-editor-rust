//! IDE project settings: build output (`build/`, which holds processed copies of the scripts)
//! and other generated folders are excluded, so code editors don't index them twice and report
//! "Duplicated code fragment" against the real sources.

use std::fs;
use std::path::{Path, PathBuf};


fn write_if_changed(path: &Path, text: &str) -> Result<bool, String> {
    if fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(false);
    }
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

/// JetBrains (WebStorm): mark the folders excluded in the project's module file, creating the
/// `.idea` files when the project was never opened there.
fn jetbrains(root: &Path, excluded: &[String], written: &mut Vec<PathBuf>) -> Result<(), String> {
    let idea = root.join(".idea");
    let mut imls: Vec<PathBuf> = fs::read_dir(&idea)
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "iml")).collect())
        .unwrap_or_default();
    if imls.is_empty() {
        let name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "project".into());
        let iml = idea.join(format!("{name}.iml"));
        let template = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<module type=\"WEB_MODULE\" version=\"4\">\n  <component name=\"NewModuleRootManager\">\n    <content url=\"file://$MODULE_DIR$\" />\n    <orderEntry type=\"inheritedJdk\" />\n    <orderEntry type=\"sourceFolder\" forTests=\"false\" />\n  </component>\n</module>\n";
        write_if_changed(&iml, template)?;
        let modules = idea.join("modules.xml");
        if !modules.exists() {
            let m = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project version=\"4\">\n  <component name=\"ProjectModuleManager\">\n    <modules>\n      <module fileurl=\"file://$PROJECT_DIR$/.idea/{name}.iml\" filepath=\"$PROJECT_DIR$/.idea/{name}.iml\" />\n    </modules>\n  </component>\n</project>\n"
            );
            write_if_changed(&modules, &m)?;
            written.push(modules);
        }
        imls.push(iml);
    }
    for iml in imls {
        let text = fs::read_to_string(&iml).map_err(|e| e.to_string())?;
        let missing: Vec<&str> = excluded.iter().map(String::as_str).filter(|f| !text.contains(&format!("$MODULE_DIR$/{f}\""))).collect();
        if missing.is_empty() {
            continue;
        }
        let lines: String = missing.iter().map(|f| format!("      <excludeFolder url=\"file://$MODULE_DIR$/{f}\" />\n")).collect();
        let open = "<content url=\"file://$MODULE_DIR$\">";
        let self_closing = "<content url=\"file://$MODULE_DIR$\" />";
        let new = if text.contains(self_closing) {
            text.replacen(self_closing, &format!("{open}\n{lines}    </content>"), 1)
        } else if let Some(i) = text.find(open) {
            let at = i + open.len();
            format!("{}\n{}{}", &text[..at], lines.trim_end_matches('\n'), &text[at..])
        } else {
            continue;
        };
        if write_if_changed(&iml, &new)? {
            written.push(iml);
        }
    }
    Ok(())
}

/// VS Code: keep generated folders out of search and file watching.
fn vscode(root: &Path, excluded: &[String], written: &mut Vec<PathBuf>) -> Result<(), String> {
    let p = root.join(".vscode/settings.json");
    let mut j: serde_json::Value = fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| serde_json::json!({}));
    if !j.is_object() {
        return Ok(()); // a settings file with comments we can't read: leave it alone
    }
    for key in ["search.exclude", "files.watcherExclude"] {
        let entry = j.as_object_mut().expect("object").entry(key).or_insert_with(|| serde_json::json!({}));
        if let Some(o) = entry.as_object_mut() {
            for f in excluded {
                o.entry(format!("{f}/**")).or_insert(serde_json::Value::Bool(true));
            }
        }
    }
    if write_if_changed(&p, &(serde_json::to_string_pretty(&j).unwrap_or_default() + "\n"))? {
        written.push(p);
    }
    Ok(())
}

/// Exclude generated folders in the IDEs chosen in Preferences > Project Setup.
pub fn write_excludes(root: &Path, ide: &crate::application::profile::IdeProfile) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    if ide.webstorm {
        jetbrains(root, &ide.excluded_folders, &mut written)?;
    }
    if ide.vscode {
        vscode(root, &ide.excluded_folders, &mut written)?;
    }
    Ok(written)
}

/// JetBrains IDEs don't index files bigger than `idea.max.intellisense.filesize` (2500 KB by
/// default) for code insight. The engine's `cc.d.ts` is bigger, so without this WebStorm only
/// gets bare completions from the TypeScript service: no auto-import, and `update` instead of
/// `update(dt: number): void`. Raises the limit in each JetBrains settings folder under
/// `jetbrains_root` (e.g. %APPDATA%/JetBrains/WebStorm2026.2/idea.properties), keeping a backup.
/// Returns the folders changed.
pub fn raise_jetbrains_file_limit(jetbrains_root: &Path, largest_kb: u64) -> Result<Vec<PathBuf>, String> {
    const KEY: &str = "idea.max.intellisense.filesize";
    const PRODUCTS: [&str; 8] = ["WebStorm", "IntelliJIdea", "PhpStorm", "Rider", "PyCharm", "GoLand", "CLion", "RubyMine"];
    let needed = (largest_kb * 5 / 4).max(5000).div_ceil(1000) * 1000;
    let mut changed = Vec::new();
    let Ok(rd) = fs::read_dir(jetbrains_root) else { return Ok(changed) };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let is_product = PRODUCTS.iter().any(|p| name.starts_with(p)) && name.chars().any(|c| c.is_ascii_digit());
        if !is_product || !e.path().is_dir() {
            continue;
        }
        let file = e.path().join("idea.properties");
        let text = fs::read_to_string(&file).unwrap_or_else(|_| "# custom IDE properties (expand/override 'bin/idea.properties')\n".into());
        let current = text.lines().find_map(|l| l.trim().strip_prefix(KEY).and_then(|v| v.trim_start().strip_prefix('=')).and_then(|v| v.trim().parse::<u64>().ok()));
        if current.is_some_and(|c| c >= needed) {
            continue;
        }
        let backup = e.path().join("idea.properties.cocos-editor.bak");
        if file.exists() && !backup.exists() {
            fs::copy(&file, &backup).map_err(|e| e.to_string())?;
        }
        let mut lines: Vec<String> = text.lines().filter(|l| !l.trim().starts_with(KEY)).map(str::to_owned).collect();
        lines.push(format!("# Set by the Cocos-style editor: index the engine's large cc.d.ts (auto-import, completions)."));
        lines.push(format!("{KEY}={needed}"));
        write_if_changed(&file, &(lines.join("\n") + "\n"))?;
        changed.push(e.path());
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_are_added_once() {
        let root = std::env::temp_dir().join(format!("cocos-editor-rs-ide-ex-{}", std::process::id()));
        let idea = root.join(".idea");
        fs::create_dir_all(&idea).unwrap();
        fs::write(idea.join("p.iml"), "<module>\n  <component name=\"NewModuleRootManager\">\n    <content url=\"file://$MODULE_DIR$\" />\n  </component>\n</module>\n").unwrap();
        let ide = crate::application::profile::IdeProfile::default();
        let w = write_excludes(&root, &ide).unwrap();
        assert!(!w.is_empty());
        let iml = fs::read_to_string(idea.join("p.iml")).unwrap();
        assert!(iml.contains("<excludeFolder url=\"file://$MODULE_DIR$/build\" />"));
        assert!(iml.contains("</content>"));
        let vs: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join(".vscode/settings.json")).unwrap()).unwrap();
        assert_eq!(vs["search.exclude"]["build/**"], serde_json::Value::Bool(true));
        assert!(write_excludes(&root, &ide).unwrap().is_empty(), "second run changes nothing");
    }

    #[test]
    fn jetbrains_limit_raised_once_with_backup() {
        let base = std::env::temp_dir().join(format!("cocos-editor-rs-jb-{}", std::process::id()));
        let ws = base.join("WebStorm2026.2");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(base.join("consentOptions")).unwrap();
        fs::write(ws.join("idea.properties"), "# custom\nidea.max.intellisense.filesize=2500\n").unwrap();
        let changed = raise_jetbrains_file_limit(&base, 3300).unwrap();
        assert_eq!(changed, vec![ws.clone()]);
        let t = fs::read_to_string(ws.join("idea.properties")).unwrap();
        assert!(t.contains("idea.max.intellisense.filesize=5000") && !t.contains("=2500"));
        assert!(ws.join("idea.properties.cocos-editor.bak").exists());
        assert!(raise_jetbrains_file_limit(&base, 3300).unwrap().is_empty());
    }
}
