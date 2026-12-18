//! Build history commands from feature IDs, independent of Inspector layout.
use super::commands::{AddComponent, Batch, Command, MoveComponent};
use crate::domain::{ComponentId, Node, Scene, render_objects::TYPE};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{commands::RemoveComponent, history::History};
    use crate::domain::{NodeId, render_objects::features};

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
