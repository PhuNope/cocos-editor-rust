//! Autosave snapshots are separate from saved scene files and history.
use super::{EditorContext,SceneDocumentId,ParkedScene,History,SelectionService,MAX_DOCUMENTS,disk::TrackedSceneFile};
use crate::application::scene_recovery::{RecoveryListing,RecoveryRecord,SceneRecoveryStore};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct RecoverySession{
    store:Option<Box<dyn SceneRecoveryStore>>,
    nonce:String,
    captured:BTreeMap<SceneDocumentId,(u64,Option<String>)>,
}
impl EditorContext{
    pub fn set_scene_recovery_store(&mut self,store:Box<dyn SceneRecoveryStore>){
        // A process/session-specific key prevents simultaneous Editors from
        // overwriting each other's recovery journals.
        let mut random=[0u8;16];
        if getrandom::fill(&mut random).is_err(){self.console.error("Recovery disabled: entropy unavailable");return}
        self.documents.recovery=RecoverySession{store:Some(store),
            nonce:random.iter().map(|v|format!("{v:02x}")).collect::<Vec<_>>().join(""),captured:BTreeMap::new()};
    }
    fn recovery_key(&self,id:SceneDocumentId)->String{
        format!("{}-{}",self.documents.recovery.nonce,id.0)
    }
    fn capture_recovery_document(&mut self,id:SceneDocumentId,archive:bool)->Result<(),String>{
        let row=self.scene_document_info().into_iter().find(|r|r.id==id).ok_or("Scene document no longer open")?;
        if !row.dirty{return Ok(())}
        let stamp=(row.version,row.url.clone());
        if !archive&&self.documents.recovery.captured.get(&id)==Some(&stamp){return Ok(())}
        let store=self.documents.recovery.store.as_ref().ok_or("Recovery store unavailable")?;
        let (scene,url,_)=self.scene_data(id).ok_or("Scene document no longer open")?;
        let key=if archive{
            // An archived pre-reload snapshot is independent of subsequent autosaves.
            format!("{}-reload-{}-{}",self.recovery_key(id),self.scene_document_epoch(),row.version)
        }else{self.recovery_key(id)};
        let record=RecoveryRecord::new(key,url.clone(),scene.clone())?;
        store.save(&record)?;
        if !archive{self.documents.recovery.captured.insert(id,stamp);}
        Ok(())
    }
    pub(super) fn archive_scene_before_reload(&mut self,id:SceneDocumentId)->bool{
        match self.capture_recovery_document(id,true){
            Ok(())=>true,Err(e)=>{self.console.error(format!("Recovery archive failed: {e}"));false}
        }
    }
    pub(super) fn remove_own_recovery(&mut self,id:SceneDocumentId){
        if self.documents.recovery.captured.contains_key(&id){
            if let Some(store)=self.documents.recovery.store.as_ref(){
                match store.remove(&self.recovery_key(id)){
                    Ok(())=>{self.documents.recovery.captured.remove(&id);}
                    Err(e)=>self.console.warn(format!("Couldn't clear recovery: {e}")),
                }
            }
        }
    }
    pub fn capture_scene_recovery(&mut self)->bool{
        if self.documents.recovery.store.is_none(){return false;}
        if self.prefab_edit.is_some()||self.playing||self.runtime_reserved()||self.build_busy()||self.packages_busy(){return false;}
        let mut ok=true;
        for row in self.scene_document_info(){
            if row.dirty{
                if let Err(e)=self.capture_recovery_document(row.id,false){
                    self.console.warn(format!("Recovery snapshot failed for {}: {e}",row.name));ok=false;
                }
            }else{self.remove_own_recovery(row.id);}
        }
        ok
    }
    pub fn list_scene_recovery(&self)->Result<RecoveryListing,String>{
        self.documents.recovery.store.as_ref().ok_or("Recovery store unavailable")?.list()
    }
    pub fn restore_scene_recovery(&mut self,key:&str)->bool{
        if !self.allow_scene_document_switch(){return false;}
        if self.documents.parked.len()+1>=MAX_DOCUMENTS{self.console.warn("Scene document limit reached");return false}
        let Some(store)=self.documents.recovery.store.as_ref()else{self.console.warn("Recovery store unavailable");return false};
        let mut record=match store.load(key){Ok(record)=>record,Err(e)=>{self.console.error(format!("Recover failed: {e}"));return false}};
        // Always copy under a new untitled identity. Original file is never
        // written and source recovery record remains until explicitly deleted.
        record.scene.name=format!("Recovered {}",record.scene.name);
        let id=self.documents.allocate();
        let incoming=ParkedScene{editor_nodes:Default::default(),scene:record.scene,url:None,
            history:History::new(self.profile.history.limit,self.profile.history.merge_window_ms),
            selection:SelectionService::default(),view:None,file:TrackedSceneFile::default()};
        self.open_new_document(id,incoming);
        true
    }
    pub fn delete_scene_recovery(&mut self,key:&str)->bool{
        if !self.allow_scene_document_switch(){return false}
        let Some(store)=self.documents.recovery.store.as_ref()else{return false};
        if let Err(e)=store.remove(key){self.console.error(format!("Delete recovery failed: {e}"));return false}
        let prefix=format!("{}-",self.documents.recovery.nonce);
        if let Some(id)=key.strip_prefix(&prefix).and_then(|s|s.parse::<u64>().ok()){
            self.documents.recovery.captured.remove(&SceneDocumentId(id));
        }
        true
    }
}
