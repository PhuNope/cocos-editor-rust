//! Every change to a scene is a command (Command pattern): it knows how to apply and revert
//! itself, so the history can undo/redo anything — including commands added by extensions.

use std::any::Any;

use crate::domain::{Component, ComponentId, NodeId, Scene, Subtree, Value, Vec3};

pub type CmdResult = Result<(), String>;

pub trait Command: Any {
    /// Short text for the Edit menu and the console ("Rename node").
    fn label(&self) -> String;
    fn apply(&mut self, scene: &mut Scene) -> CmdResult;
    fn revert(&mut self, scene: &mut Scene);
    /// Read-only preflight of fallible asset undo, including before any batch child is reverted.
    fn preflight_revert(&self,_scene:&Scene)->CmdResult{Ok(())}
    /// Asset commands may fail if the underlying file changed outside the editor.
    fn try_revert(&mut self, scene: &mut Scene) -> CmdResult {
        self.revert(scene);
        Ok(())
    }
    /// Whether a following command can be folded into this one (continuous drags become one undo step).
    fn can_merge(&self, _next: &dyn Command) -> bool {
        false
    }
    /// Fold `next` into this command; only called after `can_merge` returned true.
    fn merge(&mut self, _next: &dyn Command) {}
    /// Admission is evaluated for the entire command before History executes
    /// any part of it. Unknown extension commands fail closed when locks exist.
    fn check_editor_lock(&self,_scene:&Scene,_locked:&dyn Fn(NodeId)->bool)->CmdResult{
        Err("Unlock scene nodes before executing an extension command without lock metadata".into())
    }
    fn as_any(&self) -> &dyn Any;
}

pub(crate) fn ensure_unlocked(id:NodeId,locked:&dyn Fn(NodeId)->bool)->CmdResult{
    if locked(id){Err(format!("Node #{} is editor-locked",id.0))}else{Ok(())}
}
fn ensure_subtree_unlocked(scene:&Scene,id:NodeId,locked:&dyn Fn(NodeId)->bool)->CmdResult{
    ensure_unlocked(id,locked)?;
    for node in scene.descendants(id){ensure_unlocked(node,locked)?;}
    Ok(())
}

macro_rules! any_impl {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
    };
}

/// A transform or header field of a node.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeField {
    Name(String),
    Active(bool),
    Position(Vec3),
    Rotation(Vec3),
    Scale(Vec3),
    Layer(i64),
    Tag(String),
}

impl NodeField {
    fn read(&self, n: &crate::domain::Node) -> NodeField {
        match self {
            NodeField::Name(_) => NodeField::Name(n.name.clone()),
            NodeField::Active(_) => NodeField::Active(n.active),
            NodeField::Position(_) => NodeField::Position(n.position),
            NodeField::Rotation(_) => NodeField::Rotation(n.rotation),
            NodeField::Scale(_) => NodeField::Scale(n.scale),
            NodeField::Layer(_) => NodeField::Layer(n.layer),
            NodeField::Tag(_) => NodeField::Tag(n.tag.clone()),
        }
    }

    fn write(&self, n: &mut crate::domain::Node) {
        match self.clone() {
            NodeField::Name(v) => n.name = v,
            NodeField::Active(v) => n.active = v,
            NodeField::Position(v) => n.position = v,
            NodeField::Rotation(v) => n.rotation = v,
            NodeField::Scale(v) => n.scale = v,
            NodeField::Layer(v) => n.layer = v,
            NodeField::Tag(v) => n.tag = v,
        }
    }

    fn same_slot(&self, o: &NodeField) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }

    fn name(&self) -> &'static str {
        match self {
            NodeField::Name(_) => "name",
            NodeField::Active(_) => "active",
            NodeField::Position(_) => "position",
            NodeField::Rotation(_) => "rotation",
            NodeField::Scale(_) => "scale",
            NodeField::Layer(_) => "layer",
            NodeField::Tag(_) => "tag",
        }
    }
}

pub struct SetNodeField {
    pub node: NodeId,
    pub value: NodeField,
    old: Option<NodeField>,
}

impl SetNodeField {
    pub fn new(node: NodeId, value: NodeField) -> Self {
        Self { node, value, old: None }
    }
}

impl Command for SetNodeField {
    fn check_editor_lock(&self,scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        if matches!(&self.value,NodeField::Position(_)|NodeField::Rotation(_)|NodeField::Scale(_)|NodeField::Active(_)){
            ensure_subtree_unlocked(scene,self.node,locked)
        }else{ensure_unlocked(self.node,locked)}
    }
    fn label(&self) -> String {
        format!("Set node {}", self.value.name())
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let n = scene.node_mut(self.node).ok_or("node not found")?;
        if self.old.is_none() {
            self.old = Some(self.value.read(n));
        }
        self.value.write(n);
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let (Some(n), Some(old)) = (scene.node_mut(self.node), &self.old) {
            old.write(n);
        }
    }
    fn can_merge(&self, next: &dyn Command) -> bool {
        matches!(next.as_any().downcast_ref::<SetNodeField>(),
            Some(o) if o.node == self.node && o.value.same_slot(&self.value) && !matches!(o.value, NodeField::Active(_)))
    }
    fn merge(&mut self, next: &dyn Command) {
        if let Some(o) = next.as_any().downcast_ref::<SetNodeField>() {
            self.value = o.value.clone();
        }
    }
    any_impl!();
}

pub struct SetProperty {
    pub node: NodeId,
    pub component: ComponentId,
    pub property: String,
    pub value: Value,
    old: Option<Option<Value>>,
}

impl SetProperty {
    pub fn new(node: NodeId, component: ComponentId, property: &str, value: Value) -> Self {
        Self { node, component, property: property.to_owned(), value, old: None }
    }
}

impl Command for SetProperty {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_unlocked(self.node,locked)
    }
    fn label(&self) -> String {
        format!("Set {}", self.property)
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let c = scene
            .node_mut(self.node)
            .and_then(|n| n.component_by_id_mut(self.component))
            .ok_or("component not found")?;
        let prev = c.props.insert(self.property.clone(), self.value.clone());
        if self.old.is_none() {
            self.old = Some(prev);
        }
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Some(c) = scene.node_mut(self.node).and_then(|n| n.component_by_id_mut(self.component)) {
            match &self.old {
                Some(None) | None => {
                    c.props.remove(&self.property);
                }
                Some(Some(v)) => {
                    c.props.insert(self.property.clone(), v.clone());
                }
            }
        }
    }
    fn can_merge(&self, next: &dyn Command) -> bool {
        matches!(next.as_any().downcast_ref::<SetProperty>(),
            Some(o) if o.node == self.node && o.component == self.component && o.property == self.property)
    }
    fn merge(&mut self, next: &dyn Command) {
        if let Some(o) = next.as_any().downcast_ref::<SetProperty>() {
            self.value = o.value.clone();
        }
    }
    any_impl!();
}

/// Inspector transaction that preserves authored absence independently of an
/// explicit Null. Include no-op targets to keep a drag's merge identity stable.
pub struct SetOptionalProperty{
    node:NodeId,component:ComponentId,property:String,value:Option<Value>,old:Option<Option<Value>>
}
impl SetOptionalProperty{
    pub fn new(node:NodeId,component:ComponentId,property:&str,value:Option<Value>)->Self{Self{node,component,property:property.into(),value,old:None}}
}
impl Command for SetOptionalProperty{
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{ensure_unlocked(self.node,locked)}
    fn label(&self)->String{format!("Set {}",self.property)}
    fn apply(&mut self,scene:&mut Scene)->CmdResult{
        let c=scene.node_mut(self.node).and_then(|n|n.component_by_id_mut(self.component)).ok_or("component not found")?;
        let prev=match &self.value{Some(v)=>c.props.insert(self.property.clone(),v.clone()),None=>c.props.remove(&self.property)};
        if self.old.is_none(){self.old=Some(prev);}Ok(())
    }
    fn revert(&mut self,scene:&mut Scene){
        if let Some(c)=scene.node_mut(self.node).and_then(|n|n.component_by_id_mut(self.component)){
            match &self.old{Some(Some(v))=>{c.props.insert(self.property.clone(),v.clone());},Some(None)=>{c.props.remove(&self.property);},None=>{}}
        }
    }
    fn can_merge(&self,next:&dyn Command)->bool{next.as_any().downcast_ref::<Self>().is_some_and(|o|o.node==self.node&&o.component==self.component&&o.property==self.property)}
    fn merge(&mut self,next:&dyn Command){if let Some(o)=next.as_any().downcast_ref::<Self>(){self.value=o.value.clone();}}
    any_impl!();
}

pub struct SetComponentEnabled {
    pub node: NodeId,
    pub component: ComponentId,
    pub enabled: bool,
}

impl Command for SetComponentEnabled {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_unlocked(self.node,locked)
    }
    fn label(&self) -> String {
        if self.enabled { "Enable component" } else { "Disable component" }.into()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let c = scene.node_mut(self.node).and_then(|n| n.component_by_id_mut(self.component)).ok_or("component not found")?;
        c.enabled = self.enabled;
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Some(c) = scene.node_mut(self.node).and_then(|n| n.component_by_id_mut(self.component)) {
            c.enabled = !self.enabled;
        }
    }
    any_impl!();
}

/// Insert a prepared subtree (create node, paste, duplicate, create from template).
pub struct InsertSubtree {
    label: String,
    tree: Option<Subtree>,
    pub root: NodeId,
}

impl InsertSubtree {
    pub fn new(label: &str, tree: Subtree) -> Self {
        Self { label: label.to_owned(), root: tree.root, tree: Some(tree) }
    }
}

impl Command for InsertSubtree {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        if let Some(tree)=&self.tree{
            if let Some(parent)=tree.parent{ensure_unlocked(parent,locked)?;}
            for node in &tree.nodes{ensure_unlocked(node.id,locked)?;}
        }
        Ok(())
    }
    fn label(&self) -> String {
        self.label.clone()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let tree = self.tree.take().ok_or("nothing to insert")?;
        scene.insert_subtree(tree).map(|_| ()).map_err(|e| e.to_string())
    }
    fn revert(&mut self, scene: &mut Scene) {
        self.tree = scene.remove_subtree(self.root).ok();
    }
    any_impl!();
}

pub struct RemoveNode {
    pub node: NodeId,
    tree: Option<Subtree>,
}

impl RemoveNode {
    pub fn new(node: NodeId) -> Self {
        Self { node, tree: None }
    }
}

impl Command for RemoveNode {
    fn check_editor_lock(&self,scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_subtree_unlocked(scene,self.node,locked)
    }
    fn label(&self) -> String {
        "Delete node".into()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        self.tree = Some(scene.remove_subtree(self.node).map_err(|e| e.to_string())?);
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Some(t) = self.tree.take() {
            let _ = scene.insert_subtree(t);
        }
    }
    any_impl!();
}

pub struct Reparent {
    pub node: NodeId,
    pub parent: NodeId,
    pub index: usize,
    old: Option<(NodeId, usize)>,
}

impl Reparent {
    pub fn new(node: NodeId, parent: NodeId, index: usize) -> Self {
        Self { node, parent, index, old: None }
    }
}

impl Command for Reparent {
    fn check_editor_lock(&self,scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_subtree_unlocked(scene,self.node,locked)?;
        ensure_unlocked(self.parent,locked)
    }
    fn label(&self) -> String {
        "Move node".into()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        // Moving within the same parent: removing first shifts later indices down by one.
        let same = scene.node(self.node).and_then(|n| n.parent) == Some(self.parent);
        let cur = scene.index_in_parent(self.node).unwrap_or(0);
        let idx = if same && cur < self.index { self.index - 1 } else { self.index };
        self.old = Some(scene.reparent(self.node, self.parent, idx).map_err(|e| e.to_string())?);
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Some((p, i)) = self.old {
            let _ = scene.reparent(self.node, p, i);
        }
    }
    any_impl!();
}

/// Move an ordered forest as one structural transaction. Parent child lists
/// are computed from the same pre-move graph, so same-parent drops cannot drift.
pub struct ReparentForest {
    roots:Vec<(NodeId,NodeId)>,
    target:NodeId,
    before:std::collections::BTreeMap<NodeId,Vec<NodeId>>,
    after:std::collections::BTreeMap<NodeId,Vec<NodeId>>,
}

impl ReparentForest {
    /// Destination index addresses a boundary in the ORIGINAL target children.
    pub fn prepare(scene:&Scene,roots:&[NodeId],target:NodeId,index:usize)->Result<Option<Self>,String>{
        use std::collections::{BTreeMap,BTreeSet};
        if roots.is_empty(){return Err("Select nodes to move".into());}
        let target_node=scene.node(target).ok_or("Destination parent not found")?;
        let moving:BTreeSet<_>=roots.iter().copied().collect();
        if moving.len()!=roots.len(){return Err("Duplicate moving roots".into());}
        let mut parents=BTreeMap::new();
        parents.insert(target,target_node.children.clone());
        let mut origins=Vec::new();
        for id in roots{
            if *id==scene.root||*id==target||scene.is_ancestor(*id,target){
                return Err("Cannot move a root or place a branch inside itself".into());
            }
            if roots.iter().any(|other|other!=id&&scene.is_ancestor(*other,*id)){
                return Err("Moving roots overlap".into());
            }
            let parent=scene.node(*id).and_then(|n|n.parent).ok_or("Moving node missing")?;
            let source=scene.node(parent).ok_or("Source parent missing")?;
            if !source.children.contains(id){return Err("Source parent mismatch".into());}
            parents.entry(parent).or_insert_with(||source.children.clone());
            origins.push((*id,parent));
        }
        let mut after=parents.clone();
        for children in after.values_mut(){children.retain(|id|!moving.contains(id));}
        let old=&target_node.children;
        let boundary=index.min(old.len());
        let adjusted=boundary-old[..boundary].iter().filter(|id|moving.contains(*id)).count();
        let children=after.get_mut(&target).expect("target admitted");
        children.splice(adjusted..adjusted,roots.iter().copied());
        if after==parents&&origins.iter().all(|(_,p)|*p==target){return Ok(None);}
        Ok(Some(Self{roots:origins,target,before:parents,after}))
    }

    fn transition(&self,scene:&mut Scene,forward:bool)->CmdResult{
        let (expected,next)=if forward{(&self.before,&self.after)}else{(&self.after,&self.before)};
        // Verify every touched relationship before writing any of them.
        for (parent,children) in expected{
            if scene.node(*parent).is_none_or(|n|n.children!=*children){
                return Err("Hierarchy changed before the move could be replayed".into());
            }
        }
        for (root,original) in &self.roots{
            let parent=if forward{*original}else{self.target};
            if scene.node(*root).is_none_or(|n|n.parent!=Some(parent)){return Err("Moving node parent changed".into());}
        }
        for (parent,children) in next{scene.node_mut(*parent).expect("verified parent").children=children.clone();}
        for (root,original) in &self.roots{
            scene.node_mut(*root).expect("verified node").parent=Some(if forward{self.target}else{*original});
        }
        Ok(())
    }
}

impl Command for ReparentForest{
    fn check_editor_lock(&self,scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_unlocked(self.target,locked)?;
        for (root,_) in &self.roots{ensure_subtree_unlocked(scene,*root,locked)?;}
        Ok(())
    }
    fn label(&self)->String{"Reparent nodes".into()}
    fn apply(&mut self,scene:&mut Scene)->CmdResult{self.transition(scene,true)}
    fn revert(&mut self,scene:&mut Scene){let _=self.transition(scene,false);}
    fn try_revert(&mut self,scene:&mut Scene)->CmdResult{self.transition(scene,false)}
    any_impl!();
}

/// Replace a validated isolated prefab draft without lowering ID high water.
pub struct ReplacePrefabDraft{before:Scene,after:Scene}
impl ReplacePrefabDraft{
    pub fn new(before:Scene,after:Scene)->Self{Self{before,after}}
    fn swap(scene:&mut Scene,expected:&Scene,next:&Scene)->CmdResult{
        if scene.name!=expected.name||scene.prefab_parts()!=expected.prefab_parts(){return Err("Prefab draft changed before replay".into());}
        next.validate_loaded_graph()?;
        scene.replace_graph_preserving_allocator(next.clone());
        Ok(())
    }
}
impl Command for ReplacePrefabDraft{
    fn check_editor_lock(&self,scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_subtree_unlocked(scene,scene.root,locked)
    }
    fn label(&self)->String{"Revert inherited override".into()}
    fn apply(&mut self,scene:&mut Scene)->CmdResult{Self::swap(scene,&self.before,&self.after)}
    fn revert(&mut self,scene:&mut Scene){let _=Self::swap(scene,&self.after,&self.before);}
    fn try_revert(&mut self,scene:&mut Scene)->CmdResult{Self::swap(scene,&self.after,&self.before)}
    any_impl!();
}

pub struct AddComponent {
    pub node: NodeId,
    pub component: Component,
}

impl Command for AddComponent {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_unlocked(self.node,locked)
    }
    fn label(&self) -> String {
        format!("Add {}", self.component.type_id)
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let n = scene.node_mut(self.node).ok_or("node not found")?;
        use crate::domain::render_objects::{LIMIT, TYPE, features};
        if self.component.type_id == TYPE {
            if n.component("cc.Camera").is_none() {
                return Err("Render Objects requires a Camera".into());
            }
            if features(n).count() >= LIMIT {
                return Err(format!("A Camera supports at most {LIMIT} Render Objects features"));
            }
        }
        n.components.push(self.component.clone());
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Some(n) = scene.node_mut(self.node) {
            n.components.retain(|c| c.id != self.component.id);
        }
    }
    any_impl!();
}

pub struct RemoveComponent {
    pub node: NodeId,
    pub component: ComponentId,
    removed: Option<(usize, Component)>,
}

impl RemoveComponent {
    pub fn new(node: NodeId, component: ComponentId) -> Self {
        Self { node, component, removed: None }
    }
}

impl Command for RemoveComponent {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_unlocked(self.node,locked)
    }
    fn label(&self) -> String {
        "Remove component".into()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let n = scene.node_mut(self.node).ok_or("node not found")?;
        let i = n.components.iter().position(|c| c.id == self.component).ok_or("component not found")?;
        self.removed = Some((i, n.components.remove(i)));
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let (Some(n), Some((i, c))) = (scene.node_mut(self.node), self.removed.take()) {
            n.components.insert(i.min(n.components.len()), c);
        }
    }
    any_impl!();
}

pub struct MoveComponent {
    pub node: NodeId,
    pub component: ComponentId,
    pub offset: i32,
    from: usize,
}

impl MoveComponent {
    pub fn new(node: NodeId, component: ComponentId, offset: i32) -> Self {
        Self { node, component, offset, from: 0 }
    }
}

impl Command for MoveComponent {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        ensure_unlocked(self.node,locked)
    }
    fn label(&self) -> String {
        if self.offset < 0 { "Move component up" } else { "Move component down" }.into()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        let n = scene.node_mut(self.node).ok_or("node not found")?;
        let i = n.components.iter().position(|c| c.id == self.component).ok_or("component not found")?;
        let to = (i as i32 + self.offset).clamp(0, n.components.len() as i32 - 1) as usize;
        if to == i {
            return Err("already at the edge".into());
        }
        let c = n.components.remove(i);
        n.components.insert(to, c);
        self.from = i;
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        if let Some(n) = scene.node_mut(self.node)
            && let Some(i) = n.components.iter().position(|c| c.id == self.component)
        {
            let c = n.components.remove(i);
            n.components.insert(self.from.min(n.components.len()), c);
        }
    }
    any_impl!();
}

/// Several commands as one undo step (multi-selection edits, scripted message actions).
pub struct Batch {
    pub label: String,
    pub items: Vec<Box<dyn Command>>,
    applied: usize,
}

impl Batch {
    pub fn new(label: &str, items: Vec<Box<dyn Command>>) -> Self {
        Self { label: label.to_owned(), items, applied: 0 }
    }
}

impl Command for Batch {
    fn check_editor_lock(&self,scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        for command in &self.items{command.check_editor_lock(scene,locked)?;}
        Ok(())
    }
    fn label(&self) -> String {
        self.label.clone()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        self.applied = 0;
        for c in &mut self.items {
            if let Err(e) = c.apply(scene) {
                for done in self.items[..self.applied].iter_mut().rev() {
                    done.revert(scene);
                }
                return Err(e);
            }
            self.applied += 1;
        }
        Ok(())
    }
    fn preflight_revert(&self,scene:&Scene)->CmdResult{
        for c in self.items[..self.applied].iter().rev(){c.preflight_revert(scene)?;}
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {let _=self.try_revert(scene);}
    fn try_revert(&mut self,scene:&mut Scene)->CmdResult{
        self.preflight_revert(scene)?;
        for i in (0..self.applied).rev(){
            if let Err(error)=self.items[i].try_revert(scene){
                // A post-preflight external file race can still fail. Never
                // overwrite the external edit; best-effort restore prior state.
                for j in i+1..self.applied{
                    if let Err(restore)=self.items[j].apply(scene){
                        return Err(format!("{error}; undo rollback failed: {restore}"));
                    }
                }
                return Err(error);
            }
        }
        Ok(())
    }
    fn can_merge(&self, next: &dyn Command) -> bool {
        match next.as_any().downcast_ref::<Batch>() {
            Some(o) => o.label == self.label && o.items.len() == self.items.len()
                && self.items.iter().zip(o.items.iter()).all(|(a, b)| a.can_merge(b.as_ref())),
            None => false,
        }
    }
    fn merge(&mut self, next: &dyn Command) {
        if let Some(o) = next.as_any().downcast_ref::<Batch>() {
            for (a, b) in self.items.iter_mut().zip(o.items.iter()) {
                a.merge(b.as_ref());
            }
        }
    }
    any_impl!();
}

/// Edit of a ScriptableObject asset file. It doesn't touch the scene; it rewrites the file,
/// so data assets share the one undo history with scene edits.
pub struct EditDataAsset {
    repo: std::rc::Rc<dyn crate::application::ports::AssetRepository>,
    pub url: String,
    before: crate::domain::scriptable::ScriptableAsset,
    after: crate::domain::scriptable::ScriptableAsset,
}

impl EditDataAsset {
    pub fn new(
        repo: std::rc::Rc<dyn crate::application::ports::AssetRepository>,
        url: &str,
        before: crate::domain::scriptable::ScriptableAsset,
        after: crate::domain::scriptable::ScriptableAsset,
    ) -> Self {
        Self { repo, url: url.to_owned(), before, after }
    }
}

impl Command for EditDataAsset {
    fn check_editor_lock(&self,_scene:&Scene,_locked:&dyn Fn(NodeId)->bool)->CmdResult{
        Ok(())
    }
    fn label(&self) -> String {
        format!("Edit {}", self.url.rsplit('/').next().unwrap_or(&self.url))
    }
    fn apply(&mut self, _scene: &mut Scene) -> CmdResult {
        self.repo.write_text(&self.url, &self.after.to_json())
    }
    fn revert(&mut self, _scene: &mut Scene) {
        let _ = self.repo.write_text(&self.url, &self.before.to_json());
    }
    fn can_merge(&self, next: &dyn Command) -> bool {
        matches!(next.as_any().downcast_ref::<EditDataAsset>(), Some(o) if o.url == self.url)
    }
    fn merge(&mut self, next: &dyn Command) {
        if let Some(o) = next.as_any().downcast_ref::<EditDataAsset>() {
            self.after = o.after.clone();
        }
    }
    any_impl!();
}

/// Set or clear prefab links on nodes (create prefab, apply, unlink).
pub struct SetPrefabLinks {
    pub changes: Vec<(NodeId, Option<crate::domain::prefab::PrefabLink>)>,
    old: Vec<(NodeId, Option<crate::domain::prefab::PrefabLink>)>,
    label: String,
}

impl SetPrefabLinks {
    pub fn new(label: &str, changes: Vec<(NodeId, Option<crate::domain::prefab::PrefabLink>)>) -> Self {
        Self { changes, old: Vec::new(), label: label.to_owned() }
    }
}

impl Command for SetPrefabLinks {
    fn check_editor_lock(&self,_scene:&Scene,locked:&dyn Fn(NodeId)->bool)->CmdResult{
        for (id,_) in &self.changes{ensure_unlocked(*id,locked)?;}
        Ok(())
    }
    fn label(&self) -> String {
        self.label.clone()
    }
    fn apply(&mut self, scene: &mut Scene) -> CmdResult {
        self.old.clear();
        for (id, link) in &self.changes {
            let n = scene.node_mut(*id).ok_or("node not found")?;
            self.old.push((*id, std::mem::replace(&mut n.prefab, link.clone())));
        }
        Ok(())
    }
    fn revert(&mut self, scene: &mut Scene) {
        for (id, link) in self.old.iter().rev() {
            if let Some(n) = scene.node_mut(*id) {
                n.prefab = link.clone();
            }
        }
    }
    any_impl!();
}

/// Rewrite a text asset (prefab file) as an undoable step.
pub struct WriteAssetText {
    repo: std::rc::Rc<dyn crate::application::ports::AssetRepository>,
    pub url: String,
    before: Option<String>,
    after: String,
}

impl WriteAssetText {
    pub fn new(repo: std::rc::Rc<dyn crate::application::ports::AssetRepository>, url: &str, before: Option<String>, after: String) -> Self {
        Self { repo, url: url.to_owned(), before, after }
    }
}

impl Command for WriteAssetText {
    fn check_editor_lock(&self,_scene:&Scene,_locked:&dyn Fn(NodeId)->bool)->CmdResult{
        Ok(())
    }
    fn label(&self) -> String {
        format!("Write {}", self.url.rsplit('/').next().unwrap_or(&self.url))
    }
    fn apply(&mut self, _scene: &mut Scene) -> CmdResult {
        let before=self.before.as_deref().ok_or("Missing prefab source baseline")?;
        self.repo.write_text_checked(&self.url,before,&self.after)
    }
    fn revert(&mut self, scene: &mut Scene) {let _=self.try_revert(scene);}
    fn preflight_revert(&self,_scene:&Scene)->CmdResult{
        if self.repo.read_text(&self.url)?!=self.after{return Err(format!("Cannot undo: {} changed outside this session",self.url));}
        Ok(())
    }
    fn try_revert(&mut self,_scene:&mut Scene)->CmdResult{
        let before=self.before.as_deref().ok_or("Missing prefab source baseline")?;
        self.repo.write_text_checked(&self.url,&self.after,before)
    }
    any_impl!();
}

/// Incremental edits may merge only across contiguous versions of one file.
pub(super) struct EditAssetText {
    pub repo: std::rc::Rc<dyn crate::application::ports::AssetRepository>,
    pub url: String,
    pub before: String,
    pub after: String,
}

impl Command for EditAssetText {
    fn check_editor_lock(&self,_scene:&Scene,_locked:&dyn Fn(NodeId)->bool)->CmdResult{
        Ok(())
    }
    fn label(&self) -> String { format!("Edit {}", self.url.rsplit('/').next().unwrap_or(&self.url)) }

    fn apply(&mut self, _: &mut Scene) -> CmdResult {
        if self.repo.read_text(&self.url)? != self.before {
            return Err(format!("{} changed on disk. Reload before editing.", self.url));
        }
        self.repo.write_text_checked(&self.url, &self.before, &self.after)
    }

    fn revert(&mut self, scene: &mut Scene) {
        let _ = self.try_revert(scene);
    }

    fn preflight_revert(&self,_scene:&Scene)->CmdResult{
        if self.repo.read_text(&self.url)?!=self.after{return Err(format!("Cannot undo: {} changed on disk",self.url));}
        Ok(())
    }

    fn try_revert(&mut self, _: &mut Scene) -> CmdResult {
        if self.repo.read_text(&self.url)? != self.after {
            return Err(format!("Cannot undo: {} changed on disk", self.url));
        }
        self.repo.write_text_checked(&self.url, &self.after, &self.before)
    }

    fn can_merge(&self, next: &dyn Command) -> bool {
        next.as_any().downcast_ref::<Self>()
            .is_some_and(|n| self.url == n.url && self.after == n.before)
    }

    fn merge(&mut self, next: &dyn Command) {
        if let Some(n) = next.as_any().downcast_ref::<Self>() { self.after.clone_from(&n.after); }
    }
    any_impl!();
}
