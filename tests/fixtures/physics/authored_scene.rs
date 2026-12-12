// Shared qualification scene, included by the exporter example and worker test.
// The test regenerates the authored graph without reading staged JSON.
pub(super) fn add(scene:&mut Scene,node:NodeId,kind:&str,props:impl IntoIterator<Item=(&'static str,Value)>) {
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(node).expect("fixture node").components.push(Component{
        id,type_id:kind.into(),enabled:true,props:props.into_iter().map(|(k,v)|(k.into(),v)).collect()
    });
}

pub(super) fn authored_scene() -> Result<Scene, String> {
    let mut scene = Scene::new("PhysicsPlayerExport");
    let anchor = scene.create_node(scene.root,"Anchor",None).map_err(|e| e.to_string())?;
    let mover = scene.create_node(scene.root,"Mover",None).map_err(|e| e.to_string())?;
    scene.node_mut(mover).ok_or("Missing mover")?.position=Vec3::new(64.0,0.0,0.0);
    add(&mut scene,anchor,"cc.RigidBody2D",[("type",Value::Enum(0))]);
    add(&mut scene,anchor,"cc.BoxCollider2D",[("size",Value::Vec2(Vec2::new(12.0,24.0))),
        ("density",Value::Float(1.5)),("friction",Value::Float(0.3)),("restitution",Value::Float(0.2))]);
    add(&mut scene,mover,"cc.RigidBody2D",[("type",Value::Enum(2)),("gravityScale",Value::Float(0.0)),
        ("linearDamping",Value::Float(0.25)),("linearVelocity",Value::Vec2(Vec2::new(0.5,-0.25))),("enabledContactListener",Value::Bool(true))]);
    add(&mut scene,mover,"cc.CircleCollider2D",[("radius",Value::Float(8.0)),("density",Value::Float(2.0)),
        ("friction",Value::Float(0.4)),("restitution",Value::Float(0.1)),("offset",Value::Vec2(Vec2::new(2.0,0.0)))]);
    add(&mut scene,mover,"cc.SpringJoint2D",[("connectedBody",Value::Node(Some(anchor))),("autoCalcDistance",Value::Bool(false)),
        ("distance",Value::Float(64.0)),("frequency",Value::Float(4.0)),("dampingRatio",Value::Float(0.6))]);
    Ok(scene)
}
