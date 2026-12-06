//! Build Window delivery operations. All disk verification runs on BuildJob.
use egui::{RichText, Ui};
use crate::application::{EditorContext, semantic_generation::valid_fingerprint,
    shader_delivery::{ShaderDeliveryReport, ShaderDeliveryDelta, ShaderDeliveryAction},
    shader_transfer::{ShaderTransferPlan, TransferScope}};

#[derive(Default)]
pub(super) struct DeliveryPanel {
    base_dir: String,
    base_sha: String,
    target_sha: String,
    filter: String,
    page: usize,
    transfer_scope: TransferScope,
    cache_dir: String,
}

impl DeliveryPanel {
    pub(super) fn show(&mut self, ui: &mut Ui, ctx: &mut EditorContext, enabled: bool) {
        ui.collapsing("Shader Delivery / Delta", |ui| {
            ui.label("Packages the last verified shader publication, not unsaved scene or recipe changes.");
            ui.label("Archive the previous delivery directory and record its trusted digest before replacing it.");
            if ui.add_enabled(enabled && ctx.has_shader_batch_receipt(), egui::Button::new("Package Verified Shaders")).clicked() {
                ctx.start_shader_delivery_package();
            }
            if !ctx.has_shader_batch_receipt() { ui.label("Compile shader batches first."); }
            ui.separator();
            ui.strong("Compare archived delivery with current project delivery");
            ui.add_enabled_ui(enabled, |ui| {
                ui.label("Archived delivery directory (absolute)");
                ui.add(egui::TextEdit::singleline(&mut self.base_dir).desired_width(f32::INFINITY).char_limit(4096));
                ui.label("Trusted archive manifest SHA-256");
                ui.add(egui::TextEdit::singleline(&mut self.base_sha).desired_width(f32::INFINITY).char_limit(64));
                ui.label("Trusted current manifest SHA-256");
                ui.add(egui::TextEdit::singleline(&mut self.target_sha).desired_width(f32::INFINITY).char_limit(64));
                let latest = ctx.last_build.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.shader_delivery.as_ref());
                if let Some(report)=latest {
                    if ui.button("Use latest published delivery digest").clicked() {
                        self.target_sha=report.manifest_sha256.clone();
                    }
                }
                let path=std::path::PathBuf::from(self.base_dir.trim());
                let valid=path.is_absolute()&&valid_fingerprint(&self.base_sha)&&valid_fingerprint(&self.target_sha);
                if ui.add_enabled(valid, egui::Button::new("Compare Verified Deliveries")).clicked() {
                    ctx.start_shader_delivery_compare(path,self.base_sha.clone(),self.target_sha.clone());
                }
            });
            ui.separator();
            ui.strong("Scoped shader transfer");
            ui.add_enabled_ui(enabled, |ui| {
                ui.label("Uses trusted current manifest SHA-256 above. Only required package objects are counted.");
                let mut boot=matches!(self.transfer_scope,TransferScope::Boot);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut boot,true,"Boot");
                    ui.radio_value(&mut boot,false,"Package");
                });
                if boot { self.transfer_scope=TransferScope::Boot; }
                else if matches!(self.transfer_scope,TransferScope::Boot) { self.transfer_scope=TransferScope::Package{id:String::new()}; }
                if let TransferScope::Package{id}=&mut self.transfer_scope {
                    ui.add(egui::TextEdit::singleline(id).hint_text("Exact package ID").char_limit(128));
                }
                ui.label("Cache objects directory (absolute; blank = cold cache)");
                ui.add(egui::TextEdit::singleline(&mut self.cache_dir).desired_width(f32::INFINITY).char_limit(4096));
                let cache_dir=(!self.cache_dir.trim().is_empty()).then(||std::path::PathBuf::from(self.cache_dir.trim()));
                let action=ShaderDeliveryAction::Transfer { target_sha256:self.target_sha.clone(),
                    scope:self.transfer_scope.clone(),cache_dir };
                if ui.add_enabled(action.validate().is_ok(),egui::Button::new("Plan Scoped Transfer")).clicked() {
                    ctx.start_shader_delivery_action(action);
                }
            });
            let mut open=None;
            if let Some(Ok(report))=&ctx.last_build {
                if let Some(delivery)=&report.shader_delivery {
                    self.show_report(ui,delivery);
                    if ui.button("Open delivery folder").clicked() { open=Some(delivery.out_dir.clone()); }
                } else if let Some(delta)=&report.shader_delivery_delta {
                    show_delta(ui,delta);
                } else if let Some(plan)=&report.shader_transfer {
                    show_transfer(ui,plan);
                }
                if report.shader_delivery.is_some()||report.shader_delivery_delta.is_some()||report.shader_transfer.is_some() {
                    for warning in &report.warnings {
                        ui.colored_label(crate::presentation::theme::palette(ui).warn,warning);
                    }
                }
            }
            if let Some(path)=open { ctx.open_path(&path); }
        });
    }

    fn show_report(&mut self, ui:&mut Ui, report:&ShaderDeliveryReport) {
        ui.separator();
        ui.strong("Verified delivery publication");
        ui.label(format!("{} packages · {} boot groups / {} total · {} unique objects · {}",
            report.package_count,report.boot_group_count,report.group_count,report.unique_object_count,bytes(report.unique_bytes)));
        ui.label("Manifest SHA-256 (record independently for future verification)");
        ui.label(RichText::new(&report.manifest_sha256).monospace().small());
        if ui.button("Copy manifest digest").clicked() { ui.ctx().copy_text(report.manifest_sha256.clone()); }
        if ui.text_edit_singleline(&mut self.filter).changed() { self.page=0; }
        let filter=self.filter.to_lowercase();
        let visible:Vec<_>=report.packages.iter().filter(|p|p.id.to_lowercase().contains(&filter)).collect();
        super::page_controls(ui,"delivery-packages",&mut self.page,visible.len(),20);
        for p in visible.into_iter().skip(self.page*20).take(20) {
            ui.push_id(&p.id, |ui| {
                ui.collapsing(format!("{} · {} · {}",p.id,p.phase,bytes(p.unique_bytes)), |ui| {
                    ui.label(format!("{} direct / {} required groups · {} objects",p.direct_group_count,p.required_group_count,p.object_count));
                    ui.label(format!("Dependencies: {}",if p.dependencies.is_empty() {"None".into()}else{p.dependencies.join(", ")}));
                    ui.label(RichText::new(&p.manifest_sha256).monospace().small());
                });
            });
        }
        ui.label("Package payload sizes include dependencies; do not sum them as unique global bytes.");
    }
}
fn bytes(n:u64)->String { format!("{n} B ({:.2} KiB)",n as f64/1024.0) }

fn show_delta(ui:&mut Ui,delta:&ShaderDeliveryDelta) {
    ui.separator();
    ui.strong("Verified delta plan");
    ui.label(format!("Base: {}",delta.base_manifest_sha256));
    ui.label(format!("Target: {}",delta.target_manifest_sha256));
    ui.label(format!("Download: {} objects · {}",delta.download_objects.len(),bytes(delta.download_bytes)));
    ui.label(format!("Global manifest transfer: {}",bytes(delta.target_manifest_bytes)));
    ui.label(format!("Reuse: {} objects · {}",delta.reused_objects.len(),bytes(delta.reused_bytes)));
    ui.label(format!("Obsolete (advisory): {} objects",delta.obsolete_objects.len()));
    let total=delta.download_bytes.saturating_add(delta.reused_bytes);
    if total>0 {
        ui.add(egui::ProgressBar::new(delta.reused_bytes as f32/total as f32).text("Reusable object bytes"));
    }
    for (label,ids) in [("Added packages",&delta.added_packages),("Changed packages",&delta.changed_packages),("Removed packages",&delta.removed_packages)] {
        ui.collapsing(format!("{label} ({})",ids.len()),|ui| {
            for id in ids { ui.label(id); }
        });
    }
    ui.label("No download, deletion or runtime activation is performed.");
}

fn show_transfer(ui:&mut Ui,plan:&ShaderTransferPlan) {
    ui.separator();
    ui.strong("Scoped transfer plan (verified cache snapshot)");
    ui.label(RichText::new(&plan.manifest_sha256).monospace().small());
    ui.label(format!("{} packages · {} groups",plan.packages.len(),plan.groups.len()));
    ui.label(format!("Download: {} objects · {}",plan.download_objects.len(),bytes(plan.download_bytes)));
    ui.label(format!("Reuse: {} objects · {}",plan.reused_objects.len(),bytes(plan.reused_bytes)));
    ui.label(format!("Global manifest transfer (conservative): {}",bytes(plan.global_manifest_bytes)));
    ui.label(format!("Invalid cache objects (included in download): {}",plan.invalid_cache_objects.len()));
    let total=plan.download_bytes.saturating_add(plan.reused_bytes);
    if total>0 {
        ui.add(egui::ProgressBar::new(plan.reused_bytes as f32/total as f32).text("Verified reusable object bytes"));
    }
    ui.collapsing("Required packages (with dependencies)",|ui|{for id in &plan.packages{ui.label(id);}});
    ui.label("No audit objects, network compression, downloads, deletion or runtime activation modeled.");
}
