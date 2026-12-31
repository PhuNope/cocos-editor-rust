//! Project import queue, explicit batch and actual thumbnail preview.
use crate::{application::{Selection,asset_import::{ImportJob,ImportPreset,ImportOutcome,ImportCatalog,supported}},
    extension::api::{Panel,PanelEnv},infrastructure::asset_import::{ImportQueue,ImportService}};
use egui::{Ui,ColorImage,TextureHandle,TextureOptions};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct AssetImportPanel{
    preset:ImportPreset,queue:Option<ImportQueue>,rows:BTreeMap<String,(String,String)>,
    preview:Option<(String,TextureHandle)>,catalogs:BTreeMap<String,(String,ImportCatalog,Option<TextureHandle>)>,inspect:Option<String>,message:String,remaining:usize,total:usize
}
impl Panel for AssetImportPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        if let Some(queue)=&mut self.queue{
            let finished=queue.is_finished();
            for r in queue.drain(){
                self.remaining=self.remaining.saturating_sub(1);
                match r.result{
                    Ok(result)=>{
                        let status=match result.outcome{ImportOutcome::CacheHit=>"Cache hit",ImportOutcome::Imported=>"Imported"};
                        self.rows.insert(r.job.uuid.clone(),(result.url.clone(),format!("{status} · {} deps · {}",result.dependencies,&result.fingerprint[..12])));
                        let handle=result.thumbnail.map(|thumb|{
                            let pixels=ColorImage::from_rgba_unmultiplied([thumb.width as usize,thumb.height as usize],&thumb.rgba);
                            ui.ctx().load_texture(format!("import:{}",r.job.uuid),pixels,TextureOptions::LINEAR)
                        });
                        self.preview=handle.as_ref().map(|h|(result.url.clone(),h.clone()));
                        self.catalogs.insert(r.job.uuid.clone(),(result.url,result.catalog,handle));
                        self.inspect=Some(r.job.uuid);
                    }
                    Err(e)=>{self.rows.insert(r.job.uuid,(r.job.url,format!("Not imported: {e}")));}
                }
            }
            if finished{
                if self.remaining>0{for (_,status) in self.rows.values_mut(){if status.as_str()=="Queued / running"{*status="Not imported: worker terminated".into();}}}
                self.remaining=0;self.queue=None;self.message="Queue finished; see per-source outcomes.".into();
            }
            else{ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));}
        }
        let busy=self.queue.is_some();
        ui.heading("Import Queue · GD4d");
        ui.label("PNG/JPEG, PCM16 WAV, TTF/OTF, native mesh/material/renderer glTF/GLB and AnimationClip catalogs. Preview cache only; no runtime conversion.");
        ui.horizontal(|ui|{
            ui.label("Thumbnail preset");
            ui.add_enabled_ui(!busy,|ui|{
                egui::ComboBox::from_id_salt("asset-import-preset").selected_text(self.preset.label()).show_ui(ui,|ui|{
                    for p in [ImportPreset::Small,ImportPreset::Standard,ImportPreset::Large]{ui.selectable_value(&mut self.preset,p,p.label());}
                });
            });
        });
        let selected=match env.ctx.selection.current(){Selection::Asset(url)=>env.ctx.asset(url).filter(|a|supported(a)).cloned(),_=>None};
        let blocked=env.ctx.asset_identity_busy();
        let mut request=None;
        ui.horizontal_wrapped(|ui|{
            let selected_button=ui.add_enabled(!busy&&!blocked&&selected.is_some(),egui::Button::new("Import Changed (Selected)"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("import-selected"),selected_button.rect));
            if selected_button.clicked(){request=Some((false,false));}
            if ui.add_enabled(!busy&&!blocked&&selected.is_some(),egui::Button::new("Reimport Selected")).clicked(){request=Some((false,true));}
            if ui.add_enabled(!busy&&!blocked,egui::Button::new("Import Changed (All)")).clicked(){request=Some((true,false));}
            if ui.add_enabled(busy,egui::Button::new("Cancel Queue")).clicked(){if let Some(queue)=&self.queue{queue.cancel();self.message="Cancelling at next safe checkpoint…".into();}}
        });
        if blocked{ui.weak("Stop runtime, build or packages before starting a new import.");}
        if let Some(a)=&selected{ui.weak(format!("Selected: {}",a.url));}
        else{ui.weak("Select a supported resource in Assets, or import all supported sources.");}
        if let Some((all,force))=request{
            let start=(||->Result<(ImportQueue,Vec<ImportJob>),String>{
                let assets=env.ctx.assets_repo().scan()?;
                let root=env.ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project filesystem unavailable")?;
                let jobs:Vec<_>=assets.iter().filter(|a|supported(a)&&(all||selected.as_ref().is_some_and(|s|s.uuid==a.uuid&&s.url==a.url)))
                    .map(|a|ImportJob{uuid:a.uuid.clone(),url:a.url.clone(),preset:self.preset,force}).collect();
                let q=ImportQueue::start(ImportService::new(root,env.ctx.asset_types.clone()).with_plugin_hooks(env.ctx.plugin_hooks.clone()),jobs.clone())?;
                Ok((q,jobs))
            })();
            match start{
                Ok((queue,jobs))=>{
                    self.rows.clear();self.preview=None;self.catalogs.clear();self.inspect=None;self.total=jobs.len();self.remaining=jobs.len();
                    for j in jobs{self.rows.insert(j.uuid,(j.url,"Queued / running".into()));}
                    self.queue=Some(queue);self.message="Import worker running…".into();ui.ctx().request_repaint();
                },
                Err(e)=>self.message=e
            }
        }
        if !self.message.is_empty(){ui.label(&self.message);}
        if self.total>0{ui.add(egui::ProgressBar::new((self.total-self.remaining) as f32/self.total as f32).show_percentage());}
        egui::ScrollArea::vertical().max_height(250.0).show(ui,|ui|{
            for (id,(url,status)) in &self.rows{
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(self.catalogs.contains_key(id),egui::Button::new("Inspect")).clicked(){self.inspect=Some(id.clone());}
                    ui.label(url);ui.weak(status);
                });ui.separator();
            }
        });
        if let Some((url,catalog,preview))=self.inspect.as_ref().and_then(|id|self.catalogs.get(id)){
            ui.strong(format!("Source preview · {}",catalog.kind));ui.weak(url);
            for detail in &catalog.details{ui.label(detail);}
            if let Some(handle)=preview{ui.image((handle.id(),handle.size_vec2()));}
            ui.strong(format!("Derived subasset descriptors ({})",catalog.subassets.len()));
            egui::ScrollArea::vertical().id_salt("import-subassets").max_height(220.).show(ui,|ui|{
                for sub in &catalog.subassets{ui.label(format!("{} · {}",sub.kind,sub.name));ui.weak(&sub.id);}
            });
        }
    }
}

#[cfg(test)]
#[test]
fn import_panel_executes_worker_and_displays_real_thumbnail(){
    use crate::{application::{EditorContext,profile::EditorProfile},domain::asset::{AssetTypeDecl,AssetTypeTable},
        infrastructure::fs_repos::{ProjectPaths,FsAssetRepository,FsSceneRepository}};
    use egui::{Event,Id,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let root=std::env::temp_dir().join(format!("gd4c-panel-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();let source=root.join("assets/A.png");
    image::RgbaImage::from_pixel(200,100,image::Rgba([17,34,51,255])).save(&source).unwrap();let before=std::fs::read(&source).unwrap();
    let types=AssetTypeTable{types:vec![AssetTypeDecl{id:"texture".into(),label:"Texture".into(),extensions:vec!["png".into()],icon:String::new(),color:None}]};
    let paths=ProjectPaths{root:root.clone()};
    let mut ctx=EditorContext::new(EditorProfile::default(),Box::new(FsSceneRepository{paths:paths.clone()}),Box::new(FsAssetRepository{paths,types:types.clone(),max_entries:100}));
    ctx.asset_types=types;ctx.refresh_assets();ctx.selection.set(Selection::Asset("db://assets/A.png".into()));
    let gui=egui::Context::default();let mut panel=AssetImportPanel::default();let reg=crate::extension::registry::Registries::default();
    let frame=|ctx:&mut EditorContext,panel:&mut AssetImportPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,900.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    let pos=gui.data(|d|d.get_temp::<Rect>(Id::new("import-selected"))).unwrap().center();frame(&mut ctx,&mut panel,vec![Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
    let start=std::time::Instant::now();
    while panel.queue.is_some(){frame(&mut ctx,&mut panel,vec![]);assert!(start.elapsed()<std::time::Duration::from_secs(20));std::thread::sleep(std::time::Duration::from_millis(10));}
    assert_eq!(panel.total,1);assert_eq!(panel.remaining,0);
    assert_eq!(panel.preview.as_ref().unwrap().1.size(),[128,64]);
    assert!(panel.rows.values().any(|(_,s)|s.starts_with("Imported")));
    assert_eq!(std::fs::read(source).unwrap(),before);assert!(ctx.history.is_empty());
    drop(panel);let _=std::fs::remove_dir_all(root);
}
