//! Baselines and reviewed external file changes, independent of History.
use super::{EditorContext,SceneDocumentId,UiRequest,SceneRevision,SelectionService,same_url};
use crate::domain::{NodeId,Scene};
use serde::{Deserialize,Serialize};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum SceneDiskState{#[default] Untitled,Current,Changed,Missing,Unreadable,Unknown}
impl SceneDiskState{
    pub fn conflict(self)->bool{matches!(self,Self::Changed|Self::Missing|Self::Unreadable|Self::Unknown)}
    pub fn label(self)->&'static str{match self{Self::Untitled=>"Untitled",Self::Current=>"Current",Self::Changed=>"Changed on disk",Self::Missing=>"Missing file",Self::Unreadable=>"Unreadable file",Self::Unknown=>"Unknown baseline"}}
}
#[derive(Clone,Debug,Default)]
pub(super) struct TrackedSceneFile{
    baseline:Option<(String,SceneRevision)>,
    pub(super) state:SceneDiskState,
}
impl TrackedSceneFile{
    pub(super) fn known(url:&str,revision:SceneRevision)->Self{Self{baseline:Some((url.into(),revision)),state:SceneDiskState::Current}}
    pub(super) fn expected(&self,url:&str)->Option<SceneRevision>{
        self.baseline.as_ref().filter(|(u,_)|same_url(u,url)).map(|(_,rev)|*rev)
    }
}

#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct SceneReloadReview{
    pub document:u64,
    pub url:String,
    pub version:u64,
    pub dirty:bool,
    pub disk_revision:SceneRevision,
    pub local_revision:SceneRevision,
}
pub struct SceneComparison{
    pub review:SceneReloadReview,
    pub local_name:String,
    pub disk_name:String,
    pub local_count:usize,
    pub disk_count:usize,
    pub added:usize,
    pub removed:usize,
    pub changed:usize,
    pub details:Vec<String>,
}

impl EditorContext{
    pub(in crate::application::context) fn set_active_scene_revision(&mut self,url:&str,rev:SceneRevision){
        self.documents.file=TrackedSceneFile::known(url,rev);
    }
    pub(super) fn scene_data(&self,id:SceneDocumentId)->Option<(&Scene,&Option<String>,&TrackedSceneFile)>{
        if id==self.documents.active{
            if let Some(p)=&self.prefab_edit{Some((&p.scene,&p.scene_url,&self.documents.file))}
            else{Some((&self.scene,&self.scene_url,&self.documents.file))}
        }else{self.documents.parked.get(&id).map(|doc|(&doc.scene,&doc.url,&doc.file))}
    }

    pub(super) fn check_scene_file(&mut self,id:SceneDocumentId,notify:bool){
        let Some((_,url,file))=self.scene_data(id)else{return};
        let old=file.state;
        let label=url.clone();
        let new=match url{
            None=>SceneDiskState::Untitled,
            Some(url)=>match self.scenes.revision(url){
                Ok(None)=>SceneDiskState::Missing,
                Ok(Some(rev))=>match file.expected(url){
                    Some(expected) if expected==rev=>SceneDiskState::Current,
                    Some(_)=>SceneDiskState::Changed,
                    None=>SceneDiskState::Unknown,
                },
                Err(_)=>SceneDiskState::Unreadable,
            }
        };
        if id==self.documents.active{self.documents.file.state=new;}
        else if let Some(doc)=self.documents.parked.get_mut(&id){doc.file.state=new;}
        if new!=old&&new.conflict()&&notify{
            self.console.warn(format!("{}: {}. Review Scene Safety.",label.as_deref().unwrap_or("Scene"),new.label()));
            self.ui_requests.push(UiRequest::OpenPanel("scene-safety".into()));
        }
    }
    pub fn poll_one_scene_file(&mut self){
        if self.scene_document_switch_reason().is_some(){return}
        let rows=self.scene_document_info();
        if rows.is_empty(){return}
        let i=self.documents.disk_cursor%rows.len();
        self.documents.disk_cursor=(i+1)%rows.len();
        self.check_scene_file(rows[i].id,true);
    }
    pub fn check_all_scene_files(&mut self){
        if !self.allow_scene_document_switch(){return}
        for row in self.scene_document_info(){self.check_scene_file(row.id,false);}
    }

    /// Compare against a fresh, intact disk revision. NodeIds refer to the same
    /// authored scene file, not to unrelated scene documents.
    pub fn compare_scene_document(&self,id:SceneDocumentId)->Result<SceneComparison,String>{
        if let Some(reason)=self.scene_document_switch_reason(){return Err(reason.into())}
        let info=self.scene_document_info().into_iter().find(|r|r.id==id).ok_or("Scene document not open")?;
        let (local,url,_)=self.scene_data(id).ok_or("Scene document not open")?;
        let url=url.as_ref().ok_or("Untitled scene has no backing file")?;
        let (disk,revision)=self.scenes.load_versioned(url)?;
        let mut details=Vec::new();
        let mut added=0;let mut removed=0;let mut changed=0;
        let mut ids:Vec<NodeId>=local.nodes().map(|n|n.id).chain(disk.nodes().map(|n|n.id)).collect();
        ids.sort();ids.dedup();
        for id in ids{
            let detail=match(local.node(id),disk.node(id)){
                (None,Some(b))=>{added+=1;Some(format!("+ #{} {}",id.0,b.name))}
                (Some(a),None)=>{removed+=1;Some(format!("− #{} {}",id.0,a.name))}
                (Some(a),Some(b)) if a!=b=>{changed+=1;Some(format!("~ #{} {} → {}",id.0,a.name,b.name))}
                _=>None,
            };
            if details.len()<100{if let Some(detail)=detail{details.push(detail);}}
        }
        Ok(SceneComparison{review:SceneReloadReview{document:id.0,url:url.clone(),version:info.version,dirty:info.dirty,disk_revision:revision,local_revision:SceneRevision::of_scene(local)?},
            local_name:local.name.clone(),disk_name:disk.name.clone(),local_count:local.len(),disk_count:disk.len(),added,removed,changed,details})
    }

    pub fn reload_scene_document(&mut self,review:SceneReloadReview)->bool{
        if !self.allow_scene_document_switch(){return false}
        let id=SceneDocumentId(review.document);
        let Some(info)=self.scene_document_info().into_iter().find(|r|r.id==id)else{return false};
        if info.url.as_deref()!=Some(review.url.as_str())||info.version!=review.version||info.dirty!=review.dirty{
            self.console.warn("Local document changed; compare again before reloading");return false
        }
        if self.scene_data(id).and_then(|(scene,_,_)|SceneRevision::of_scene(scene).ok())!=Some(review.local_revision){
            self.console.warn("Local graph changed; compare again");return false
        }
        let (scene,revision)=match self.scenes.load_versioned(&review.url){
            Ok(v)=>v,Err(e)=>{self.console.error(format!("Reload failed: {e}"));return false}
        };
        if revision!=review.disk_revision{self.console.warn("Disk changed since review; compare again");return false}
        // The archive is separate from normal autosave, and survives reload.
        if info.dirty && !self.archive_scene_before_reload(id){
            self.console.error("Recovery snapshot failed; Save As Copy before reloading");return false
        }
        if self.scenes.revision(&review.url).ok().flatten()!=Some(revision){
            self.console.warn("Disk changed during recovery capture; compare again");return false
        }
        let file=TrackedSceneFile::known(&review.url,revision);
        if id==self.documents.active{
            self.scene=scene;self.history.clear();self.selection=SelectionService::default();self.editor_nodes=Default::default();
            self.documents.file=file;self.documents.bump();
            self.discard_layout_import_preview();self.clipboard.clear();self.outbox.clear();
            self.ui_requests.retain(|r|!matches!(r,UiRequest::RenameNode(_)|UiRequest::FrameSelection|UiRequest::FrameLayoutImportPreview|UiRequest::OpenPalette(_)));
            self.ui_requests.push(UiRequest::OpenPanel("scene".into()));
        }else if let Some(doc)=self.documents.parked.get_mut(&id){
            doc.scene=scene;doc.history.clear();doc.selection=SelectionService::default();doc.editor_nodes=Default::default();doc.file=file;
        }
        self.remove_own_recovery(id);
        self.console.info(format!("Reloaded {}",review.url));
        true
    }
}
