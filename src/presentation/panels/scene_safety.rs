//! Review changed scene files and recover unsaved snapshots without overwriting
//! source assets. Reload is a separate explicit confirmation of the review.
use crate::{application::{context::SceneComparison,scene_recovery::RecoveryListing},extension::api::{Panel,PanelEnv}};
use egui::{RichText,Ui};
use serde_json::json;

#[derive(Default)]
pub struct SceneSafetyPanel{
    comparison:Option<Result<SceneComparison,String>>,
    listing:Option<Result<RecoveryListing,String>>,
    delete_key:Option<String>,
}
impl Panel for SceneSafetyPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        ui.heading("Scene Safety");
        ui.label("Scene saves verify the loaded file revision. No automatic reload or overwrite.");
        let reason=env.ctx.scene_document_switch_reason();
        if let Some(reason)=reason{ui.label(RichText::new(reason).weak());}
        let mut refresh_after_action=false;
        let mut clear_compare=false;
        ui.add_enabled_ui(reason.is_none(),|ui|{
            if ui.button("Check All Scene Files").clicked(){env.ctx.post("check-scene-files",json!({}));}
            let rows=env.ctx.scene_document_info();
            egui::ScrollArea::vertical().id_salt("safety-open-scenes").max_height(160.).show(ui,|ui|{
                for row in rows{
                    ui.horizontal_wrapped(|ui|{
                        ui.label(row.url.as_deref().unwrap_or("Untitled"));
                        let state=RichText::new(row.disk_state.label());
                        ui.label(if row.disk_state.conflict(){state.color(egui::Color32::LIGHT_RED)}else{state.weak()});
                        if row.dirty{ui.label("*");}
                        if ui.add_enabled(row.url.is_some(),egui::Button::new("Compare")).clicked(){
                            self.comparison=Some(env.ctx.compare_scene_document(row.id));
                        }
                        if ui.button("Save As Copy").on_hover_text("Save to a new file, keeping the old disk version untouched").clicked(){
                            env.ctx.post("save-scene-document-copy",json!({"id":row.id.0}));
                            self.comparison=None;
                        }
                    });
                }
            });
            if let Some(compare)=&self.comparison{
                ui.separator();
                match compare{
                    Ok(c)=>{
                        ui.label(format!("Local: {} ({} nodes) · Disk: {} ({} nodes)",c.local_name,c.local_count,c.disk_name,c.disk_count));
                        ui.label(format!("Disk SHA {} · Added {} · Removed {} · Changed {}",c.review.disk_revision.short(),c.added,c.removed,c.changed));
                        egui::ScrollArea::vertical().id_salt("safety-compare").max_height(120.).show(ui,|ui|{
                            for row in &c.details{ui.label(row);}
                            if c.added+c.removed+c.changed>c.details.len(){ui.label("Additional differences omitted (100 row limit)");}
                        });
                        if c.review.dirty{ui.colored_label(egui::Color32::LIGHT_YELLOW,"Reload replaces this local graph and its Undo history; a recovery copy is required first.");}
                        if ui.button("Confirm Reload Disk").clicked(){
                            env.ctx.post("reload-scene-document",serde_json::to_value(&c.review).unwrap_or_default());
                            refresh_after_action=true;
                            clear_compare=true;
                        }
                    }
                    Err(error)=>{ui.colored_label(egui::Color32::LIGHT_RED,error);ui.label("If disk is missing or unreadable, use Save As Copy.");}
                }
            }
            ui.separator();ui.heading("Recovery");
            ui.label("Autosave every 30 seconds. Restore opens a new untitled document, not the original file.");
            ui.horizontal(|ui|{
                if ui.button("Capture Dirty Scenes").clicked(){env.ctx.post("capture-scene-recovery",json!({}));refresh_after_action=true;}
                if ui.button("Refresh Recovery List").clicked(){self.listing=None;}
            });
            if self.listing.is_none(){self.listing=Some(env.ctx.list_scene_recovery());}
            if let Some(list)=&self.listing{
                match list{
                    Ok(list)=>{
                        egui::ScrollArea::vertical().id_salt("safety-recovery").max_height(190.).show(ui,|ui|{
                            for record in &list.records{
                                ui.push_id(&record.key,|ui|{
                                    ui.horizontal_wrapped(|ui|{
                                        ui.label(&record.scene_name).on_hover_text(record.source_url.as_deref().unwrap_or("Untitled"));
                                        if ui.button("Restore Untitled").clicked(){env.ctx.post("restore-scene-recovery",json!({"key":record.key}));}
                                        if self.delete_key.as_deref()==Some(record.key.as_str()){
                                            if ui.button("Confirm Delete").clicked(){env.ctx.post("delete-scene-recovery",json!({"key":record.key}));self.delete_key=None;refresh_after_action=true;}
                                            if ui.button("Cancel").clicked(){self.delete_key=None;}
                                        }else if ui.button("Delete…").clicked(){self.delete_key=Some(record.key.clone());}
                                    });
                                });
                            }
                            if list.records.is_empty(){ui.label("No recovery snapshots.");}
                            for warning in &list.warnings{ui.colored_label(egui::Color32::LIGHT_RED,warning);}
                        });
                    }
                    Err(error)=>{ui.label(error);}
                }
            }
        });
        if refresh_after_action{self.listing=None;ui.ctx().request_repaint();}
        if clear_compare{self.comparison=None;}
    }
}
