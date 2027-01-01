//! Native Build panel, GD15. Draft edits are inert until explicit save/queue.
use crate::application::{EditorContext,build::BuildMode,export_presets::{Catalog,Preset,JobState,Target,MAX_PRESETS}};
use std::collections::BTreeSet;
#[derive(Default)]
pub(super) struct ExportPanel{
    base:Option<Catalog>,draft:Catalog,selected:usize,new_id:String,marked:BTreeSet<String>,message:String,
    bundles:Vec<String>,
}
impl ExportPanel{
    fn reload(&mut self,ctx:&EditorContext){
        self.draft=ctx.profile.project.export_presets.clone();self.base=Some(self.draft.clone());
        self.marked.clear();self.selected=0;
        match ctx.export_bundle_config(){
            Ok(c)=>{self.bundles=vec!["main".into()];self.bundles.extend(c.bundles.into_iter().map(|b|b.id));self.message.clear();}
            Err(e)=>{self.bundles.clear();self.message=e;}
        }
    }
    pub(super) fn show(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext){
        if self.base.is_none(){self.reload(ctx);}
        egui::CollapsingHeader::new("GD15 · Export Presets & Build Queue").default_open(true).show(ui,|ui|{
            let busy=ctx.asset_identity_busy();
            let dirty=self.base.as_ref()!=Some(&self.draft);
            ui.label("Web / HTML5 · WebGL2 · managed V2. Desktop/mobile export backends are not enabled here.");
            ui.weak("Exports saved scenes and project defaults only (not unsaved edits or local input rebinds). No arbitrary game scripts. Extra packs are raw resources.");
            let clipping=ctx.build_options.feature_profile_snapshot.is_some();
            if let Some(i)=&ctx.build_options.feature_profile_snapshot{
                ui.colored_label(egui::Color32::YELLOW,format!("FC3/FC4 active: {} · preset mode must match saved profile. Verified again on worker; no fallback.",i.profile_id));
                ui.weak("Save presets BEFORE evaluating the profile. Selected Engine ESM + declarations + FC4 resource closure. Scene dependencies are kept automatically; checked extra packs preserve all members. See fc4-plan.json for reasons and measured bytes.");
            }
            ui.add_enabled_ui(!busy,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if ui.button(if dirty{"Discard Draft / Reload"}else{"Reload Presets"}).clicked(){self.reload(ctx)}
                    if ui.add_enabled(dirty,egui::Button::new("Save Presets")).clicked(){
                        match ctx.save_export_presets(self.base.as_ref().unwrap(),self.draft.clone()){
                            Ok(())=>{self.base=Some(self.draft.clone());self.message="Export presets saved".into();self.marked.retain(|id|self.draft.presets.iter().any(|p|&p.id==id));}
                            Err(e)=>self.message=e,
                        }
                    }
                });
                let scenes:Vec<_>=ctx.assets.iter().filter(|a|a.asset_type=="scene"&&!a.is_dir&&!a.editor_only).map(|a|(a.uuid.clone(),a.url.clone())).collect();
                ui.horizontal_wrapped(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.new_id).hint_text("web-release").desired_width(120.));
                    if ui.add_enabled(!scenes.is_empty()&&self.draft.presets.len()<MAX_PRESETS&&crate::application::export_presets::slug(&self.new_id)&&!self.draft.presets.iter().any(|p|p.id==self.new_id),egui::Button::new("Add Preset")).clicked(){
                        let uuid=scenes.iter().find(|(_,u)|Some(u.as_str())==ctx.scene_url.as_deref()).unwrap_or(&scenes[0]).0.clone();
                        self.draft.presets.push(Preset{id:std::mem::take(&mut self.new_id),target:Target::Webgl2,scene_uuid:uuid,mode:BuildMode::Debug,bundles:BTreeSet::new()});self.selected=self.draft.presets.len()-1;
                    }
                });
                if !self.draft.presets.is_empty(){
                    self.selected=self.selected.min(self.draft.presets.len()-1);
                    egui::ComboBox::from_id_salt("gd15-preset").selected_text(&self.draft.presets[self.selected].id).show_ui(ui,|ui|{
                        for (i,p) in self.draft.presets.iter().enumerate(){ui.selectable_value(&mut self.selected,i,&p.id);}
                    });
                    let p=&mut self.draft.presets[self.selected];
                    ui.horizontal(|ui|{ui.label("Preset ID");ui.text_edit_singleline(&mut p.id);});
                    ui.label("Saved startup scene");
                    let scene_label=scenes.iter().find(|(id,_)|id==&p.scene_uuid).map(|(_,u)|u.as_str()).unwrap_or("Missing scene");
                    egui::ComboBox::from_id_salt("gd15-scene").selected_text(scene_label).show_ui(ui,|ui|{
                        for (id,url) in &scenes{ui.selectable_value(&mut p.scene_uuid,id.clone(),url);}
                    });
                    ui.horizontal_wrapped(|ui|{ui.label("Mode");ui.radio_value(&mut p.mode,BuildMode::Debug,"Debug (uncompressed)");ui.radio_value(&mut p.mode,BuildMode::Release,"Release (compressed)");});
                    ui.label("Extra resource packs · declared dependencies included automatically");
                    let mut all=self.bundles.clone();for id in &p.bundles{if !all.contains(id){all.push(id.clone());}}
                    ui.horizontal_wrapped(|ui|{for id in all{let mut on=p.bundles.contains(&id);if ui.checkbox(&mut on,&id).changed(){if on{p.bundles.insert(id);}else{p.bundles.remove(&id);}}}});
                    if let Some(old)=self.base.as_ref().and_then(|b|b.presets.iter().find(|old|old.id==p.id)){
                        if old!=p{ui.weak(format!("Saved → Draft: {:?} → {:?}; scene {} → {}; bundle set {:?} → {:?}",old.mode,p.mode,old.scene_uuid,p.scene_uuid,old.bundles,p.bundles));}
                    }else{ui.weak("New / renamed preset, not yet saved.");}
                    if ui.button("Audit Resource Packs").clicked(){
                        self.message=match ctx.export_bundle_config().and_then(|cfg|crate::application::asset_bundles::build_report(ctx.assets_repo(),&cfg)).and_then(|report|crate::application::export_presets::plan_packs(&report,&p.bundles)){
                            Ok(plan)=>format!("Packs: {:?}; {} files · {} source bytes · {} scripts excluded (runtime bytes measured on build)",plan.included,plan.assets,plan.source_bytes,plan.skipped_scripts),
                            Err(e)=>e,
                        };
                    }
                    if ui.button("Remove Preset (keep outputs)").clicked(){self.marked.remove(&p.id);self.draft.presets.remove(self.selected);self.selected=0;}
                }
                ui.separator();
                ui.label("Queue saved presets in listed order");
                for p in &ctx.profile.project.export_presets.presets{
                    let mut on=self.marked.contains(&p.id);
                    if ui.checkbox(&mut on,format!("{} · {:?}",p.id,p.mode)).changed(){if on{self.marked.insert(p.id.clone());}else{self.marked.remove(&p.id);}}
                }
                let can_queue=self.base.as_ref()==Some(&self.draft)&&!self.marked.is_empty();
                if ui.add_enabled(can_queue,egui::Button::new(if clipping{"Build Clipped Selected Presets"}else{"Build Selected Presets"})).clicked(){
                    let ids:Vec<_>=ctx.profile.project.export_presets.presets.iter().filter(|p|self.marked.contains(&p.id)).map(|p|p.id.clone()).collect();
                    match ctx.queue_exports(&ids){Ok(())=>self.message="Export queue started".into(),Err(e)=>self.message=e}
                }
                if dirty{ui.weak("Save or discard the draft before starting a build.");}
            });
            if !self.message.is_empty(){ui.label(&self.message);}
            let mut cancel=None;let mut folder=None;let mut launch=None;
            for (i,row) in ctx.export_history.iter().enumerate(){
                ui.group(|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ui.strong(format!("{} · {:?}",row.preset.id,row.state));
                        if row.state==JobState::Queued&&ui.small_button("Cancel queued").clicked(){cancel=Some(i)}
                        if row.state==JobState::Running{
                            if let Some(stage)=ctx.build_stage(){ui.label(stage.label());}
                        }
                        if let Some(out)=&row.output{
                            if ui.small_button("Open output").clicked(){folder=Some(out.clone());}
                            if row.state==JobState::Complete&&ui.add_enabled(!busy,egui::Button::new("Launch Web (local)")).clicked(){if let Some(sha)=&row.receipt_sha256{launch=Some((out.clone(),sha.clone()));}}
                        }
                    });
                    ui.small(&row.message);
                });
            }
            if let Some(i)=cancel{ctx.cancel_queued_export(i);}
            if let Some(p)=folder{ctx.open_path(&p);}
            if let Some((p,sha))=launch{match crate::infrastructure::build::launch(&p,&sha){Ok(())=>self.message="Local server started in a separate console. Close it or Ctrl+C to stop.".into(),Err(e)=>self.message=e}}
            if ctx.export_history.iter().any(|r|r.state==JobState::Running)&&ui.button("Cancel export queue").clicked(){ctx.cancel_build();}
        });
    }
}
