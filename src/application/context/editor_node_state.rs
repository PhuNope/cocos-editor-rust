//! Session-local authoring policy. Never stored in Node, Scene, prefab,
//! recovery or build snapshots. Parked alongside the owning graph.
use super::{EditorContext, NodeId, Scene};
use std::collections::BTreeSet;

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum EditorSelectionFilter {
    #[default] All, Visual2D, Mesh3D, CameraLight, Physics,
}

impl EditorSelectionFilter {
    pub const ALL:[Self;5]=[Self::All,Self::Visual2D,Self::Mesh3D,Self::CameraLight,Self::Physics];
    pub fn label(self)->&'static str{
        match self{Self::All=>"All",Self::Visual2D=>"Visual 2D",Self::Mesh3D=>"Mesh 3D",Self::CameraLight=>"Camera / Light",Self::Physics=>"Physics"}
    }
    pub fn key(self)->&'static str{
        match self{Self::All=>"all",Self::Visual2D=>"visual-2d",Self::Mesh3D=>"mesh-3d",Self::CameraLight=>"camera-light",Self::Physics=>"physics"}
    }
    pub fn from_key(key:&str)->Option<Self>{Self::ALL.into_iter().find(|f|f.key()==key)}
    fn matches(self,node:&crate::domain::Node)->bool{
        self==Self::All||node.components.iter().any(|c|{
            let t=c.type_id.as_str();
            match self{
                Self::All=>true,
                Self::Visual2D=>matches!(t,"cc.Sprite"|"cc.SpriteRenderer"|"cc.Label"|"cc.RichText"|"cc.Graphics"|"cc.ParticleSystem2D"|"cc.TiledMap"|"cc.Mask"),
                Self::Mesh3D=>matches!(t,"cc.MeshRenderer"|"cc.SkinnedMeshRenderer"|"cc.MeshRenderer3D"),
                Self::CameraLight=>t=="cc.Camera"||t.ends_with("Light"),
                Self::Physics=>t.contains("Collider")||t.contains("RigidBody")||t.contains("Joint"),
            }
        })
    }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct EditorNodeFlags {
    pub hidden_local:bool,
    pub locked_local:bool,
    pub hidden:bool,
    pub locked:bool,
    pub isolated_out:bool,
}

#[derive(Default)]
pub(super) struct EditorNodeState {
    hidden:BTreeSet<NodeId>,
    locked:BTreeSet<NodeId>,
    isolate:BTreeSet<NodeId>,
    filter:EditorSelectionFilter,
    revision:u64,
    guides: crate::application::scene_guides::SceneGuides,
}

impl EditorNodeState{
    fn inherited(set:&BTreeSet<NodeId>,scene:&Scene,id:NodeId)->bool{
        if set.is_empty(){return false;}
        let mut cursor=Some(id);
        while let Some(node)=cursor{
            if set.contains(&node){return true;}
            cursor=scene.node(node).and_then(|n|n.parent);
        }
        false
    }
    fn flags(&self,scene:&Scene,id:NodeId)->EditorNodeFlags{
        EditorNodeFlags{
            hidden_local:self.hidden.contains(&id),locked_local:self.locked.contains(&id),
            hidden:Self::inherited(&self.hidden,scene,id),locked:Self::inherited(&self.locked,scene,id),
            isolated_out:!self.isolate.is_empty()&&!Self::inherited(&self.isolate,scene,id),
        }
    }
    fn can_select(&self,scene:&Scene,id:NodeId)->bool{
        let Some(node)=scene.node(id)else{return false};
        let flags=self.flags(scene,id);
        !flags.hidden&&!flags.locked&&!flags.isolated_out&&self.filter.matches(node)
    }
    fn bump(&mut self){self.revision=self.revision.checked_add(1).expect("editor node state revision exhausted");}
    fn prune(&mut self,scene:&Scene){
        let before=(self.hidden.len(),self.locked.len(),self.isolate.len());
        self.hidden.retain(|id|scene.contains(*id));
        self.locked.retain(|id|scene.contains(*id));
        self.isolate.retain(|id|scene.contains(*id));
        if before!=(self.hidden.len(),self.locked.len(),self.isolate.len()){self.bump();}
    }
}

impl EditorContext{
    pub fn scene_guides(&self)->&crate::application::scene_guides::SceneGuides{&self.editor_nodes.guides}
    pub fn scene_guides_mut(&mut self)->&mut crate::application::scene_guides::SceneGuides{&mut self.editor_nodes.guides}
    pub fn editor_node_flags(&self,id:NodeId)->EditorNodeFlags{self.editor_nodes.flags(&self.scene,id)}
    pub fn editor_node_hidden(&self,id:NodeId)->bool{self.editor_nodes.flags(&self.scene,id).hidden}
    pub fn editor_node_locked(&self,id:NodeId)->bool{
        EditorNodeState::inherited(&self.editor_nodes.locked,&self.scene,id)
    }
    pub fn editor_node_visible(&self,id:NodeId)->bool{
        let f=self.editor_nodes.flags(&self.scene,id);
        self.scene.contains(id)&&!f.hidden&&!f.isolated_out
    }
    pub fn editor_can_select(&self,id:NodeId)->bool{self.editor_nodes.can_select(&self.scene,id)}
    pub fn editor_selection_filter(&self)->EditorSelectionFilter{self.editor_nodes.filter}
    pub fn editor_isolated(&self)->bool{!self.editor_nodes.isolate.is_empty()}
    pub fn editor_has_locks(&self)->bool{!self.editor_nodes.locked.is_empty()}
    pub fn editor_node_state_revision(&self)->u64{self.editor_nodes.revision}
    pub fn editor_node_counts(&self)->(usize,usize){(self.editor_nodes.hidden.len(),self.editor_nodes.locked.len())}
    pub fn editor_subtree_locked(&self,id:NodeId)->bool{
        self.editor_node_locked(id)||self.editor_nodes.locked.iter().any(|locked|self.scene.is_ancestor(id,*locked))
    }
    fn editable_flag_target(&self,id:NodeId)->bool{
        self.scene.contains(id)&&(id!=self.scene.root||self.prefab_edit.is_some())
    }
    fn editor_state_changed(&mut self){
        self.editor_nodes.bump();
        self.history.end_gesture();
        self.discard_layout_import_preview();
        self.normalize_editor_selection();
    }
    pub fn normalize_editor_selection(&mut self){
        let scene=&self.scene;let flags=&self.editor_nodes;
        self.selection.retain_nodes(|id|flags.can_select(scene,id));
    }
    pub(super) fn prune_editor_node_state(&mut self){
        self.editor_nodes.prune(&self.scene);
        self.normalize_editor_selection();
    }
    pub fn set_editor_node_hidden(&mut self,id:NodeId,value:bool)->bool{
        if !self.editable_flag_target(id){return false;}
        let changed=if value{self.editor_nodes.hidden.insert(id)}else{self.editor_nodes.hidden.remove(&id)};
        if changed{self.editor_state_changed();}
        true
    }
    pub fn set_editor_node_locked(&mut self,id:NodeId,value:bool)->bool{
        if !self.editable_flag_target(id){return false;}
        let changed=if value{self.editor_nodes.locked.insert(id)}else{self.editor_nodes.locked.remove(&id)};
        if changed{self.editor_state_changed();}
        true
    }
    pub fn hide_editor_selection(&mut self){
        let ids=self.selection.nodes().to_vec();
        let mut changed=false;
        for id in ids{if self.editable_flag_target(id){changed|=self.editor_nodes.hidden.insert(id);}}
        if changed{self.editor_state_changed();}
    }
    pub fn lock_editor_selection(&mut self){
        let ids=self.selection.nodes().to_vec();
        let mut changed=false;
        for id in ids{if self.editable_flag_target(id){changed|=self.editor_nodes.locked.insert(id);}}
        if changed{self.editor_state_changed();}
    }
    pub fn isolate_editor_selection(&mut self)->bool{
        let roots:BTreeSet<_>=self.selection.nodes().iter().copied().filter(|id|self.editable_flag_target(*id)&&self.editor_can_select(*id)).collect();
        if roots.is_empty(){return false;}
        if self.editor_nodes.isolate!=roots{self.editor_nodes.isolate=roots;self.editor_state_changed();}
        true
    }
    pub fn clear_editor_isolate(&mut self){
        if !self.editor_nodes.isolate.is_empty(){self.editor_nodes.isolate.clear();self.editor_state_changed();}
    }
    pub fn show_all_editor_nodes(&mut self){
        if !self.editor_nodes.hidden.is_empty(){self.editor_nodes.hidden.clear();self.editor_state_changed();}
    }
    pub fn unlock_all_editor_nodes(&mut self){
        if !self.editor_nodes.locked.is_empty(){self.editor_nodes.locked.clear();self.editor_state_changed();}
    }
    pub fn set_editor_selection_filter(&mut self,filter:EditorSelectionFilter){
        if filter!=self.editor_nodes.filter{self.editor_nodes.filter=filter;self.editor_state_changed();}
    }
    pub(super) fn refuse_editor_locked(&mut self,id:NodeId,subtree:bool)->bool{
        if if subtree{self.editor_subtree_locked(id)}else{self.editor_node_locked(id)}{
            self.console.warn("Unlock the protected node or descendant before editing");
            true
        }else{false}
    }
}
