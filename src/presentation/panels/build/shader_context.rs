//! Visual projection of a detached material renderer context.
use egui::Ui;
use crate::application::{
    shader_discovery::ShaderPreparationMode,
    shader_renderer_context::{context_value, read_context, write_context, RendererContext,
        COLOR_FORMATS, DEPTH_FORMATS, VERTEX_FORMATS},
};

pub(super) fn show(ui: &mut Ui, mode: &mut ShaderPreparationMode) -> Result<bool, String> {
    let Some(raw) = context_value(mode) else { return Ok(false); };
    let empty = raw.as_object().is_some_and(|o| o.is_empty());
    if empty {
        if ui.button("Initialize empty renderer context").clicked() {
            write_context(mode, &RendererContext::empty())?;
            return Ok(true);
        }
        return Ok(false);
    }
    let mut context = match read_context(mode) {
        Ok(Some(c)) => c,
        Ok(None) => return Ok(false),
        Err(error) => {
            ui.label(format!("Visual context unavailable; fix Advanced JSON: {error}"));
            return Ok(false);
        }
    };
    let before = context.clone();
    ui.collapsing("Renderer context", |ui| {
        ui.label("Specify actual renderer inputs; placeholders are not inferred from the shader.");
        ui.horizontal(|ui| {
            ui.label("MSAA samples");
            for n in [1, 4] { ui.selectable_value(&mut context.sample_count, n, n.to_string()); }
        });
        egui::ComboBox::from_id_salt("depth-format")
            .selected_text(context.depth_format.as_deref().unwrap_or("None"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut context.depth_format, None, "None");
                for f in DEPTH_FORMATS { ui.selectable_value(&mut context.depth_format, Some(f.into()), f); }
            });
        show_colors(ui, &mut context);
        show_buffers(ui, &mut context);
        if let Err(error) = context.validate() {
            ui.colored_label(crate::presentation::theme::palette(ui).warn, error);
        } else {
            ui.label("Layout is structurally valid; Engine reflection still required.");
        }
    });
    if before != context {
        write_context(mode, &context)?;
        return Ok(true);
    }
    Ok(false)
}

fn show_colors(ui: &mut Ui, context: &mut RendererContext) {
    ui.strong("Color attachments (ordered)");
    let count = context.color_formats.len();
    let mut remove = None;
    let mut swap = None;
    for (i, format) in context.color_formats.iter_mut().enumerate() {
        ui.push_id(("color", i), |ui| ui.horizontal_wrapped(|ui| {
            ui.label(format!("RT {i}"));
            choice(ui, "format", format, &COLOR_FORMATS);
            if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() { swap = Some((i, i - 1)); }
            if ui.add_enabled(i + 1 < count, egui::Button::new("Down")).clicked() { swap = Some((i, i + 1)); }
            if ui.small_button("Remove").clicked() { remove = Some(i); }
        }));
    }
    if let Some(i) = remove { context.color_formats.remove(i); }
    else if let Some((a, b)) = swap { context.color_formats.swap(a, b); }
    if ui.add_enabled(count < 4, egui::Button::new("Add color attachment")).clicked() {
        context.color_formats.push("rgba8unorm".into());
    }
}

fn choice(ui: &mut Ui, id: &str, value: &mut String, options: &[&str]) {
    egui::ComboBox::from_id_salt(id).selected_text(value.as_str()).show_ui(ui, |ui| {
        for &option in options { ui.selectable_value(value, option.to_owned(), option); }
    });
}

fn show_buffers(ui: &mut Ui, context: &mut RendererContext) {
    ui.strong("Vertex buffers");
    let mut remove = None;
    let mut add_attribute = None;
    let formats = VERTEX_FORMATS.map(|(name, _)| name);
    for (i, buffer) in context.vertex_buffers.iter_mut().enumerate() {
        ui.push_id(("buffer", i), |ui| {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Slot");
                    ui.add(egui::DragValue::new(&mut buffer.slot).range(0..=7));
                    ui.label("Stride (bytes)");
                    ui.add(egui::DragValue::new(&mut buffer.stride).range(4..=2048));
                    choice(ui, "step-mode", &mut buffer.step_mode, &["vertex", "instance"]);
                    if ui.small_button("Remove buffer").clicked() { remove = Some(i); }
                });
                let mut remove_attribute = None;
                for (j, attr) in buffer.attributes.iter_mut().enumerate() {
                    ui.push_id(("attribute", j), |ui| ui.horizontal_wrapped(|ui| {
                        ui.label("Location");
                        ui.add(egui::DragValue::new(&mut attr.location).range(0..=15));
                        ui.label("Offset");
                        ui.add(egui::DragValue::new(&mut attr.offset).range(0..=2047));
                        choice(ui, "vertex-format", &mut attr.format, &formats);
                        if ui.small_button("Remove").clicked() { remove_attribute = Some(j); }
                    }));
                }
                if let Some(j) = remove_attribute { buffer.attributes.remove(j); }
                if ui.add_enabled(buffer.attributes.len() < 16, egui::Button::new("Add attribute")).clicked() {
                    add_attribute = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        context.vertex_buffers.remove(i);
    } else if let Some(i) = add_attribute {
        if let Err(error) = context.add_attribute(i) { ui.label(error); }
    }
    if ui.add_enabled(context.vertex_buffers.len() < 8, egui::Button::new("Add vertex buffer")).clicked() {
        if let Err(error) = context.add_buffer() { ui.label(error); }
    }
}
