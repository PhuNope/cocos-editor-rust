//! Native scene tabs use the document registry; no second graph or undo stack.
use crate::application::EditorContext;
use crate::application::context::SceneCloseDecision;
use egui::{Context, Id, Ui};
use serde_json::json;

pub(super) fn show(ui:&mut Ui, ctx:&mut EditorContext) {
    let reason=ctx.scene_document_switch_reason();
    let rows=ctx.scene_document_info();
    ui.add_enabled_ui(reason.is_none(), |ui| {
        egui::ScrollArea::horizontal().id_salt("scene-document-tabs")
            .auto_shrink([false,true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for row in &rows {
                        ui.push_id(("scene-document",row.id.0),|ui|{
                            let label=row.url.as_deref().and_then(|u|u.rsplit('/').next())
                                .map(str::to_owned).unwrap_or_else(||format!("Untitled {}",row.id.0));
                            let label=format!("{}{}{}",label,if row.dirty {" *"}else{""},if row.disk_state.conflict(){" !"}else{""});
                            let tab=ui.selectable_label(row.active,label)
                                .on_hover_text(row.url.as_deref().unwrap_or("Unsaved scene document"));
                            #[cfg(test)]
                            ui.ctx().data_mut(|d|d.insert_temp(Id::new(("scene-tab-test",row.id.0)),tab.rect));
                            if tab.clicked()&&!row.active {ctx.post("activate-scene-document",json!({"id":row.id.0}));}
                            tab.context_menu(|ui|{
                                if ui.button("Close").clicked(){ctx.post("close-scene-document",json!({"id":row.id.0}));ui.close();}
                                if ui.add_enabled(rows.len()>1,egui::Button::new("Close Others")).clicked(){ctx.post("close-other-scenes",json!({"id":row.id.0}));ui.close();}
                            });
                            if ui.small_button("×").on_hover_text("Close scene document").clicked(){
                                ctx.post("close-scene-document",json!({"id":row.id.0}));
                            }
                            ui.separator();
                        });
                    }
                    if ui.button("+").on_hover_text("New Scene (Ctrl+N)").clicked(){ctx.post("load-empty-scene",json!({}));}
                });
            });
    });
}

/// Only this modal is drawn during a close decision. Underlying Scene,
/// hierarchy, palette and shortcuts cannot process stale pointer/key actions.
pub(super) fn close_dialog(gui:&Context,ctx:&mut EditorContext) {
    let Some(prompt)=ctx.pending_scene_close() else {return};
    let escape=gui.input_mut(|i| i.consume_key(egui::Modifiers::NONE,egui::Key::Escape));
    let mut decision=escape.then_some(SceneCloseDecision::Cancel);
    let modal=egui::Modal::new(Id::new("scene-document-close-confirmation")).show(gui,|ui|{
        ui.set_max_width((gui.content_rect().width()-48.).clamp(180.,480.));
        ui.heading(if prompt.quitting {"Quit Editor?"} else {"Close scene documents?"});
        let dirty=prompt.documents.iter().filter(|d|d.dirty).count();
        ui.label(format!("{} scene document(s), {dirty} with unsaved changes:",prompt.documents.len()));
        if let Some(error)=&prompt.error {ui.colored_label(egui::Color32::LIGHT_RED,error);}
        egui::ScrollArea::vertical().max_height((gui.content_rect().height()-180.).clamp(60.,240.)).show(ui,|ui|{
            for doc in &prompt.documents {
                let name=doc.url.clone().unwrap_or_else(||format!("Untitled {}",doc.id.0));
                ui.label(format!("{name}{}",if doc.dirty {" *"}else{""}));
            }
        });
        ui.label("Save writes each dirty scene. Discard permanently drops its unsaved edits.");
        ui.horizontal_wrapped(|ui|{
            let save=ui.button(if prompt.quitting {"Save & Quit"}else{"Save & Close"});
            let discard=ui.button(if prompt.quitting {"Discard & Quit"}else{"Discard & Close"});
            let cancel=ui.button("Cancel");
            #[cfg(test)]
            ui.ctx().data_mut(|d|{
                d.insert_temp(Id::new("scene-close-test-save"),save.rect);
                d.insert_temp(Id::new("scene-close-test-discard"),discard.rect);
                d.insert_temp(Id::new("scene-close-test-cancel"),cancel.rect);
            });
            if save.clicked(){decision=Some(SceneCloseDecision::Save);}
            if discard.clicked(){decision=Some(SceneCloseDecision::Discard);}
            if cancel.clicked(){decision=Some(SceneCloseDecision::Cancel);}
        });
    });
    if modal.should_close() && decision.is_none(){decision=Some(SceneCloseDecision::Cancel);}
    if let Some(decision)=decision {
        let value=match decision{SceneCloseDecision::Save=>"save",SceneCloseDecision::Discard=>"discard",SceneCloseDecision::Cancel=>"cancel"};
        ctx.post("resolve-scene-close",json!({"token":prompt.token,"decision":value}));
        gui.request_repaint();
    }
}
