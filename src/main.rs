//! Entry point. `--screenshot <file.png>`: open without focus (behind other windows on
//! Windows), draw about 120 frames, save the window as a PNG and exit.
//! `--select <node name | db://url>`: start with that selected. `--panel <id>`: open a panel.
//! `--project <folder> --engine <folder>`: what the Dashboard passes. Started without a project
//! (and not for a check), the editor starts the Dashboard instead and exits.
//! `--scene <db://assets/...scene>`: directly open that authored scene.
//! `--check-scene`: read-only startup diagnostic (no native viewport).

use std::path::PathBuf;

use cocos_editor_rs::presentation::app::{EditorApp, GateApp, LaunchOptions};

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--feature-profile-catalog"||a=="--feature-profile-plan") {
        match cocos_editor_rs::infrastructure::feature_profiles::cli(&args){Ok(report)=>println!("{report}"),Err(error)=>{eprintln!("{error}");std::process::exit(1);}}
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--feature-discovery") {
        match cocos_editor_rs::infrastructure::feature_discovery::cli(&args){Ok(report)=>println!("{report}"),Err(error)=>{eprintln!("{error}");std::process::exit(1);}}
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--event-migration") {
        match cocos_editor_rs::infrastructure::event_migration::cli(&args){
            Ok(report)=>println!("{report}"),Err(error)=>{eprintln!("{error}");std::process::exit(1);}
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--plan-shader-transfer") {
        use cocos_editor_rs::{application::{build::BuildControl, shader_transfer::TransferScope},
            infrastructure::build::shader_transfer::plan_shader_transfer};
        let result=(|| -> Result<String,String>{
            if !(5..=6).contains(&args.len()) {
                return Err("Usage: --plan-shader-transfer <delivery-dir> <trusted-sha256> <boot|package:ID> [cache-object-dir]".into());
            }
            let source=std::path::absolute(&args[2]).map_err(|e|e.to_string())?;
            let scope=if args[4]=="boot"{TransferScope::Boot}
                else if let Some(id)=args[4].strip_prefix("package:"){TransferScope::Package{id:id.into()}}
                else{return Err("Invalid transfer scope".into());};
            let cache=args.get(5).map(std::path::absolute).transpose().map_err(|e|e.to_string())?;
            let plan=plan_shader_transfer(&source,&args[3],&scope,cache.as_deref(),&BuildControl::default())?;
            serde_json::to_string(&plan).map_err(|e|e.to_string())
        })();
        match result {
            Ok(json)=>println!("{json}"),
            Err(error)=>{eprintln!("{error}");std::process::exit(1);}
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--diff-shader-delivery") {
        use cocos_editor_rs::{application::build::BuildControl, infrastructure::build::shader_delivery};
        let result = if args.len() != 6 {
            Err("Usage: --diff-shader-delivery <base-directory> <trusted-base-sha256> <target-directory> <trusted-target-sha256>".into())
        } else {
            (|| -> Result<String, String> {
                let base = std::path::absolute(&args[2]).map_err(|e| e.to_string())?;
                let target = std::path::absolute(&args[4]).map_err(|e| e.to_string())?;
                let delta = shader_delivery::compare_shader_delivery(&base, &args[3], &target, &args[5], &BuildControl::default())?;
                serde_json::to_string(&delta).map_err(|e| e.to_string())
            })()
        };
        match result {
            Ok(json) => println!("{json}"),
            Err(error) => { eprintln!("{error}"); std::process::exit(1); }
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--package-shaders" || a == "--verify-shader-delivery") {
        use cocos_editor_rs::{application::build::BuildControl, infrastructure::build::shader_delivery};
        let result = if args.len() != 4 {
            Err("Usage: --package-shaders <project> <trusted-index-sha256> | --verify-shader-delivery <directory> <trusted-manifest-sha256>".into())
        } else if args[1] == "--package-shaders" {
            shader_delivery::publish_shader_delivery(std::path::Path::new(&args[2]), &args[3], &BuildControl::default())
                .and_then(|r| serde_json::to_string(&r).map_err(|e| e.to_string()))
        } else {
            std::path::absolute(&args[2]).map_err(|e| e.to_string()).and_then(|p|
                shader_delivery::verify_shader_delivery(&p, &args[3], &BuildControl::default()))
                .and_then(|r| serde_json::to_string(&r).map_err(|e| e.to_string()))
        };
        match result {
            Ok(json) => println!("{json}"),
            Err(error) => { eprintln!("{error}"); std::process::exit(1); }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--update-ide-api") {
        cocos_editor_rs::presentation::app::update_ide_api_headless();
        return Ok(());
    }
    let panel = args.iter().position(|a| a == "--panel").and_then(|i| args.get(i + 1)).cloned();
    let select = args.iter().position(|a| a == "--select").and_then(|i| args.get(i + 1)).cloned();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let launch = LaunchOptions::from_args(&args).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    if args.iter().any(|arg| arg == "--check-scene") {
        match cocos_editor_rs::presentation::app::check_initial_scene(launch, select) {
            Ok(report) => println!("{report}"),
            Err(error) => { eprintln!("{error}"); std::process::exit(2); }
        }
        return Ok(());
    }
    if launch.project.is_none() && screenshot.is_none() {
        // Projects open from the Dashboard: start it straight away and leave.
        let dashboard = GateApp::dashboard_exe();
        if dashboard.is_file() && std::process::Command::new(&dashboard).spawn().is_ok() {
            return Ok(());
        }
        // Only when the Dashboard is missing: say where it was expected.
        let viewport = egui::ViewportBuilder::default().with_inner_size([520.0, 220.0]).with_resizable(false).with_title("Cocos-style Editor");
        let options = eframe::NativeOptions { viewport, ..Default::default() };
        return eframe::run_native("cocos-editor-rs-gate", options, Box::new(|_| Ok(Box::new(GateApp))));
    }

    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_min_inner_size([900.0, 560.0]).with_title("Cocos-style Editor (Rust)");
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native("cocos-editor-rs", options, Box::new(move |cc| Ok(Box::new(EditorApp::new(&cc.egui_ctx, screenshot, select, panel, launch)))))
}
