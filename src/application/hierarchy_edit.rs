//! Detached hierarchy plans. All operations bind to the active stage and
//! authored graph, reserve IDs on a scratch Scene, and commit one history entry.
use std::collections::{BTreeMap,BTreeSet};
use crate::domain::{NodeId,ComponentId,Scene,Subtree,Value};
use super::{EditorContext,Selection,commands::{Batch,Command,InsertSubtree,NodeField,ReparentForest,SetNodeField},ports::SceneRevision};

const MAX_SELECTION:usize=256;
const MAX_COPY_NODES:usize=8192;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RenameSpec{
    pub pattern:String,
    pub find:String,
    pub replace:String,
    pub start:u32,
    pub padding:u8,
}
impl Default for RenameSpec{
    fn default()->Self{Self{pattern:"{name}_{n}".into(),find:String::new(),replace:String::new(),start:1,padding:2}}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct HierarchyDestination{
    pub parent:NodeId,
    /// Boundary in the original destination child list, before removing any roots.
    pub index:usize,
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub enum HierarchyOperation{
    Rename(RenameSpec),
    Duplicate{copies:usize},
    Reparent(HierarchyDestination),
}

#[derive(Clone,Debug)]
pub struct HierarchyChange{
    pub node:NodeId,
    pub before:String,
    pub after:String,
    pub destination:String,
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct ReferenceStats{
    pub remapped:usize,
    pub retained:usize,
    pub cleared:usize,
    pub detached_prefab_links:usize,
}
impl ReferenceStats{
    fn add(&mut self,other:Self){
        self.remapped+=other.remapped;self.retained+=other.retained;self.cleared+=other.cleared;
        self.detached_prefab_links+=other.detached_prefab_links;
    }
}

struct StageStamp{
    epoch:u64,
    history:u64,
    editor_state:u64,
    selection:Vec<NodeId>,
    graph:SceneRevision,
}

pub struct HierarchyEditPlan{
    stamp:StageStamp,
    rows:Vec<HierarchyChange>,
    stats:ReferenceStats,
    commands:Vec<Box<dyn Command>>,
    label:&'static str,
    result_selection:Option<Vec<NodeId>>,
}

fn idle(ctx:&EditorContext)->bool{
    !ctx.playing&&!ctx.runtime_reserved()&&!ctx.build_busy()&&!ctx.packages_busy()
        &&ctx.pending_scene_close().is_none()&&ctx.pending_prefab_close().is_none()
}
fn capture_stamp(ctx:&EditorContext)->Result<StageStamp,String>{
    if !idle(ctx){return Err("Finish Play/build/package or close confirmation before hierarchy editing".into());}
    ctx.scene.validate_loaded_graph()?;
    Ok(StageStamp{epoch:ctx.scene_document_epoch(),history:ctx.history.version(),editor_state:ctx.editor_node_state_revision(),
        selection:ctx.selection.nodes().to_vec(),graph:SceneRevision::of_scene(&ctx.scene)?})
}
fn ordered(ctx:&EditorContext,ids:&[NodeId],roots:bool)->Result<Vec<NodeId>,String>{
    if ids.is_empty()||ids.len()>MAX_SELECTION{return Err("Select 1–256 nodes".into());}
    let set:BTreeSet<_>=ids.iter().copied().collect();
    if set.len()!=ids.len(){return Err("Duplicate selection identity".into());}
    for &id in ids{
        if !ctx.editor_can_select(id){return Err("Selection contains a missing, locked, hidden or filtered node".into());}
        if id==ctx.scene.root&&(roots||ctx.prefab_edit_url().is_none()){return Err("Scene root cannot be edited by this operation".into());}
    }
    let result:Vec<_>=ctx.scene.descendants(ctx.scene.root).into_iter().filter(|id|set.contains(id))
        .filter(|id|!roots||!set.iter().any(|other|other!=id&&ctx.scene.is_ancestor(*other,*id))).collect();
    if result.is_empty(){return Err("No editable roots".into());}
    Ok(result)
}

fn valid_name(name:&str)->bool{
    !name.trim().is_empty()&&name==name.trim()&&name.chars().count()<=128
        &&!name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'))
}
fn render_name(spec:&RenameSpec,original:&str,i:usize)->Result<String,String>{
    if spec.pattern.len()>512||spec.find.len()>512||spec.replace.len()>512||!(1..=6).contains(&spec.padding){
        return Err("Rename pattern/find/replace or padding outside limits".into());
    }
    let base=if spec.find.is_empty(){original.to_owned()}else{original.replace(spec.find.as_str(),spec.replace.as_str())};
    let number=spec.start.checked_add(u32::try_from(i).map_err(|_|"Number overflow")?).ok_or("Number overflow")?;
    let number=format!("{:0width$}",number,width=usize::from(spec.padding));
    // Parse the pattern, not the substituted node name: literal braces in
    // original names are not interpreted as additional template tokens.
    let mut result=String::new();
    let mut rest=spec.pattern.as_str();
    while let Some(at)=rest.find(['{','}']){
        result.push_str(&rest[..at]);
        rest=&rest[at..];
        if let Some(next)=rest.strip_prefix("{name}"){result.push_str(&base);rest=next;}
        else if let Some(next)=rest.strip_prefix("{n}"){result.push_str(&number);rest=next;}
        else{return Err("Use only {name} and {n} in the rename pattern".into());}
    }
    result.push_str(rest);
    if !valid_name(&result){return Err("Generated node name must be 1–128 characters, without slashes/control characters or edge whitespace".into());}
    Ok(result)
}
fn sibling_names(scene:&Scene,parent:NodeId)->BTreeSet<String>{
    scene.node(parent).into_iter().flat_map(|p|p.children.iter()).filter_map(|id|scene.node(*id)).map(|n|n.name.clone()).collect()
}
fn reserve_name(used:&mut BTreeSet<String>,base:&str)->Result<String,String>{
    if used.insert(base.into()){return Ok(base.into());}
    for i in 1..100_000{
        let name=format!("{base}-{i:03}");
        if used.insert(name.clone()){return Ok(name);}
    }
    Err("No available sibling name".into())
}

fn rewrite_reference(value:&mut Value,map:&BTreeMap<NodeId,NodeId>,source:&Scene,stats:&mut ReferenceStats){
    match value{
        Value::Node(Some(id))=>{
            if let Some(new)=map.get(id){*id=*new;stats.remapped+=1;}
            else if source.contains(*id){stats.retained+=1;}
            else{*value=Value::Node(None);stats.cleared+=1;}
        }
        Value::Array(items)=>for v in items{rewrite_reference(v,map,source,stats);},
        Value::Object{fields,..}=>for v in fields.values_mut(){rewrite_reference(v,map,source,stats);},
        _=>{}
    }
}

/// Allocate all node IDs before rewriting any Value. This is deliberately not
/// used for prefab asset instantiation, whose external/global identity rules
/// differ. Existing stage-bound Copy/Paste supplies snapshots from this graph.
pub(super) fn clone_forest(source:&Scene,allocator:&mut Scene,trees:&[Subtree])->Result<(Vec<Subtree>,ReferenceStats),String>{
    use crate::domain::semantic::managed_prefab as managed;
    let mut originals=BTreeMap::new();
    let mut ids=BTreeSet::new();
    let mut count=0usize;
    for tree in trees{
        if !tree.nodes.iter().any(|n|n.id==tree.root){return Err("Copied root is missing".into());}
        for node in &tree.nodes{
            if !ids.insert(node.id.0)||originals.insert(node.id,node).is_some(){return Err("Copied subtrees overlap".into());}
            for component in &node.components{
                if !ids.insert(component.id.0){return Err("Copied component identity collides".into());}
            }
            count=count.checked_add(1+node.components.len()).ok_or("Copy size overflow")?;
        }
    }
    if originals.len()>MAX_COPY_NODES||!allocator.can_allocate_ids(count){return Err("Copied forest exceeds limits or node IDs exhausted".into());}
    let mut map=BTreeMap::new();
    for tree in trees{for node in &tree.nodes{map.insert(node.id,NodeId(allocator.alloc_id()));}}
    let component_map:managed::ComponentMap=trees.iter().flat_map(|t|&t.nodes).flat_map(|n|&n.components).map(|c|(c.id,ComponentId(allocator.alloc_id()))).collect();
    let (mut scoped_nodes,mut scoped_components)=managed::identity_maps(&source.nodes().cloned().collect::<Vec<_>>());
    scoped_nodes.extend(map.iter().map(|(a,b)|(*a,*b)));scoped_components.extend(component_map.iter().map(|(a,b)|(*a,*b)));
    let mut stats=ReferenceStats::default();
    let mut result=Vec::new();
    for tree in trees{
        let mut nodes=Vec::new();
        for node in &tree.nodes{
            let mut copy=node.clone();
            copy.id=map[&node.id];
            copy.parent=if node.id==tree.root{tree.parent}else{
                Some(*map.get(&node.parent.ok_or("Copied child parent missing")?).ok_or("Copied child parent outside forest")?)
            };
            copy.children=node.children.iter().map(|id|map.get(id).copied().ok_or("Copied child missing")).collect::<Result<_,_>>()?;
            for component in &mut copy.components{
                component.id=component_map[&component.id];
                stats.remapped+=managed::remap(&mut component.props,&scoped_nodes,&scoped_components)?;
                for value in component.props.values_mut(){rewrite_reference(value,&map,source,&mut stats);}
            }
            // Preserve complete instance identity but detach links from any
            // partial copied branch. Nested complete instance roots remain linked.
            if let Some(link)=&node.prefab{
                let mut owner=Some(node.id);
                let mut complete=false;
                let mut remaining=originals.len()+1;
                while let Some(id)=owner{
                    if remaining==0{return Err("Copied prefab ancestry loops".into());}remaining-=1;
                    let Some(parent)=originals.get(&id)else{break};
                    if parent.prefab.as_ref().is_some_and(|l|l.root&&l.asset==link.asset){
                        complete=true;break;
                    }
                    owner=parent.parent;
                }
                if !complete{copy.prefab=None;stats.detached_prefab_links+=1;}else if let Some(link)=copy.prefab.as_mut(){link.remap_components(&component_map);
                    link.outer_scopes.retain(|asset,_|originals.values().any(|n|n.prefab.as_ref().is_some_and(|l|l.root&&l.asset==*asset)));}
            }
            nodes.push(copy);
        }
        result.push(Subtree{root:map[&tree.root],parent:tree.parent,index:tree.index,nodes});
    }
    Ok((result,stats))
}

impl HierarchyEditPlan{
    pub fn rows(&self)->&[HierarchyChange]{&self.rows}
    pub fn reference_stats(&self)->ReferenceStats{self.stats}
    pub fn is_current(&self,ctx:&EditorContext)->bool{
        idle(ctx)&&self.stamp.epoch==ctx.scene_document_epoch()&&self.stamp.history==ctx.history.version()
            &&self.stamp.editor_state==ctx.editor_node_state_revision()&&self.stamp.selection.as_slice()==ctx.selection.nodes()
    }
    pub fn prepare(ctx:&EditorContext,operation:HierarchyOperation)->Result<Self,String>{
        let stamp=capture_stamp(ctx)?;
        match operation{
            HierarchyOperation::Rename(spec)=>Self::rename(ctx,stamp,&spec),
            HierarchyOperation::Duplicate{copies}=>{
                let roots=ordered(ctx,ctx.selection.nodes(),true)?;
                let trees=roots.iter().map(|id|ctx.scene.snapshot(*id).ok_or("Source disappeared")).collect::<Result<Vec<_>,_>>()?;
                Self::duplicate(ctx,stamp,&trees,copies,None)
            }
            HierarchyOperation::Reparent(destination)=>{
                let roots=ordered(ctx,ctx.selection.nodes(),true)?;
                Self::reparent(ctx,stamp,&roots,destination)
            }
        }
    }

    pub fn prepare_group(ctx:&EditorContext)->Result<Self,String>{
        use crate::application::commands::ReparentForest;
        let stamp=capture_stamp(ctx)?;
        let roots=ordered(ctx,ctx.selection.nodes(),true)?;
        if roots.len()<2{return Err("Select at least two sibling branches to group".into());}
        if roots.iter().any(|n|ctx.editor_subtree_locked(*n)||ctx.stage_node_inherited(*n)){
            return Err("Unlock branches or edit the base prefab before grouping inherited nodes".into());
        }
        let parent=ctx.scene.node(roots[0]).and_then(|n|n.parent).ok_or("Group parent missing")?;
        if roots.iter().any(|id|ctx.scene.node(*id).and_then(|n|n.parent)!=Some(parent)){
            return Err("Group requires sibling branches (preserves local/world transforms)".into());
        }
        let position=ctx.scene.index_in_parent(roots[0]).ok_or("Group position missing")?;
        let mut scratch=ctx.scene.clone();
        if !scratch.can_allocate_ids(1){return Err("Node IDs exhausted".into());}
        let name=scratch.unique_child_name(parent,"Group");
        let group=scratch.create_node(parent,&name,Some(position)).map_err(|e|e.to_string())?;
        let tree=scratch.snapshot(group).ok_or("Group creation failed")?;
        let movement=ReparentForest::prepare(&scratch,&roots,group,0)?.ok_or("No group move")?;
        let rows=roots.iter().map(|id|HierarchyChange{node:*id,before:parent_label(&ctx.scene,Some(parent)),
            after:ctx.scene.node(*id).unwrap().name.clone(),destination:format!("{name} #{}",group.0)}).collect();
        let commands:Vec<Box<dyn Command>>=vec![Box::new(InsertSubtree::new("Create Group",tree)),Box::new(movement)];
        Ok(Self{stamp,rows,stats:Default::default(),commands,label:"Group nodes",result_selection:Some(vec![group])})
    }

    pub fn prepare_ungroup(ctx:&EditorContext)->Result<Self,String>{
        use crate::domain::Vec3;
        use crate::application::commands::RemoveNode;
        let stamp=capture_stamp(ctx)?;
        let roots=ordered(ctx,ctx.selection.nodes(),true)?;
        if roots.len()!=1{return Err("Select one plain identity wrapper to ungroup".into());}
        let group=roots[0];
        let node=ctx.scene.node(group).ok_or("Group missing")?;
        if node.children.is_empty()||!node.components.is_empty()||node.prefab.is_some()||!node.tag.is_empty()||!node.active
            ||node.position!=Vec3::ZERO||node.rotation!=Vec3::ZERO||node.scale!=Vec3::ONE{
            return Err("Ungroup requires an active plain identity wrapper with children, no components, prefab or tag".into());
        }
        if ctx.editor_subtree_locked(group)||ctx.scene.descendants(group).iter().any(|id|ctx.stage_node_inherited(*id)){
            return Err("Unlock branches or edit the base prefab before ungrouping".into());
        }
        if ctx.scene.nodes().any(|n|n.components.iter().any(|c|c.props.values().any(|v|v.references_node(group)))){
            return Err("Group has a serialized node reference; clear it before ungrouping".into());
        }
        let parent=node.parent.ok_or("Group parent missing")?;
        let index=ctx.scene.index_in_parent(group).ok_or("Group index missing")?;
        let children=node.children.clone();
        let movement=ReparentForest::prepare(&ctx.scene,&children,parent,index)?.ok_or("No ungroup move")?;
        let rows=children.iter().map(|id|HierarchyChange{node:*id,before:node.name.clone(),
            after:ctx.scene.node(*id).unwrap().name.clone(),destination:parent_label(&ctx.scene,Some(parent))}).collect();
        let commands:Vec<Box<dyn Command>>=vec![Box::new(movement),Box::new(RemoveNode::new(group))];
        Ok(Self{stamp,rows,stats:Default::default(),commands,label:"Ungroup nodes",result_selection:Some(children)})
    }

    pub fn prepare_move(ctx:&EditorContext,ids:&[NodeId],destination:HierarchyDestination)->Result<Self,String>{
        let stamp=capture_stamp(ctx)?;
        let roots=ordered(ctx,ids,true)?;
        Self::reparent(ctx,stamp,&roots,destination)
    }

    pub(crate) fn prepare_paste(ctx:&EditorContext,trees:&[Subtree],destination:HierarchyDestination)->Result<Self,String>{
        let stamp=capture_stamp(ctx)?;
        Self::duplicate(ctx,stamp,trees,1,Some(destination))
    }

    fn rename(ctx:&EditorContext,stamp:StageStamp,spec:&RenameSpec)->Result<Self,String>{
        let ids=ordered(ctx,ctx.selection.nodes(),false)?;
        let mut names=BTreeMap::new();
        for (i,id) in ids.iter().enumerate(){names.insert(*id,render_name(spec,&ctx.scene.node(*id).unwrap().name,i)?);}
        // Evaluate FINAL sibling names together, including unchanged siblings.
        for id in &ids{
            let n=ctx.scene.node(*id).unwrap();
            if let Some(parent)=n.parent{
                let new=&names[id];
                if ctx.scene.node(parent).unwrap().children.iter().filter(|other|*other!=id)
                    .any(|other|names.get(other).map(String::as_str).or_else(||ctx.scene.node(*other).map(|n|n.name.as_str()))==Some(new.as_str())){
                    return Err(format!("Sibling name already exists: {new}"));
                }
            }
        }
        let mut rows=Vec::new();let mut commands:Vec<Box<dyn Command>>=Vec::new();
        for id in ids{
            let node=ctx.scene.node(id).unwrap();let after=names.remove(&id).unwrap();
            if node.name!=after{
                rows.push(HierarchyChange{node:id,before:node.name.clone(),after:after.clone(),destination:parent_label(&ctx.scene,node.parent)});
                commands.push(Box::new(SetNodeField::new(id,NodeField::Name(after))));
            }
        }
        Ok(Self{stamp,rows,stats:Default::default(),commands,label:"Batch Rename",result_selection:None})
    }

    fn duplicate(ctx:&EditorContext,stamp:StageStamp,trees:&[Subtree],copies:usize,paste:Option<HierarchyDestination>)->Result<Self,String>{
        if trees.is_empty()||trees.len()>MAX_SELECTION||!(1..=10).contains(&copies){return Err("Select 1–256 roots and 1–10 copy groups".into());}
        let total=trees.iter().try_fold(0usize,|n,t|n.checked_add(t.nodes.len())).and_then(|n|n.checked_mul(copies)).ok_or("Copy size overflow")?;
        if total>MAX_COPY_NODES{return Err("Copied forest exceeds 8192 nodes".into());}
        // All parents checked before allocating even scratch IDs.
        for tree in trees{
            let parent=paste.map(|d|d.parent).or(tree.parent).ok_or("Copy destination missing")?;
            if !ctx.scene.contains(parent)||ctx.editor_node_locked(parent){return Err("Copy destination missing or locked".into());}
        }
        let total_components=trees.iter().flat_map(|tree|tree.nodes.iter()).try_fold(0usize,|n,node|n.checked_add(node.components.len())).and_then(|n|n.checked_mul(copies)).ok_or("Copy component size overflow")?;
        if total_components>65_536{return Err("Copied forest exceeds 65536 components".into());}
        let mut allocator=ctx.scene.clone();
        let mut groups=Vec::new();let mut stats=ReferenceStats::default();
        for _ in 0..copies{let (group,references)=clone_forest(&ctx.scene,&mut allocator,trees)?;groups.push(group);stats.add(references);}
        let mut names:BTreeMap<NodeId,BTreeSet<String>>=BTreeMap::new();
        let mut inserted:BTreeMap<NodeId,usize>=BTreeMap::new();
        let mut rows=Vec::new();let mut commands:Vec<Box<dyn Command>>=Vec::new();let mut selection=Vec::new();
        for (i,source) in trees.iter().enumerate(){
            let parent=paste.map(|d|d.parent).or(source.parent).expect("checked destination");
            let base_index=if let Some(d)=paste{d.index.min(ctx.scene.node(parent).unwrap().children.len())}else{source.index+1};
            let original=source.nodes.iter().find(|n|n.id==source.root).ok_or("Copied root missing")?;
            let used=names.entry(parent).or_insert_with(||sibling_names(&ctx.scene,parent));
            let offset=inserted.entry(parent).or_default();
            for group in &mut groups{
                let copy=&mut group[i];
                copy.parent=Some(parent);copy.index=base_index+*offset;*offset+=1;
                let root=copy.nodes.iter_mut().find(|n|n.id==copy.root).ok_or("New root missing")?;
                root.name=reserve_name(used,&original.name)?;
                rows.push(HierarchyChange{node:source.root,before:original.name.clone(),after:root.name.clone(),destination:parent_label(&ctx.scene,Some(parent))});
                selection.push(copy.root);
                commands.push(Box::new(InsertSubtree::new("Copy subtree",copy.clone())));
            }
        }
        Ok(Self{stamp,rows,stats,commands,label:if paste.is_some(){"Paste nodes"}else{"Duplicate nodes"},result_selection:Some(selection)})
    }

    fn reparent(ctx:&EditorContext,stamp:StageStamp,roots:&[NodeId],destination:HierarchyDestination)->Result<Self,String>{
        if roots.iter().any(|id|ctx.stage_node_inherited(*id)){return Err("Inherited node order/parent is owned by the base prefab".into());}
        if ctx.editor_node_locked(destination.parent)||roots.iter().any(|id|ctx.editor_subtree_locked(*id)){
            return Err("Unlock protected branches or destination before moving nodes".into());
        }
        let command=ReparentForest::prepare(&ctx.scene,roots,destination.parent,destination.index)?;
        let mut rows=Vec::new();let mut commands:Vec<Box<dyn Command>>=Vec::new();
        if let Some(command)=command{
            for id in roots{
                let node=ctx.scene.node(*id).unwrap();
                rows.push(HierarchyChange{node:*id,before:parent_label(&ctx.scene,node.parent),after:node.name.clone(),
                    destination:parent_label(&ctx.scene,Some(destination.parent))});
            }
            commands.push(Box::new(command));
        }
        Ok(Self{stamp,rows,stats:Default::default(),commands,label:"Reparent nodes",result_selection:Some(roots.to_vec())})
    }

    pub fn apply(mut self,ctx:&mut EditorContext)->Result<usize,String>{
        if !self.is_current(ctx)||SceneRevision::of_scene(&ctx.scene)?!=self.stamp.graph{
            return Err("Scene, stage, selection or editor flags changed; preview again".into());
        }
        let count=self.rows.len();
        if self.commands.is_empty(){return Ok(0);}
        let cmd=if self.commands.len()==1&&self.label=="Reparent nodes"{self.commands.pop().unwrap()}
            else{Box::new(Batch::new(self.label,self.commands)) as Box<dyn Command>};
        if !ctx.execute(cmd){return Err("Hierarchy command rejected; inspect Console".into());}
        if let Some(ids)=self.result_selection{ctx.selection.set(Selection::Nodes(ids));ctx.normalize_editor_selection();}
        Ok(count)
    }
}

fn parent_label(scene:&Scene,parent:Option<NodeId>)->String{
    parent.and_then(|id|scene.node(id).map(|n|format!("{} #{}",n.name,id.0))).unwrap_or_else(||"Scene root".into())
}
