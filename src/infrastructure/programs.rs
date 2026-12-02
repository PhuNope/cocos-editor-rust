//! Starting outside programs. Web previews go to the **default web browser** (on Windows read
//! from the `http` URL association, not the `.html` file association, which is often Edge) or a
//! browser chosen in Preferences; the project opens in VS Code, WebStorm or a custom editor.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::application::build::Launcher;

pub struct SystemLauncher;

/// `C:\a\b.html` -> `file:///C:/a/b.html`.
pub fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.replace(' ', "%20").replace('#', "%23");
    if s.starts_with('/') { format!("file://{s}") } else { format!("file:///{s}") }
}

/// Split a command line into program + arguments (double quotes group words).
fn split_command(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in cmd.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(target_os = "windows")]
fn reg_value(key: &str, value: Option<&str>) -> Option<String> {
    let mut c = Command::new("reg");
    c.arg("query").arg(key);
    match value {
        Some(v) => c.args(["/v", v]),
        None => c.arg("/ve"),
    };
    let out = c.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    // "    ProgId    REG_SZ    ChromeHTML"
    text.lines().find_map(|l| l.split_once("REG_SZ").or_else(|| l.split_once("REG_EXPAND_SZ")).map(|(_, v)| v.trim().to_owned()))
}

/// The default browser's command line, with `%1` for the address (Windows).
#[cfg(target_os = "windows")]
fn default_browser_command() -> Option<String> {
    let prog_id = reg_value(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice", Some("ProgId"))
        .or_else(|| reg_value(r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice", Some("ProgId")))?;
    reg_value(&format!(r"HKCR\{prog_id}\shell\open\command"), None)
        .or_else(|| reg_value(&format!(r"HKLM\Software\Classes\{prog_id}\shell\open\command"), None))
}

fn spawn(program: &str, args: &[String]) -> Result<(), String> {
    Command::new(program).args(args).spawn().map(|_| ()).map_err(|e| format!("{program}: {e}"))
}

/// First existing path among candidates; folders are searched for a pattern (WebStorm versions).
fn find_in(dirs: &[PathBuf], dir_contains: &str, rel: &str) -> Option<PathBuf> {
    for d in dirs {
        if let Ok(rd) = std::fs::read_dir(d) {
            let mut found: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(dir_contains)))
                .map(|p| p.join(rel))
                .filter(|p| p.exists())
                .collect();
            found.sort();
            if let Some(p) = found.pop() {
                return Some(p);
            }
        }
    }
    None
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in ["", ".exe", ".cmd", ".bat"] {
            let p = dir.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_vscode() -> Option<PathBuf> {
    let mut c = Vec::new();
    if let Some(l) = env_path("LOCALAPPDATA") {
        c.push(l.join(r"Programs\Microsoft VS Code\Code.exe"));
    }
    if let Some(p) = env_path("ProgramFiles") {
        c.push(p.join(r"Microsoft VS Code\Code.exe"));
    }
    c.push(PathBuf::from("/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"));
    c.into_iter().find(|p| p.exists()).or_else(|| which("code"))
}

pub fn find_webstorm() -> Option<PathBuf> {
    if let Some(l) = env_path("LOCALAPPDATA") {
        let toolbox = l.join(r"JetBrains\Toolbox\scripts\webstorm.cmd");
        if toolbox.exists() {
            return Some(toolbox);
        }
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    for v in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = env_path(v) {
            dirs.push(p.join("JetBrains"));
            dirs.push(p);
        }
    }
    for drive in ["C", "D", "E"] {
        dirs.push(PathBuf::from(format!(r"{drive}:\Applications")));
        dirs.push(PathBuf::from(format!(r"{drive}:\Applications\JetBrains")));
    }
    find_in(&dirs, "webstorm", r"bin\webstorm64.exe").or_else(|| which("webstorm")).or_else(|| which("wstorm"))
}

impl Launcher for SystemLauncher {
    fn open(&self, path: &Path) -> Result<(), String> {
        cocos_shared::os::open_folder(path)
    }

    fn open_in_browser(&self, page: &Path, browser: &str, args: &str) -> Result<String, String> {
        let url = file_url(page);
        let browser = browser.trim().trim_matches('"');
        if !browser.is_empty() {
            let mut a = split_command(args);
            a.push(url);
            spawn(browser, &a)?;
            return Ok(browser.to_owned());
        }
        #[cfg(target_os = "windows")]
        {
            if let Some(cmd) = default_browser_command() {
                let mut parts = split_command(&cmd);
                if !parts.is_empty() {
                    let exe = parts.remove(0);
                    let mut used = false;
                    let mut a: Vec<String> = parts
                        .into_iter()
                        .map(|x| {
                            if x.contains("%1") {
                                used = true;
                                x.replace("%1", &url)
                            } else {
                                x
                            }
                        })
                        .collect();
                    if !used {
                        a.push(url.clone());
                    }
                    spawn(&exe, &a)?;
                    return Ok(exe);
                }
            }
            spawn("cmd", &["/C".into(), "start".into(), String::new(), url])?;
            Ok("system default".into())
        }
        #[cfg(target_os = "macos")]
        {
            spawn("open", &[url])?;
            Ok("system default".into())
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            spawn("xdg-open", &[url])?;
            Ok("system default".into())
        }
    }

    fn open_in_ide(&self, project: &Path, file: Option<&Path>, ide: &str, ide_path: &str, args: &str) -> Result<String, String> {
        let proj = project.to_string_lossy().to_string();
        let file_s = file.map(|f| f.to_string_lossy().to_string());
        let custom = |exe: &str| -> Result<String, String> {
            let a: Vec<String> = split_command(args)
                .into_iter()
                .map(|x| x.replace("${project}", &proj).replace("${file}", file_s.as_deref().unwrap_or("")))
                .filter(|x| !x.is_empty())
                .collect();
            spawn(exe, &a)?;
            Ok(exe.to_owned())
        };
        let vscode = || -> Option<Result<String, String>> {
            let exe = find_vscode()?;
            let mut a = vec![proj.clone()];
            if let Some(f) = &file_s {
                a.push("--goto".into());
                a.push(f.clone());
            }
            Some(run_tool(&exe, &a).map(|_| format!("VS Code ({})", exe.display())))
        };
        let webstorm = || -> Option<Result<String, String>> {
            let exe = find_webstorm()?;
            let mut a = vec![proj.clone()];
            if let Some(f) = &file_s {
                a.push(f.clone());
            }
            Some(run_tool(&exe, &a).map(|_| format!("WebStorm ({})", exe.display())))
        };
        let path = ide_path.trim().trim_matches('"');
        match ide {
            "custom" if !path.is_empty() => custom(path),
            "custom" => Err("Choose the code editor program in Preferences > Programs".into()),
            "vscode" => vscode().unwrap_or_else(|| Err("VS Code was not found; set its path in Preferences > Programs".into())),
            "webstorm" => webstorm().unwrap_or_else(|| Err("WebStorm was not found; set its path in Preferences > Programs".into())),
            _ => vscode().or_else(webstorm).unwrap_or_else(|| {
                self.open(project)?;
                Ok("file manager (no VS Code or WebStorm found)".into())
            }),
        }
    }
}

/// `.cmd` launchers need cmd.exe on Windows.
fn run_tool(exe: &Path, args: &[String]) -> Result<(), String> {
    let is_script = exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    if is_script {
        let mut a = vec!["/C".to_owned(), exe.to_string_lossy().to_string()];
        a.extend(args.iter().cloned());
        spawn("cmd", &a)
    } else {
        spawn(&exe.to_string_lossy(), args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_and_urls() {
        assert_eq!(split_command(r#""C:\Program Files\Chrome\chrome.exe" --single-argument %1"#), vec![r"C:\Program Files\Chrome\chrome.exe", "--single-argument", "%1"]);
        assert_eq!(file_url(Path::new(r"D:\My Game\index.html")), "file:///D:/My%20Game/index.html");
    }
}
