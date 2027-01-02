//! BF0: read-only capability panel, under Addressables Settings. No unsaved
//! or saved feature policies in this phase; Build merely links to this view.
use crate::domain::bundle_feature_stripping::{self as bf,Capability,Inventory,Target};
#[derive(Default)]
pub(crate) struct CapabilityView{query:String,section:u8,show_anchors:bool,show_boundaries:bool}
fn color(status:Capability)->egui::Color32{match status{Capability::Resident=>egui::Color32::from_rgb(105,205,180),Capability::LazyCandidate=>egui::Color32::from_rgb(233,192,108),Capability::Unsupported=>egui::Color32::GRAY}}
pub(crate) fn disabled_target(ui:&mut egui::Ui,target:&Target)->egui::Response{
    let label=format!("{}  ·  {}",target.id,if target.status=="audit-only"{"Inventory only"}else{"Unsupported"});
    ui.add_enabled(false,egui::Button::new(label)).on_disabled_hover_text(&target.tooltip)
}
fn targets(ui:&mut egui::Ui,r:&Inventory){
    ui.horizontal_wrapped(|ui|{for t in &r.targets{disabled_target(ui,t);}});
    ui.weak("Only HTML/WebGL2 is being audited. Bundle Lazy execution is disabled on every target until BF3/BF4.");
    ui.horizontal_wrapped(|ui|{ui.label("Current: Project Clipped (FC3)");ui.add_enabled(false,egui::Button::new("Bundle Lazy")).on_disabled_hover_text("BF0 recognizes source candidates only. BF2/BF3/BF4 must prove split ESM and initialization.");});
}
fn feature_state(ui:&mut egui::Ui,status:Capability,reason:&str){
    ui.colored_label(color(status),status.label());
    ui.add_enabled(false,egui::Button::new("Bundle Lazy")).on_disabled_hover_text(format!("{}\n{}",reason,status.disabled_reason()));
}
impl CapabilityView{
    pub(crate) fn show(&mut self,ui:&mut egui::Ui){
        ui.collapsing("Settings / Engine Features (BF0)",|ui|{
            let r=match bf::embedded(){Ok(r)=>r,Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,e);return}};
            ui.weak("Authoritative Addressables location. BF0 source inventory only; no saved Include/Strip/Force Boot settings yet.");
            ui.label(format!("ccbuild {}  ·  TypeScript {}  ·  {} source files / {} boot closure",r.toolchain.ccbuild,r.toolchain.typescript,r.stats.source_files,r.stats.boot_source_files));
            ui.weak(format!("{} static edges · {} source SCCs · {} type edges · {} dynamic edges",r.stats.static_edges,r.stats.cycle_groups,r.stats.type_edges,r.stats.dynamic_edges));
            ui.small(format!("Source SHA-256: {}",r.source_sha256));
            targets(ui,r);
            ui.horizontal_wrapped(|ui|{ui.selectable_value(&mut self.section,0,"Logical features");ui.selectable_value(&mut self.section,1,"Compiler features");ui.selectable_value(&mut self.section,2,"Source modules");
                ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Search feature or module"));if ui.button("Copy source inventory JSON").clicked(){ui.ctx().copy_text(bf::SOURCE_JSON.into());}});
            let query=self.query.to_ascii_lowercase();let matches=|id:&str|id.to_ascii_lowercase().contains(&query);
            egui::ScrollArea::vertical().id_salt("bf0-feature-list").max_height(340.).show(ui,|ui|{
                match self.section{
                    0=>for f in r.logical.iter().filter(|f|matches(&f.id)){ui.group(|ui|{ui.horizontal_wrapped(|ui|{ui.strong(&f.id);feature_state(ui,f.status,&f.reason);});
                        ui.small(format!("Compiler: {} · Requires: {}",if f.compiler_features.is_empty(){"—".into()}else{f.compiler_features.join(", ")},if f.requires.is_empty(){"—".into()}else{f.requires.join(", ")}));ui.weak(&f.reason);});},
                    1=>for f in r.compiler.iter().filter(|f|matches(&f.id)){ui.group(|ui|{ui.horizontal_wrapped(|ui|{ui.strong(&f.id);feature_state(ui,f.status,&f.reason);});
                        ui.small(format!("Feature units: {} · dependent assets: {} · byte estimate: unknown",f.units.join(", "),f.dependent_assets.len()));ui.weak(&f.reason);
                        if !f.blockers.is_empty(){ui.small(format!("Admission work: {}",f.blockers.join(", ")));}});},
                    _=>for m in r.modules.iter().filter(|m|matches(&m.id)||matches(&m.entry)){ui.group(|ui|{ui.strong(&m.id);ui.small(&m.entry);
                        ui.label(format!("{} sources · {} resident overlap · {} exclusive · {} unresolved static",m.source_count,m.boot_overlap_count,m.exclusive_source_count,m.unresolved_static));
                        ui.weak(format!("Native/WASM boundaries: {} · dynamic imports: {}",m.external_native_or_wasm,m.dynamic_imports));
                        if !m.static_unit_dependencies.is_empty(){ui.small(format!("Static feature unit deps: {}",m.static_unit_dependencies.join(", ")));}
                        for p in &m.boot_witness_paths{ui.small(format!("Boot reach: {}",p.path.join(" → ")));}
                        for w in &m.witnesses{ui.small(format!("{}: {}:{} ({})",w.kind,w.path,w.line,w.scope));}});},
                }
            });
            ui.checkbox(&mut self.show_boundaries,"Show external / virtual / unresolved boundaries");
            if self.show_boundaries{for b in &r.boundaries{ui.small(format!("{} · {} · {} edges / {} boot · {}:{}{}",b.resolution,b.specifier.as_deref().unwrap_or("<computed>"),b.edges,b.boot_edges,b.first_witness.path,b.first_witness.line,b.locked_version.as_ref().map(|v|format!(" · lock {v}")).unwrap_or_default()));}}
            ui.checkbox(&mut self.show_anchors,"Show initialization / registration source anchors");
            if self.show_anchors{for a in &r.anchors{ui.small(format!("{} — {}:{}",a.label,a.path,a.line));}}
            ui.weak("No optimized byte estimates or runtime activation claim. Unknown source boundaries remain blocking evidence for later phases.");
        });
    }
}
pub(crate) fn show_build_summary(ui:&mut egui::Ui,ctx:&mut crate::application::EditorContext){
    ui.collapsing("Bundle Engine Features (BF0, read-only)",|ui|{
        match bf::embedded(){Ok(r)=>targets(ui,r),Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,e);}}
        if ui.button("Open Addressables Settings").clicked(){ctx.post("open-panel",serde_json::json!({"panel":"addressables"}));}
    });
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn bf0_target_widgets_are_really_disabled(){
    let gui=egui::Context::default();let r=bf::embedded().unwrap();let mut count=0;
    let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1400.,700.))),..Default::default()},|ui|{
        for t in &r.targets{let response=disabled_target(ui,t);assert!(!response.enabled());assert!(!t.tooltip.is_empty());count+=1;}
    });out.textures_delta.clear();assert_eq!(count,9);
 }
}
