//! Overlay for registered menu actions and typed project assets.
//! The shell owns ephemeral search/focus state; the application owns dispatch.
use std::collections::BTreeSet;
use egui::{Context,Id,Key,Modifiers};
use crate::application::{EditorContext,UiRequest,messages::MessageRouter,palette::{self,PaletteEntry,PaletteMode}};
use crate::extension::registry::Registries;

const SEARCH_ID: &str="editor-command-palette-search";
const LIMIT:usize=80;

#[derive(Default)]
struct Keys {escape:bool,enter:bool,up:bool,down:bool,page_up:bool,page_down:bool}

#[derive(Default)]
pub(super) struct PaletteWindow {
    mode:Option<PaletteMode>,
    query:String,
    selected:Option<String>,
    initial_focus:bool,
    keys:Keys,
}

fn action_disabled(ctx:&EditorContext,message:&str)->Option<String> {
    if message=="close-active-scene" && ctx.prefab_edit_url().is_some(){return None;}
    if matches!(message,"load-empty-scene"|"open-scene"|"save-all-scenes"|"close-active-scene"|"close-other-scenes"|"reopen-closed-scene") {
        if message=="reopen-closed-scene" && !ctx.has_recently_closed_scene() { return Some("No closed scene".into()); }
        return ctx.scene_document_switch_reason().map(str::to_owned);
    }
    if message=="edit-prefab" { return palette::scene_switch_reason(ctx); }
    if matches!(message,"save-prefab-edit"|"exit-prefab-edit") && ctx.prefab_edit_url().is_none() {return Some("No prefab stage open".into());}
    if (ctx.playing || ctx.runtime_reserved() || ctx.build_busy() || ctx.packages_busy())
        && !matches!(message,"open-panel"|"close-panel"|"stop-preview") {
        return Some("Stop Play/build/package operation first".into());
    }
    let reason=match message {
        "undo" if !ctx.history.can_undo()=>Some("Nothing to undo"),
        "redo" if !ctx.history.can_redo()=>Some("Nothing to redo"),
        "remove-node"|"duplicate-node"|"copy-node"|"cut-node" if ctx.selected_roots().is_empty()=>Some("Select a node first"),
        _=>None
    };
    reason.map(str::to_owned)
}

fn commands(ctx:&EditorContext,reg:&Registries,router:&MessageRouter)->Vec<PaletteEntry> {
    let mut seen=BTreeSet::new();
    reg.menus.iter().filter(|m|router.has(&m.message)
        && !matches!(m.message.as_str(),"command-palette"|"quick-open"))
        .filter_map(|m| {
            let disabled=if m.message=="open-panel" && m.args.get("panel").and_then(serde_json::Value::as_str)
                .is_some_and(|id|reg.panel(id).is_none()) {Some("Panel is unavailable".into())}
                else {action_disabled(ctx,&m.message)};
            let e=PaletteEntry {label:m.label.clone(),detail:m.path.clone(),kind:"command".into(),
                shortcut:ctx.keymap.key_for(&m.message,&m.args).map(|s|super::menus::pretty_shortcut(&s)),
                message:m.message.clone(),args:m.args.clone(),disabled,recent_rank:None};
            seen.insert(e.key()).then_some(e)
        }).collect()
}

impl PaletteWindow {
    pub(super) fn is_open(&self)->bool {self.mode.is_some()}
    #[cfg(test)]
    pub(super) fn selected_key(&self)->Option<&str>{self.selected.as_deref()}

    pub(super) fn receive_requests(&mut self,ctx:&mut EditorContext,gui:&Context) {
        let mut keep=vec![];
        for request in std::mem::take(&mut ctx.ui_requests) {
            match request {
                UiRequest::OpenPalette(mode) if !ctx.camera_captured => {
                    self.mode=Some(mode);self.query.clear();self.selected=None;
                    self.initial_focus=true;self.keys=Keys::default();
                    gui.request_repaint();
                }
                UiRequest::OpenPalette(_)=>{},
                other=>keep.push(other)
            }
        }
        ctx.ui_requests=keep;
    }

    /// Consume these keys before the underlying focused scene/hierarchy
    /// sees them; Ctrl+P remains Play outside the modal.
    pub(super) fn capture_keys(&mut self,gui:&Context) {
        if !self.is_open(){return;}
        self.keys=gui.input_mut(|i| {
            let fresh=|i:&egui::InputState,k|i.events.iter().any(|event|matches!(event,
                egui::Event::Key {key,pressed:true,repeat:false,modifiers,..}
                    if *key==k && *modifiers==Modifiers::NONE));
            let enter=fresh(i,Key::Enter);
            let escape=i.consume_key(Modifiers::NONE,Key::Escape);
            let up=i.consume_key(Modifiers::NONE,Key::ArrowUp);
            let down=i.consume_key(Modifiers::NONE,Key::ArrowDown);
            let page_up=i.consume_key(Modifiers::NONE,Key::PageUp);
            let page_down=i.consume_key(Modifiers::NONE,Key::PageDown);
            i.consume_key(Modifiers::NONE,Key::Enter);
            Keys {escape,enter,up,down,page_up,page_down}
        });
    }

    fn close(&mut self,gui:&Context) {
        self.mode=None; self.query.clear();self.selected=None;self.initial_focus=false;
        gui.memory_mut(|m|m.surrender_focus(Id::new(SEARCH_ID)));
        gui.request_repaint();
    }

    pub(super) fn show(&mut self,gui:&Context,ctx:&mut EditorContext,reg:&Registries,router:&MessageRouter) {
        let Some(mode)=self.mode else{return;};
        let keys=std::mem::take(&mut self.keys);
        if keys.escape {self.close(gui);return;}
        let entries=match mode {
            PaletteMode::Commands=>commands(ctx,reg,router),
            PaletteMode::QuickOpen=>palette::assets(ctx),
            PaletteMode::CreateNode=>palette::node_templates(ctx),
            PaletteMode::AddComponent=>palette::components(ctx)
        };
        let first=self.initial_focus;
        let mut chosen=None;
        let mut cancel=false;
        let mut clear_recent=false;
        let title=match mode {PaletteMode::Commands=>"Command Palette",PaletteMode::QuickOpen=>"Quick Open",
            PaletteMode::CreateNode=>"Create Node",PaletteMode::AddComponent=>"Add Component"};
        let action=match mode {PaletteMode::CreateNode=>"Create",PaletteMode::AddComponent=>"Add",_=>"Open"};
        let viewport=gui.content_rect();
        // Logical points, not physical pixels: keep the search and actions
        // reachable at 150/200% native DPI and small editor windows.
        let width=(viewport.width()-48.0).clamp(120.0,570.0);
        let result_height=(viewport.height()-170.0).clamp(48.0,355.0);
        let page_rows=(result_height/54.0).floor().max(1.0) as usize;
        let response=egui::Modal::new(Id::new("editor-palette")).show(gui,|ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.horizontal_wrapped(|ui|{
                ui.heading(title);
                if ui.button("Cancel").clicked(){cancel=true;}
                if mode==PaletteMode::QuickOpen && !ctx.recent_assets().is_empty() && ui.button("Clear Recent").clicked(){clear_recent=true;}
            });
            match mode {
                PaletteMode::Commands=>{ui.label("Search registered commands, menu paths and shortcuts.");}
                PaletteMode::QuickOpen=>{ui.label("Recent assets first when search is empty. Type filter: t:scene, t:prefab, t:script.");}
                PaletteMode::CreateNode=>{ui.label(format!("Create from template under {} (Canvas templates may use/create Canvas).",ctx.scene.node(ctx.insertion_parent()).map(|n|n.name.as_str()).unwrap_or("Scene")));}
                PaletteMode::AddComponent=>{ui.label(format!("Add a registered component to {} selected node(s); one Undo for all.",ctx.selection.nodes().len()));}
            }
            let search=ui.add(egui::TextEdit::singleline(&mut self.query)
                .id(Id::new(SEARCH_ID)).desired_width(f32::INFINITY).hint_text("Search..."));
            if first || !search.has_focus() {search.request_focus();}
            let results=palette::rank(&entries,&self.query,LIMIT);
            let old=self.selected.as_ref().and_then(|id|results.iter().position(|e|e.key()==*id));
            let mut index=if first || search.changed(){(!results.is_empty()).then_some(0)} else {old};
            if !results.is_empty() {
                if keys.down {index=Some(index.map_or(0,|i|(i+1).min(results.len()-1)));}
                if keys.up {index=Some(index.map_or(results.len()-1,|i|i.saturating_sub(1)));}
                if keys.page_down {index=Some(index.map_or(0,|i|(i+page_rows).min(results.len()-1)));}
                if keys.page_up {index=Some(index.map_or(0,|i|i.saturating_sub(page_rows)));}
            }
            self.selected=index.map(|i|results[i].key());
            if results.is_empty() {ui.label("No matching results.");}
            egui::ScrollArea::vertical().max_height(result_height).show(ui,|ui|{
                for (i,e) in results.iter().enumerate() {
                    let text=match &e.shortcut {Some(key)=>format!("{}     {key}",e.label),None=>e.label.clone()};
                    let row=ui.add_enabled(e.disabled.is_none(),egui::Button::selectable(index==Some(i),text));
                    if row.clicked(){chosen=Some(e.key());}
                    if index==Some(i)&&(keys.up||keys.down||keys.page_up||keys.page_down){row.scroll_to_me(Some(egui::Align::Center));}
                    ui.label(egui::RichText::new(format!("{}{}  ·  {}",if mode==PaletteMode::QuickOpen && e.recent_rank.is_some() {"Recent · "} else {""},e.kind,e.detail)).small().weak());
                    if let Some(reason)=&e.disabled {ui.label(egui::RichText::new(reason).small().weak());}
                    ui.separator();
                }
            });
            ui.label(egui::RichText::new(format!("{} result(s){}   ↑/↓ or PgUp/PgDn Select   Enter {action}   Esc Cancel",
                results.len(),if results.len()==LIMIT {" (limited)"} else {""})).small().weak());
            if keys.enter {chosen=self.selected.clone();}
        });
        self.initial_focus=false;
        if cancel || response.should_close() {self.close(gui);return;}
        if clear_recent {
            ctx.clear_recent_assets();self.selected=None;self.initial_focus=true;gui.request_repaint();return;
        }
        if let Some(key)=chosen
            && let Some(entry)=entries.iter().find(|e|e.key()==key && e.disabled.is_none())
            && router.has(&entry.message)
        {
            ctx.post(&entry.message,entry.args.clone());
            self.close(gui);
        }
    }
}
