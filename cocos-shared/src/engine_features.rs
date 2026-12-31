//! Engine features: TypeScript that becomes part of the game engine's module 'cc'
//! (ScriptableObject, ISerializable, getComponent<Interface>, inspector attributes, the editor API).
//! Their single source is this crate's `engine-features/` folder. The editor writes them into a
//! custom engine (and into builds); the Dashboard writes them when it creates a custom engine.

use std::fs;
use std::path::Path;

/// The feature files, written into a custom engine's `engine-features/` folder.
pub const FEATURE_FILES: [(&str, &str); 17] = [
    ("index.ts", include_str!("../engine-features/index.ts")),
    ("InspectorAttributes.ts", include_str!("../engine-features/InspectorAttributes.ts")),
    ("EditorApi.ts", include_str!("../engine-features/EditorApi.ts")),
    ("ScriptableObject.ts", include_str!("../engine-features/ScriptableObject.ts")),
    ("Serialization.ts", include_str!("../engine-features/Serialization.ts")),
    ("ComponentQuery.ts", include_str!("../engine-features/ComponentQuery.ts")),
    ("SceneFormat.ts", include_str!("../engine-features/SceneFormat.ts")),
    ("SerializableMap.ts", include_str!("../engine-features/SerializableMap.ts")),
    ("SerializationMetadata.ts", include_str!("../engine-features/SerializationMetadata.ts")),
    ("ManagedGraph.ts", include_str!("../engine-features/ManagedGraph.ts")),
    ("ManagedNativeRuntime.ts", include_str!("../engine-features/ManagedNativeRuntime.ts")),
    ("ManagedWireGuard.ts", include_str!("../engine-features/ManagedWireGuard.ts")),
    ("ExternalReference.ts", include_str!("../engine-features/ExternalReference.ts")),
    ("SerializableEvent.ts", include_str!("../engine-features/SerializableEvent.ts")),
    ("CallableRegistry.ts", include_str!("../engine-features/CallableRegistry.ts")),
    ("ManagedEventRuntime.ts", include_str!("../engine-features/ManagedEventRuntime.ts")),
    ("README.md", include_str!("../engine-features/README.md")),
];
/// The features' API as `declare module 'cc'`, for the IDE before the engine is compiled.
pub const FEATURES_DTS: &str = include_str!("../engine-features/cc-features.d.ts");
/// A minimal engine's `package.json` / `tsconfig.json` (custom engine started from nothing).
pub const SKELETON_PACKAGE: &str = include_str!("../engine-features/package.json");
pub const SKELETON_TSCONFIG: &str = include_str!("../engine-features/tsconfig.json");
/// The line that makes the features part of module 'cc' (in `exports/base.ts`).
pub const EXPORT_LINE: &str = "export * from '../engine-features';";

/// Inside a Cocos engine the features can't import from 'cc' (that is the engine itself), so
/// their imports point at the engine's own modules.
pub fn in_engine_variant(engine: &Path, text: &str) -> String {
    if !engine.join("cocos/core").is_dir() {
        return text.to_owned();
    }
    text.replace(
        "import { Component, Node, js } from 'cc';",
        "import { js } from '../cocos/core';\nimport { Component, Node } from '../cocos/scene-graph';",
    )
    .replace("import { js } from 'cc';", "import { js } from '../cocos/core';")
}

pub(crate) fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Write the features into `engine` and re-export them from module 'cc'. Returns what changed
/// (empty: already up to date).
pub fn sync_engine_features(engine: &Path) -> Result<Vec<String>, String> {
    let mut changed = Vec::new();
    let dir = engine.join("engine-features");
    for (name, text) in FEATURE_FILES {
        let p = dir.join(name);
        let text = in_engine_variant(engine, text);
        if fs::read_to_string(&p).ok().as_deref() != Some(text.as_str()) {
            write(&p, &text)?;
            changed.push(format!("engine-features/{name}"));
        }
    }
    let base = engine.join("exports/base.ts");
    let index = engine.join("src/index.ts");
    for entry in [base, index] {
        if entry.is_file() {
            let text = fs::read_to_string(&entry).map_err(|e| e.to_string())?;
            if !text.contains(EXPORT_LINE) {
                write(&entry, &format!("{}\n// Engine features for the Rust editor.\n{EXPORT_LINE}\n", text.trim_end()))?;
                changed.push(format!("{} (re-exports engine-features)", entry.strip_prefix(engine).unwrap_or(&entry).display()));
            }
            break;
        }
    }
    Ok(changed)
}
