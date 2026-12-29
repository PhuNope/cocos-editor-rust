//! Shared editor-only controls for Hierarchy and Scene View.
use crate::application::{EditorContext,context::EditorSelectionFilter};
use egui::{RichText,Ui};
use serde_json::json;

pub(super) fn selection_filter(ui:&mut Ui,ctx:&mut EditorContext){
    let current=ctx.editor_selection_filter();
    egui::ComboBox::from_id_salt("editor-node-selection-filter")
        .selected_text(format!("Select: {}",current.label())).width(115.).show_ui(ui,|ui|{
            for f in EditorSelectionFilter::ALL{
                if ui.selectable_label(f==current,f.label()).clicked()&&f!=current{
                    ctx.post("set-editor-selection-filter",json!({"epoch":ctx.scene_document_epoch(),"filter":f.key()}));
                }
            }
        });
}

fn action(ui:&mut Ui,ctx:&mut EditorContext,enabled:bool,label:&str,message:&str,tip:&str){
    let response=ui.add_enabled(enabled,egui::Button::new(label).small()).on_hover_text(tip);
    #[cfg(test)]
    ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new(("editor-node-action",message)),response.rect));
    if response.clicked(){ctx.post(message,json!({"epoch":ctx.scene_document_epoch()}));}
}

pub(super) fn toolbar(ui:&mut Ui,ctx:&mut EditorContext,full:bool){
    selection_filter(ui,ctx);
    let selected=ctx.selection.nodes().iter().any(|id|ctx.editor_can_select(*id)&&(ctx.prefab_edit_url().is_some()||*id!=ctx.scene.root));
    let (hidden,locked)=ctx.editor_node_counts();
    if full{
        action(ui,ctx,selected,"Hide","hide-editor-selection","Hide selected editor branches (does not change Node.active)");
        action(ui,ctx,selected,"Lock","lock-editor-selection","Protect selected editor branches");
    }
    if ctx.editor_isolated(){
        action(ui,ctx,true,"Exit Isolate","clear-editor-isolate","Restore other branches; keep manual hidden/locked flags");
    }else{
        action(ui,ctx,selected,"Isolate","isolate-editor-selection","Show selected branches and their descendants only");
    }
    if full||hidden>0{action(ui,ctx,hidden>0,"Show All","show-all-editor-nodes","Clear manual editor visibility flags");}
    if full||locked>0{action(ui,ctx,locked>0,"Unlock All","unlock-all-editor-nodes","Clear manual editor lock flags");}
    if hidden+locked>0{ui.label(RichText::new(format!("{hidden} hidden · {locked} locked")).small().weak());}
}
