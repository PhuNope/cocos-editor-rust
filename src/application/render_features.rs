//! Build history commands from feature IDs, independent of Inspector layout.
use super::commands::{AddComponent, Batch, CmdResult, Command, MoveComponent};
use crate::domain::{ComponentId, Node, NodeId, Scene, Value, render_objects::TYPE, renderer_asset::PROPERTY};

pub(crate) fn neighbor(node: &Node, id: ComponentId, direction: i32) -> Option<MoveComponent> {
    let from = node
        .components
        .iter()
        .position(|c| c.id == id && c.type_id == TYPE)?;
    let to = match direction {
        -1 => node.components[..from]
            .iter()
            .rposition(|c| c.type_id == TYPE)?,
        1 => {
            from + 1
                + node.components[from + 1..]
                    .iter()
                    .position(|c| c.type_id == TYPE)?
        }
        _ => return None,
    };
    Some(MoveComponent::new(node.id, id, to as i32 - from as i32))
}

pub(crate) fn duplicate(scene: &mut Scene, node: &Node, id: ComponentId) -> Option<Batch> {
    let index = node
        .components
        .iter()
        .position(|c| c.id == id && c.type_id == TYPE)?;
    let mut component = node.components[index].clone();
    component.id = ComponentId(scene.alloc_id());
    let copy = component.id;
    let mut commands: Vec<Box<dyn Command>> = vec![Box::new(AddComponent {
        node: node.id,
        component,
    })];
    let offset = (index + 1) as i32 - node.components.len() as i32;
    if offset != 0 {
        commands.push(Box::new(MoveComponent::new(node.id, copy, offset)));
    }
    Some(Batch::new("Duplicate Render Objects", commands))
}

pub(crate) struct AssignRendererAsset {
    owner: NodeId,
    camera: ComponentId,
    selected: Option<String>,
    before: Option<Value>,
}

impl AssignRendererAsset {
    pub fn new(owner: NodeId, camera: ComponentId, selected: Option<String>) -> Self {
        Self { owner, camera, selected, before: None }
    }

    fn camera<'s>(&self, scene: &'s mut Scene) -> Result<&'s mut crate::domain::Component, String> {
        scene.node_mut(self.owner).and_then(|n| n.component_by_id_mut(self.camera))
            .filter(|c| c.type_id == "cc.Camera").ok_or("Renderer Asset needs a Camera".into())
    }
}

impl Command for AssignRendererAsset {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        super::commands::ensure_unlocked(self.owner,locked)
    }
    fn label(&self) -> String { "Assign Renderer Asset".into() }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let camera = self.camera(scene)?;
        self.before = match &self.selected {
            Some(id) => camera.props.insert(PROPERTY.into(), Value::Asset(Some(id.clone()))),
            None => camera.props.remove(PROPERTY),
        };
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Ok(camera) = self.camera(scene) {
            if let Some(before) = &self.before {
                camera.props.insert(PROPERTY.into(), before.clone());
            } else {
                camera.props.remove(PROPERTY);
            }
        }
    }
    fn as_any(&self) -> &dyn std::any::Any { self }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{commands::RemoveComponent, history::History};
    use crate::domain::render_objects::features;

    #[test]
    fn renderer_asset_assignment_round_trips_without_touching_inline_draft() {
        let mut scene: Scene = serde_json::from_str(include_str!(
            "../../sample-project/assets/scenes/runtime-render-features.scene"
        )).unwrap();
        let owner = NodeId(2);
        let inline: Vec<_> = features(scene.node(owner).unwrap()).cloned().collect();
        let camera = scene.node(owner).unwrap().component("cc.Camera").unwrap().id;
        let mut history = History::new(20, 0);
        let reference = Value::Asset(Some("asset-id".into()));
        history.execute(&mut scene, Box::new(AssignRendererAsset::new(owner, camera, Some("asset-id".into()))), None).unwrap();
        history.undo(&mut scene).unwrap();
        assert!(scene.node(owner).unwrap().component("cc.Camera").unwrap().get(PROPERTY).is_none());
        history.redo(&mut scene).unwrap();
        let node = scene.node(owner).unwrap();
        assert_eq!(node.component("cc.Camera").unwrap().get(PROPERTY), Some(&reference));
        assert_eq!(features(node).cloned().collect::<Vec<_>>(), inline);
        history.execute(&mut scene, Box::new(AssignRendererAsset::new(owner, camera, None)), None).unwrap();
        assert!(scene.node(owner).unwrap().component("cc.Camera").unwrap().get(PROPERTY).is_none());
    }

    #[test]
    fn duplicate_move_remove_round_trip_through_history() {
        let mut scene: Scene = serde_json::from_str(include_str!(
            "../../sample-project/assets/scenes/runtime-render-features.scene"
        ))
        .unwrap();
        let mut history = History::new(20, 0);
        let owner = NodeId(2);
        let ids = |scene: &Scene| {
            features(scene.node(owner).unwrap())
                .map(|f| f.id.0)
                .collect::<Vec<_>>()
        };
        let node = scene.node(owner).unwrap().clone();
        let copy = duplicate(&mut scene, &node, ComponentId(20)).unwrap();
        history.execute(&mut scene, Box::new(copy), None).unwrap();
        assert_eq!(ids(&scene), [20, 22, 21]);
        let move_up = neighbor(scene.node(owner).unwrap(), ComponentId(21), -1).unwrap();
        history
            .execute(&mut scene, Box::new(move_up), None)
            .unwrap();
        assert_eq!(ids(&scene), [20, 21, 22]);
        history
            .execute(
                &mut scene,
                Box::new(RemoveComponent::new(owner, ComponentId(20))),
                None,
            )
            .unwrap();
        assert_eq!(ids(&scene), [21, 22]);
        for _ in 0..3 {
            history.undo(&mut scene).unwrap();
        }
        assert_eq!(ids(&scene), [20, 21]);
        for _ in 0..3 {
            history.redo(&mut scene).unwrap();
        }
        assert_eq!(ids(&scene), [21, 22]);
    }
}
