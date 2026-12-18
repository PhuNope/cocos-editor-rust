use crate::application::{
    EditorContext,
    render_features::{duplicate, neighbor},
};
use crate::domain::{
    Component, Node, NodeId,
    render_objects::{LIMIT, TYPE, event, features, name},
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
        ui.small("Before Transparent → Sprites → After Transparent. Features at the same point run in list order.");
        ui.separator();
    }
}

pub(super) fn title(feature: &Component, index: usize) -> String {
    let label = name(feature).unwrap_or("Invalid feature name");
    format!("{}. {label}", index + 1)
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
    if let Err(message) = name(feature).and_then(|_| event(feature)) {
        ui.colored_label(super::theme::palette(ui).warn, message);
    }
}
