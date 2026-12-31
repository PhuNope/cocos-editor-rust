//! Reusable content catalog and dependency admission. Edges use canonical
//! scanned prefab URLs, not scene-local NodeIds or untrusted display names.
use super::{EditorContext,NodeId,Scene,AssetInfo,Selection};
use crate::{application::{hierarchy_edit::clone_forest,commands::InsertSubtree,ports::AssetRepository},
    domain::{Node,Vec3,prefab::{PrefabAsset,PrefabFile}}};
use std::collections::{BTreeMap,BTreeSet};

const MAX_VISITED:usize=256;
const MAX_DEPTH:usize=32;
const MAX_EDGES:usize=4096;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DependencyKind{Base,NestedPrefab}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct DependencyEdge{
    pub from:String,
    pub to:String,
    pub kind:DependencyKind,
}

#[derive(Clone,Debug)]
pub struct ReusableContentReport{
    pub url:String,
    pub kind:&'static str,
    pub edges:Vec<DependencyEdge>,
}

struct Catalog<'a>{
    repo:&'a dyn AssetRepository,
    strict_identity:bool,
    assets:Vec<AssetInfo>,
    by_url:BTreeMap<String,usize>,
    by_uuid:BTreeMap<String,Vec<usize>>,
    visited:BTreeSet<String>,
    stack:Vec<String>,
    edges:Vec<DependencyEdge>,
    candidate:Option<(&'a str,&'a str)>,
}

impl<'a> Catalog<'a>{
    fn new(repo:&'a dyn AssetRepository,assets:Vec<AssetInfo>)->Self{
        let mut by_url=BTreeMap::new();let mut by_uuid:BTreeMap<String,Vec<usize>>=BTreeMap::new();
        for (i,a) in assets.iter().enumerate().filter(|(_,a)|!a.is_dir&&matches!(a.asset_type.as_str(),"scene"|"prefab")){
            by_url.insert(a.url.clone(),i);by_uuid.entry(a.uuid.clone()).or_default().push(i);
        }
        Self{repo,strict_identity:repo.identity_migrated(),assets,by_url,by_uuid,visited:BTreeSet::new(),stack:vec![],edges:vec![],candidate:None}
    }
    fn lookup(&self,key:&str,fallback:Option<&str>,kind:Option<&str>)->Result<AssetInfo,String>{
        let index=if let Some(i)=self.by_url.get(key).filter(|_|!self.strict_identity||fallback.is_none()){Some(*i)}
            else if let Some(ids)=self.by_uuid.get(key){
                if ids.len()!=1{return Err(format!("Ambiguous reusable asset UUID: {key}"));}
                Some(ids[0])
            }else if !self.strict_identity{fallback.and_then(|url|self.by_url.get(url).copied())}else{None};
        let asset=index.and_then(|i|self.assets.get(i)).ok_or_else(||format!("Missing reusable dependency: {}",fallback.filter(|s|!s.is_empty()).unwrap_or(key)))?;
        if kind.is_some_and(|k|k!=asset.asset_type){return Err(format!("Expected prefab dependency: {}",asset.url));}
        if self.by_uuid.get(&asset.uuid).is_some_and(|ids|ids.len()!=1){return Err(format!("Ambiguous reusable asset UUID: {}",asset.uuid));}
        Ok(asset.clone())
    }

    fn edge(&mut self,from:&str,asset:&AssetInfo,kind:DependencyKind)->Result<(),String>{
        let e=DependencyEdge{from:from.into(),to:asset.url.clone(),kind};
        if !self.edges.contains(&e){
            if self.edges.len()>=MAX_EDGES{return Err("Reusable dependency edge limit exceeded".into());}
            self.edges.push(e);
        }
        self.visit(asset).map(|_|())
    }

    fn nested(&mut self,from:&str,nodes:&[Node])->Result<(),String>{
        for link in nodes.iter().filter_map(|n|n.prefab.as_ref()){
            let asset=self.lookup(&link.asset,Some(&link.url),Some("prefab"))?;
            self.edge(from,&asset,DependencyKind::NestedPrefab)?;
        }
        Ok(())
    }

    fn visit(&mut self,asset:&AssetInfo)->Result<&'static str,String>{
        if let Some(at)=self.stack.iter().position(|url|url==&asset.url){
            let mut path=self.stack[at..].to_vec();path.push(asset.url.clone());
            return Err(format!("Prefab dependency cycle: {}",path.join(" → ")));
        }
        if self.visited.contains(&asset.url){return Ok("prefab");}
        if self.stack.len()>=MAX_DEPTH||self.visited.len()+self.stack.len()>=MAX_VISITED{
            return Err("Reusable dependency graph exceeds 256 assets / 32 levels".into());
        }
        self.stack.push(asset.url.clone());
        let source=if let Some((url,text))=self.candidate.filter(|(url,_)|*url==asset.url.as_str()){
            let _=url;text.to_owned()
        }else{self.repo.read_text(&asset.url)?};
        let kind=match PrefabFile::from_json(&source).map_err(|e|format!("{}: {e}",asset.url))?{
            PrefabFile::Prefab(p)=>{
                validate_prefab_asset(&p).map_err(|e|format!("{}: {e}",asset.url))?;
                self.nested(&asset.url,&p.nodes)?;"prefab"
            }
            PrefabFile::Variant(v)=>{
                validate_variant_shape(&v)?;
                let base=self.lookup(&v.base,Some(&v.base_url),Some("prefab"))?;
                self.edge(&asset.url,&base,DependencyKind::Base)?;
                for added in &v.overrides.added{self.nested(&asset.url,&added.nodes)?;}
                "variant"
            }
        };
        self.stack.pop();self.visited.insert(asset.url.clone());Ok(kind)
    }
}

pub(super) fn validate_prefab_asset(asset:&PrefabAsset)->Result<(),String>{
    if asset.kind!="prefab"{return Err("Expected prefab kind".into());}
    let scene=Scene::from_prefab("Prefab",asset.root,asset.nodes.clone())?;
    scene.validate_loaded_graph()
}

/// Reject malformed variant subtrees before apply_overrides can traverse or
/// allocate them. Collisions against a changed base are handled by resolver.
pub(super) fn validate_variant_shape(v:&crate::domain::prefab::PrefabVariant)->Result<(),String>{
    let mut all=BTreeSet::new();
    for added in &v.overrides.added{
        let Some(root)=added.nodes.first()else{return Err("Variant added subtree is empty".into());};
        let mut nodes=added.nodes.clone();
        nodes[0].parent=None;
        let asset=PrefabAsset{kind:"prefab".into(),root:root.id,nodes};
        validate_prefab_asset(&asset)?;
        for node in &added.nodes{
            if !all.insert(node.id.0){return Err("Variant added node IDs collide".into());}
            for c in &node.components{if !all.insert(c.id.0){return Err("Variant added component IDs collide".into());}}
        }
    }
    for fields in v.overrides.nodes.values(){
        for c in &fields.added_components{
            if c.id.0==u64::MAX||!all.insert(c.id.0){return Err("Variant component identity invalid".into());}
        }
    }
    Ok(())
}

impl EditorContext{
    pub fn reusable_content_report(&self,key:&str)->Result<ReusableContentReport,String>{
        let mut catalog=Catalog::new(self.asset_repo.as_ref(),self.asset_repo.scan()?);
        let asset=catalog.lookup(key,None,None)?;
        let kind=if asset.asset_type=="scene"{
            let (scene,_)=self.scenes.load_versioned(&asset.url)?;
            let nodes:Vec<_>=scene.nodes().cloned().collect();
            catalog.nested(&asset.url,&nodes)?;"scene"
        }else{catalog.visit(&asset)?};
        Ok(ReusableContentReport{url:asset.url,kind,edges:catalog.edges})
    }

    pub(super) fn validate_prefab_dependencies_cached(&self,key:&str)->Result<(),String>{
        let mut catalog=Catalog::new(self.asset_repo.as_ref(),self.assets.clone());
        let asset=catalog.lookup(key,None,Some("prefab"))?;
        catalog.visit(&asset)?;Ok(())
    }

    pub(super) fn validate_prefab_dependencies(&self,key:&str)->Result<(),String>{
        let mut catalog=Catalog::new(self.asset_repo.as_ref(),self.asset_repo.scan()?);
        let asset=catalog.lookup(key,None,Some("prefab"))?;
        catalog.visit(&asset)?;Ok(())
    }

    pub(super) fn validate_prefab_candidate(&self,key:&str,text:&str)->Result<(),String>{
        let mut catalog=Catalog::new(self.asset_repo.as_ref(),self.asset_repo.scan()?);
        let asset=catalog.lookup(key,None,Some("prefab"))?;
        catalog.candidate=Some((&asset.url,text));
        catalog.visit(&asset)?;Ok(())
    }

    pub(super) fn validate_reusable_nesting(&self,key:&str,parent:NodeId)->Result<(),String>{
        let mut catalog=Catalog::new(self.asset_repo.as_ref(),self.asset_repo.scan()?);
        let candidate=catalog.lookup(key,None,Some("prefab"))?;
        catalog.visit(&candidate)?;
        // The closure includes the candidate itself. All enclosing instance
        // assets and the active Prefab Stage are protected from back-edges.
        let mut enclosing=Vec::new();
        if let Some(url)=self.prefab_edit_url(){enclosing.push(catalog.lookup(url,None,Some("prefab"))?.url);}
        let mut cursor=Some(parent);
        while let Some(id)=cursor{
            let node=self.scene.node(id).ok_or("Destination node disappeared")?;
            if let Some(link)=&node.prefab{
                enclosing.push(catalog.lookup(&link.asset,Some(&link.url),Some("prefab"))?.url);
            }
            cursor=node.parent;
        }
        if let Some(owner)=enclosing.iter().find(|url|catalog.visited.contains(*url)){
            return Err(format!("Prefab dependency cycle: {owner} → {} → {owner}",candidate.url));
        }
        Ok(())
    }

    pub(super) fn validate_reusable_nodes(&self,nodes:&[Node])->Result<(),String>{
        if nodes.iter().any(crate::domain::semantic::managed_authoring::node_has_slot){return Err("Managed graph prefab remap requires S5".into())}
        let mut catalog=Catalog::new(self.asset_repo.as_ref(),self.asset_repo.scan()?);
        catalog.nested("New reusable content",nodes)
    }

    /// Reusable saved scene as an independent authored copy, not a live
    /// Scene instance or runtime additive load. All IDs remap within the
    /// source graph, including reference to its root shell.
    pub fn insert_scene_copy(&mut self,key:&str,parent:Option<NodeId>)->Option<NodeId>{
        let result=(||->Result<NodeId,String>{
            if self.playing||self.runtime_reserved()||self.build_busy()||self.packages_busy()
                ||self.pending_scene_close().is_some()||self.pending_prefab_close().is_some(){
                return Err("Finish Play/build/package/close before inserting a scene".into());
            }
            let catalog=Catalog::new(self.asset_repo.as_ref(),self.asset_repo.scan()?);
            let asset=catalog.lookup(key,None,Some("scene"))?;
            if self.scene_document_info().iter().any(|doc|doc.active&&doc.url.as_deref()==Some(asset.url.as_str())){
                return Err("Cannot insert a copy of the owning scene into itself".into());
            }
            let (source,_)=self.scenes.load_versioned(&asset.url)?;
            let parent=parent.unwrap_or_else(||self.insertion_parent());
            if !self.scene.contains(parent)||self.editor_node_locked(parent){return Err("Scene copy destination missing or locked".into());}
            let root=source.node(source.root).ok_or("Source scene root missing")?;
            if !root.components.is_empty()||root.prefab.is_some(){return Err("Source scene shell has unsupported components or prefab links".into());}
            let tree=source.snapshot(source.root).ok_or("Source graph missing")?;
            // Check every referenced prefab against the destination's ancestry.
            let mut checked=BTreeSet::new();
            for link in tree.nodes.iter().filter_map(|n|n.prefab.as_ref()){
                if checked.insert(link.asset.clone()){
                    let dependency=catalog.lookup(&link.asset,Some(&link.url),Some("prefab"))?;
                    self.validate_reusable_nesting(&dependency.url,parent)?;
                }
            }
            let mut scratch=self.scene.clone();
            let (mut groups,stats)=clone_forest(&source,&mut scratch,&[tree])?;
            let mut copy=groups.pop().ok_or("Scene copy empty")?;
            copy.parent=Some(parent);copy.index=self.scene.node(parent).unwrap().children.len();
            let root=copy.nodes.iter_mut().find(|n|n.id==copy.root).ok_or("Copy shell missing")?;
            root.name=self.scene.unique_child_name(parent,&source.name);
            root.position=Vec3::ZERO;root.rotation=Vec3::ZERO;root.scale=Vec3::ONE;
            let id=copy.root;
            if !self.execute(Box::new(InsertSubtree::new("Insert Scene Copy",copy))){return Err("Insert rejected".into());}
            self.selection.set(Selection::Nodes(vec![id]));self.normalize_editor_selection();
            self.console.info(format!("Inserted scene copy: {} refs remapped, {} missing refs cleared",stats.remapped,stats.cleared));
            Ok(id)
        })();
        match result{Ok(id)=>Some(id),Err(e)=>{self.console.error(e);None}}
    }

    fn instance_ref_map(&self,node:NodeId,to_file:bool)->Result<BTreeMap<NodeId,NodeId>,String>{
        let root=self.prefab_root_of(node).ok_or("Prefab instance root missing")?;
        let root_link=self.scene.node(root).and_then(|n|n.prefab.as_ref()).ok_or("Prefab root link missing")?;
        let mut map=BTreeMap::new();let mut ambiguous=BTreeSet::new();
        for id in self.scene.descendants(root){
            let Some(link)=self.scene.node(id).and_then(|n|n.prefab.as_ref())else{continue};
            if link.asset!=root_link.asset{continue;}
            let (from,to)=if to_file{(id,NodeId(link.file_id))}else{(NodeId(link.file_id),id)};
            if map.insert(from,to).is_some(){ambiguous.insert(from);}
        }
        if to_file{
            let mut targets=BTreeMap::<NodeId,usize>::new();
            for target in map.values(){*targets.entry(*target).or_default()+=1;}
            map.retain(|_,target|targets.get(target)==Some(&1));
        }
        for id in ambiguous{map.remove(&id);}
        Ok(map)
    }

    fn translate_field(&self,node:NodeId,source:&Node,field:&crate::domain::prefab::PrefabField,to_file:bool)->Result<Node,String>{
        use crate::domain::prefab::PrefabField;
        let mut copy=source.clone();
        let PrefabField::ComponentProp{type_id,nth,name}=field else{return Ok(copy)};
        let Some(value)=copy.components.iter_mut().filter(|c|c.type_id==*type_id).nth(*nth).and_then(|c|c.props.get_mut(name))else{return Ok(copy)};
        let map=self.instance_ref_map(node,to_file)?;
        let mut unresolved=false;
        value.map_node_references(&mut |id|match map.get(&id).copied(){Some(n)=>Some(n),None=>{unresolved=true;None}});
        if unresolved{return Err("Reference points outside this prefab instance or is ambiguous; cannot apply/revert this property safely".into());}
        Ok(copy)
    }

    pub(super) fn prefab_field_to_file(&self,node:NodeId,source:&Node,field:&crate::domain::prefab::PrefabField)->Result<Node,String>{
        self.translate_field(node,source,field,true)
    }

    pub(crate) fn prefab_field_to_instance(&self,node:NodeId,source:&Node,field:&crate::domain::prefab::PrefabField)->Result<Node,String>{
        self.translate_field(node,source,field,false)
    }

    /// Browser action identity must still match a fresh catalog, not a stale row.
    pub fn reusable_content_action(&mut self,url:&str,uuid:&str,action:&str)->bool{
        let catalog=match self.asset_repo.scan(){Ok(assets)=>Catalog::new(self.asset_repo.as_ref(),assets),Err(e)=>{self.console.error(e);return false;}};
        let asset=match catalog.lookup(url,None,None){
            Ok(a) if a.uuid==uuid=>a,
            _=>{self.console.warn("Reusable asset changed; refresh browser");return false;}
        };
        self.refresh_assets();
        match (asset.asset_type.as_str(),action){
            ("scene","open")=>self.open_scene_document(url),
            ("scene","insert")=>self.insert_scene_copy(url,None).is_some(),
            ("prefab","edit")=>self.enter_prefab_edit(url),
            ("prefab","instantiate")=>self.instantiate_prefab(url,None,None).is_some(),
            ("prefab","variant")=>self.create_prefab_variant(url,None).is_some(),
            _=>false,
        }
    }
}
