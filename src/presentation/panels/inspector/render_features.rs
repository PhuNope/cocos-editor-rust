use crate::application::{
    EditorContext,
    render_features::{duplicate, neighbor},
};
use crate::domain::{
    Component, Node, NodeId, Value,
    render_objects::{AttachmentUse, LIMIT, TYPE, attachments, event, features, name, schedule},
};
use egui::{Button, Ui};

pub(super) fn add_button(ui: &mut Ui, ctx: &mut EditorContext, node: &Node) {
    let count = features(node).count();
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Renderer Features  {count}/{LIMIT}"));
        if ui
            .add_enabled(count < LIMIT, Button::new("+ Render Objects"))
            .clicked()
        {
            ctx.add_component(node.id, TYPE);
        }
    });
    if count > 0 {
        let using_asset = node.component("cc.Camera").and_then(|c| c.get("rendererAsset"))
            .is_some_and(|v| matches!(v, Value::Asset(Some(_))));
        order_preview(ui, if using_asset { "Inline draft order (not used in Play)" } else { "Configured Sprite pass order" },
            features(node).map(|f| (f.enabled, &f.props)));
        ui.separator();
    }
}

pub(super) fn order_preview<'a>(
    ui: &mut Ui,
    title: &str,
    source: impl IntoIterator<Item = (bool, &'a std::collections::BTreeMap<String, Value>)>,
) {
    egui::CollapsingHeader::new(title).show(ui, |ui| {
        match schedule(source) {
            Ok(order) => {
                for pass in order.before_opaque {
                    ui.label(format!("Before Opaque · {}. {}", pass.index + 1, pass.name));
                }
                ui.strong("Opaque / Mask");
                for pass in order.after_opaque {
                    ui.label(format!("After Opaque · {}. {}", pass.index + 1, pass.name));
                }
                for pass in order.before {
                    ui.label(format!("Before World Sprites · {}. {}", pass.index + 1, pass.name));
                }
                ui.strong("Base · World Sprites");
                for pass in order.after {
                    ui.label(format!("After World Sprites · {}. {}", pass.index + 1, pass.name));
                }
                ui.weak("Configured order only. Play skips features with no matching Sprites.");
            }
            Err(error) => {
                ui.colored_label(super::theme::palette(ui).warn, error);
            }
        }
        ui.small("Opaque events redraw filtered Sprites. The World Sprites base still draws once.");
    });
}

pub(super) fn title(feature: &Component, index: usize) -> String {
    let label = name(feature).unwrap_or("Invalid feature name");
    format!("{}. {label}", index + 1)
}

pub(super) fn attachment_preview(ui: &mut Ui, enabled: bool, filter: Option<&Value>, stencil: Option<&Value>) {
    let requirements = attachments(enabled, filter, stencil);
    let label = match requirements {
        Ok(AttachmentUse::Skipped) => "Resources: no pass (disabled or empty layer mask)",
        Ok(AttachmentUse::Color) => "Resources: color blend · depth unused · stencil unused",
        Ok(AttachmentUse::ColorStencilBit0) => "Resources: color blend · depth unused · stencil bit 0 (clear/write → read)",
        Err(error) => {
            ui.colored_label(super::theme::palette(ui).warn, error);
            return;
        }
    };
    ui.small(label).on_hover_text("Configured access; draws with no matching Sprites are omitted at Play.");
}

pub(super) fn toolbar(ui: &mut Ui, ctx: &mut EditorContext, owner: NodeId, feature: &Component) {
    let Some(node) = ctx.scene.node(owner) else {
        return;
    };
    let up = neighbor(node, feature.id, -1);
    let down = neighbor(node, feature.id, 1);
    let can_duplicate = features(node).count() < LIMIT;
    ui.horizontal_wrapped(|ui| {
        for (label, command) in [("Up", up), ("Down", down)] {
            if ui
                .add_enabled(command.is_some(), Button::new(label))
                .clicked()
                && let Some(command) = command
            {
                ctx.execute(Box::new(command));
            }
        }
        if ui
            .add_enabled(can_duplicate, Button::new("Duplicate"))
            .clicked()
            && let Some(node) = ctx.scene.node(owner).cloned()
            && let Some(command) = duplicate(&mut ctx.scene, &node, feature.id)
        {
            ctx.execute(Box::new(command));
        }
        if ui.button("Remove").clicked() {
            ctx.remove_component(owner, feature.id);
        }
    });
    attachment_preview(ui, feature.enabled, feature.get("filterLayers"), feature.get("stencil"));
    if let Err(message) = name(feature).and_then(|_| event(feature)) {
        ui.colored_label(super::theme::palette(ui).warn, message);
    }
}
