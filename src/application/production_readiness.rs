//! GD19: explicit project readiness snapshot. No claim of a runtime/device pass
//! from a successful static audit. The detached export scan never starts code,
//! never creates a directory, and does not prescribe an automatic deployment.
use super::{
    EditorContext, build::{BuildControl, BuildMode},
    export_presets::{JobState, Preset}, profile::ProjectProfile,
    project_health,
};
use crate::domain::asset::AssetTypeTable;
use serde::Serialize;
use std::{collections::BTreeMap,path::PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all="kebab-case")]
pub(crate) enum State {
    InScope, Unqualified, Unavailable, Missing, Invalid, Stale, Consistent, SessionMatched,
}
impl State {
    pub(crate) fn label(self)->&'static str {
        match self {
            Self::InScope=>"In scope", Self::Unqualified=>"Needs qualification",
            Self::Unavailable=>"Unavailable", Self::Missing=>"Missing", Self::Invalid=>"Blocked",
            Self::Stale=>"Stale", Self::Consistent=>"Consistent (unanchored)",
            Self::SessionMatched=>"Matches this session's publication",
        }
    }
    pub(crate) fn blocked(self)->bool { matches!(self, Self::Missing|Self::Invalid|Self::Stale) }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Capability {
    pub id:&'static str, pub state:State, pub detail:&'static str,
}
fn capabilities()->Vec<Capability>{
    let native=cfg!(all(windows,target_arch="x86_64",target_env="msvc"));
    vec![
        Capability{id:"windows-editor-host",state:if native{State::InScope}else{State::Unavailable},detail:
            "Windows x64 MSVC Editor is the active host target. This only identifies the running build target, not actual native UI/CI acceptance."},
        Capability{id:"editor-authoring",state:State::InScope,detail:"Scene, asset, inspector, animation, rendering and editor tools. Check Project Health; a scan is not evidence that each authoring workflow was exercised."},
        Capability{id:"managed-webgl2",state:State::InScope,detail:"GD15 saved-scene export, managed V2 supported component profiles only. Per-preset receipt audit below does not start a browser."},
        Capability{id:"native-gui-runtime",state:State::Unqualified,detail:"Requires actual Windows UI, Game View, Play/Stop, frame and input verification on the exact Editor/Engine revision. This audit does not attest CI results."},
        Capability{id:"engine-provenance",state:State::Unqualified,detail:"GD15 receipt records artifact, source and settings digests, not a signed Engine revision or a verified native-device run."},
        Capability{id:"physical-peripherals",state:State::Unqualified,detail:"Physical display, controller and audio-device checks require hardware acceptance."},
        Capability{id:"other-editor-hosts",state:State::Unavailable,detail:"Linux/macOS Editor acceptance deferred by Windows-first policy; Engine target policy independent."},
        Capability{id:"native-mobile-exports",state:State::Unavailable,detail:"The managed GD15 preset packager exposes WebGL2 only; no native/mobile export qualification asserted."},
        Capability{id:"arbitrary-runtime-scripts",state:State::Unavailable,detail:"GD15 managed export does not execute arbitrary user scripts or activate raw extra resource packs. Use external IDE for script authoring."},
        Capability{id:"production-deployment-signing",state:State::Unavailable,detail:"Local development launcher and SHA-256 inventory are not a signed release or production HTTP deployment. Deployment is an explicit separate workflow."},
    ]
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExportEvidence {
    pub preset:Preset,
    pub state:State,
    pub detail:String,
    pub receipt_sha256:Option<String>,
    pub source_sha256:Option<String>,
    pub settings_sha256:Option<String>,
    pub bytes:Option<u64>,
    pub files:Option<usize>,
}
impl ExportEvidence {
    pub(crate) fn new(preset:Preset,state:State,detail:impl Into<String>)->Self {
        Self{preset,state,detail:detail.into(),receipt_sha256:None,source_sha256:None,settings_sha256:None,bytes:None,files:None}
    }
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Evidence {
    pub exports:Vec<ExportEvidence>,
    pub input_problem:Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Report {
    pub version:u32,
    pub health:project_health::Report,
    pub capabilities:Vec<Capability>,
    pub evidence:Evidence,
    pub overall:&'static str,
    pub next_actions:Vec<&'static str>,
}
impl Report {
    pub(crate) fn from_snapshot(health:project_health::Report,evidence:Evidence)->Self {
        let mut next_actions=Vec::new();
        let health_blocked=health.structural.blocked()||health.items.iter().any(|i|i.level=="error");
        let export_blocked=evidence.input_problem.is_some()||evidence.exports.iter().any(|e|e.state.blocked());
        let release=evidence.exports.iter().any(|e|e.preset.mode==BuildMode::Release);
        if health_blocked||health.omitted>0||health.items.iter().any(|i|matches!(i.level.as_str(),"warning"|"warn")){
            next_actions.push("Review Project Health findings, reconcile unsaved/conflicting scenes and choose a valid startup scene.");
        }
        if !release {next_actions.push("Create an explicit saved Release WebGL2 preset in Build.");}
        if export_blocked {next_actions.push("Review stale, missing or invalid preset evidence; rebuild explicitly in Build.");}
        if evidence.exports.iter().any(|e|e.state==State::Consistent) {
            next_actions.push("Unanchored receipts only prove internal consistency. Rebuild from trusted sources or compare with a trusted publication receipt.");
        }
        next_actions.push("Run the exact Windows ZIP / paired Engine native interaction and managed browser Play/Stop qualification; inspect real results.");
        next_actions.push("Verify physical monitor, input and audio hardware where applicable. Review trusted deployment/signing separately.");
        let overall=if health_blocked||export_blocked{"blocked"}
            else if health.omitted>0||!release{"incomplete-evidence"}else{"awaiting-runtime-and-device-qualification"};
        Self{version:1,health,capabilities:capabilities(),evidence,overall,next_actions}
    }
    pub(crate) fn json(&self)->Result<String,String>{serde_json::to_string_pretty(self).map_err(|e|e.to_string())}
}

/// Immutable input for background receipt verification. This is deliberately
/// detached from live Rc UI state. Engine/runtime are never invoked.
pub(crate) struct Request {
    pub root:PathBuf,
    pub asset_types:AssetTypeTable,
    pub profile:ProjectProfile,
    pub expected:BTreeMap<String,String>,
}
pub(crate) fn capture(ctx:&EditorContext)->Result<(project_health::Report,Request),String>{
    if ctx.asset_identity_busy()||ctx.prefab_edit_url().is_some(){
        return Err("Exit Prefab Stage and stop runtime/build/package work before the read-only audit".into());
    }
    let root=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned()))
        .ok_or("Project filesystem unavailable")?;
    let profile=ctx.profile.project.clone();
    profile.export_presets.validate()?;
    let expected=ctx.export_history.iter().filter(|r|!r.archived&&r.state==JobState::Complete&&profile.export_presets.presets.contains(&r.preset))
        .filter_map(|r|r.receipt_sha256.clone().map(|sha|(r.preset.id.clone(),sha))).collect();
    let health=project_health::audit(ctx)?;
    Ok((health,Request{root,asset_types:ctx.asset_types.clone(),profile,expected}))
}
pub(crate) fn inspect(health:project_health::Report,request:Request,control:&BuildControl)->Result<Report,String>{
    let evidence=crate::infrastructure::build::inspect_exports(request,control)?;
    control.checkpoint()?;
    Ok(Report::from_snapshot(health,evidence))
}
