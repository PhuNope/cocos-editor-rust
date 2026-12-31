//! Git review UI. Worker results are immutable; explicit stage/unstage recheck
//! the full review and only mutate Git index, not project files.
use std::sync::mpsc::{self,Receiver,TryRecvError};
use crate::{extension::api::{Panel,PanelEnv},infrastructure::project_git::{GitProject,Status,Review}};
enum Outcome{Status(Status),Review(Review)}
#[derive(Default)]
pub struct ProjectGitPanel{status:Option<Status>,review:Option<Review>,pending:Option<Receiver<Result<Outcome,String>>>,message:String,filter:String}
impl ProjectGitPanel{
    fn start(&mut self,work:impl FnOnce()->Result<Outcome,String>+Send+'static){
        let (tx,rx)=mpsc::channel();
        match std::thread::Builder::new().name("cocos-project-git".into()).spawn(move||{let _=tx.send(work());}){
            Ok(_)=>{self.pending=Some(rx);self.message="Git operation running".into()}
            Err(e)=>self.message=e.to_string()
        }
    }
    fn poll(&mut self){
        if let Some(rx)=&self.pending{match rx.try_recv(){
            Ok(result)=>{self.pending=None;match result{
                Ok(Outcome::Status(s))=>{self.status=Some(s);self.review=None;self.message="Status refreshed; project files untouched".into()},
                Ok(Outcome::Review(r))=>{self.review=Some(r);self.message="Review captured. Stage / Unstage requires explicit action".into()},
                Err(e)=>{self.review=None;self.message=e}
            }},
            Err(TryRecvError::Disconnected)=>{self.pending=None;self.review=None;self.message="Git worker stopped".into()},
            Err(TryRecvError::Empty)=>{}
        }}
    }
}
impl Panel for ProjectGitPanel{
    fn ui(&mut self,ui:&mut egui::Ui,env:&mut PanelEnv){
        self.poll();if self.pending.is_some(){ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));}
        ui.heading("Project Git · GD17");ui.weak("Local Git only. Exact-byte index staging, no commit/push/pull/merge; no external filters, submodule or parent-repo actions.");
        let root=env.ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned()));
        let busy=self.pending.is_some();
        let mut review_path=None;let mut mutate=None;
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(!busy&&root.is_some(),egui::Button::new("Refresh Status")).clicked(){
                let root=root.clone().unwrap();let types=env.ctx.asset_types.clone();
                self.start(move||Ok(Outcome::Status(GitProject::new(&root,types)?.status()?)));
            }
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter path/status"));
        });
        if !self.message.is_empty(){ui.label(&self.message);}
        if let Some(s)=&self.status{
            ui.label(format!("HEAD: {} · {} changed files",s.head.as_deref().unwrap_or("unborn"),s.rows.len()));
            let q=self.filter.to_lowercase();
            egui::ScrollArea::vertical().max_height(220.).show(ui,|ui|{
                for row in s.rows.iter().filter(|r|q.is_empty()||format!("{}{} {}",r.index,r.worktree,r.path).to_lowercase().contains(&q)){
                    ui.horizontal_wrapped(|ui|{
                        ui.monospace(format!("{}{}",row.index,row.worktree));
                        ui.label(&row.path);if row.conflict(){ui.colored_label(egui::Color32::LIGHT_RED,"Conflict");}
                        if ui.add_enabled(!busy,egui::Button::new("Review")).clicked(){review_path=Some(row.path.clone());}
                    });
                }
            });
        }
        if let Some(r)=&self.review{
            ui.separator();ui.strong(format!("Review · {}",r.row.path));ui.label(format!("{} bytes · {}",r.worktree_bytes,r.worktree_sha.as_deref().unwrap_or("deleted")));ui.label(format!("Index mode {}",r.mode));
            if let Some(e)=&r.stage_block{ui.colored_label(egui::Color32::LIGHT_RED,e);}
            if r.row.conflict(){
                ui.weak("Manual resolution only. Compare typed dependency UUIDs before staging the resolved file.");
                for side in &r.sides{ui.collapsing(format!("{} · {} refs · {} missing",side.label,side.refs.len(),side.missing.len()),|ui|{
                    if let Some(e)=&side.problem{ui.label(e);}for v in &side.refs{ui.monospace(v);}for v in &side.missing{ui.colored_label(egui::Color32::LIGHT_RED,v);}
                });}
            }
            for (title,text) in [("Index diff",&r.index_diff),("Worktree diff",&r.worktree_diff),("Worktree preview (first 8192 chars)",&r.preview)]{
                ui.collapsing(title,|ui|{egui::ScrollArea::vertical().max_height(220.).id_salt(title).show(ui,|ui|{ui.monospace(text);});});
            }
            let dirty=env.ctx.scene_document_info().iter().any(|d|d.dirty&&d.url.as_ref().is_some_and(|u|u.strip_prefix("db://").is_some_and(|p|p==r.row.path)));
            let allowed=!busy&&!dirty&&!env.ctx.asset_identity_busy()&&env.ctx.prefab_edit_url().is_none();
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(allowed&&r.stage_block.is_none()&&(r.row.worktree!=' '||r.row.conflict()),egui::Button::new("Stage exact reviewed file")).clicked(){mutate=Some((r.clone(),true));}
                if ui.add_enabled(allowed&&r.head.is_some()&&!r.row.conflict()&&r.row.index!=' '&&r.row.index!='?',egui::Button::new("Unstage reviewed file")).clicked(){mutate=Some((r.clone(),false));}
            });
            if dirty{ui.weak("Save or resolve the open scene first; stage never includes unsaved editor edits.");}
        }
        if let Some(path)=review_path{if let Some(root)=root.clone(){let types=env.ctx.asset_types.clone();self.start(move||Ok(Outcome::Review(GitProject::new(&root,types)?.review(&path)?)));}}
        if let Some((r,stage))=mutate{if let Some(root)=root{let types=env.ctx.asset_types.clone();self.start(move||Ok(Outcome::Status(GitProject::new(&root,types)?.mutate(&r,stage)?)));}}
    }
}
