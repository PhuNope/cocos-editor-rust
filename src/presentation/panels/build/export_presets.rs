//! Native Build panel, GD15. Draft edits are inert until explicit save/queue.
use crate::application::{EditorContext,build::BuildMode,export_presets::{Catalog,Preset,JobState,Target,MAX_PRESETS}};
use std::{collections::BTreeSet,sync::mpsc, time::Duration};
enum ProductionResult{Matrix(serde_json::Value),Package(crate::infrastructure::build::ProductionPackage)}

#[derive(Default)]
pub(super) struct ExportPanel{
    base:Option<Catalog>,draft:Catalog,selected:usize,new_id:String,marked:BTreeSet<String>,message:String,
    bundles:Vec<String>,
    production_job:Option<mpsc::Receiver<Result<ProductionResult,String>>>,
    production_matrix:Option<serde_json::Value>,
    production_output:Option<crate::infrastructure::build::ProductionPackage>,
}
impl ExportPanel{
    fn reload(&mut self,ctx:&EditorContext){
        self.draft=ctx.profile.project.export_presets.clone();self.base=Some(self.draft.clone());
        self.marked.clear();self.selected=0;
        match ctx.export_bundle_config(){
            Ok(c)=>{self.bundles=vec!["main".into()];self.bundles.extend(c.bundles.into_iter().map(|b|b.id));self.message.clear();}
            Err(e)=>{self.bundles.clear();self.message=e;}
        }
    }
    pub(super) fn show(&mut self,ui:&mut egui::Ui,ctx:&mut EditorContext){
        if self.base.is_none(){self.reload(ctx);}
        egui::CollapsingHeader::new("GD15 · Export Presets & Build Queue").default_open(true).show(ui,|ui|{
            if let Some(job)=&self.production_job{
                match job.try_recv(){
                    Ok(result)=>{self.production_job=None;match result{
                        Ok(ProductionResult::Matrix(report))=>self.production_matrix=Some(report),
                        Ok(ProductionResult::Package(report))=>{self.message=format!("FC8 local candidate: {} payload bytes · {}",report.bytes,report.manifest_sha256);self.production_output=Some(report);},
                        Err(e)=>self.message=e,
                    }},
                    Err(mpsc::TryRecvError::Disconnected)=>{self.production_job=None;self.message="FC8 worker stopped without a result; inspect package lock before retry.".into();},
                    Err(mpsc::TryRecvError::Empty)=>ui.ctx().request_repaint_after(Duration::from_millis(150)),
                }
            }
            let busy=ctx.asset_identity_busy()||self.production_job.is_some();
            let dirty=self.base.as_ref()!=Some(&self.draft);
            ui.label("Web / HTML5 · WebGL2 · managed V2. Desktop/mobile export backends are not enabled here.");
            ui.weak("Exports saved scenes and project defaults only (not unsaved edits or local input rebinds). No arbitrary game scripts. Extra packs are raw resources.");
            ui.collapsing("FC7 · Platform smoke coverage",|ui|{
                ui.label("Qualification scope: managed WebGL2 Release fixture, not certification of your project.");
                egui::Grid::new("fc7-capability-matrix").striped(true).show(ui,|ui|{
                    for (case,scope) in [
                        ("3D mesh, Sprite text, CPU UI particles","Actual Chromium fixture"),
                        ("Keyboard / IME + dynamic preserve","Actual Chromium fixture"),
                        ("Excluded classes / imports; Release V2","Actual Chromium fixture"),
                        ("Signed DLC (data only)","Separate FC5 signed install gate"),
                        ("No-camera overlay / TMP / lit 2D shadows","Not admitted by managed host"),
                        ("GPU VFX / executable hot update","Not qualified"),
                        ("WebGPU / Android / iOS / PC native","No physical packager or device evidence"),
                    ]{ui.label(case);ui.weak(scope);ui.end_row();}
                });
                ui.weak("Consult the paired Engine FC7 evidence for pass/fail; this table describes test scope only.");
            });
            ui.collapsing("FC8 · Production packaging & SDK/device matrix",|ui|{
                ui.label("Local candidate only · browser / static-web / Release / clipped · unsigned.");
                ui.weak("Exact successful receipt required. Package is staged separately, read back and verified; failed publication retains the earlier package. No upload, tag, release or deployment. Offline Ed25519 signing uses the Engine CLI.");
                if ui.add_enabled(!busy,egui::Button::new("Inspect SDK / device matrix")).clicked(){
                    let (send,recv)=mpsc::channel();self.production_job=Some(recv);
                    std::thread::spawn(move||{let _=send.send(crate::infrastructure::build::production_matrix().map(ProductionResult::Matrix));});
                }
                if let Some(report)=&self.production_matrix{
                    if let Some(rows)=report["targets"].as_array(){for row in rows{
                        ui.label(format!("{} · {}",row["target"].as_str().unwrap_or("?"),row["packager"].as_str().unwrap_or("?")));
                        let list=|field:&str|row["profile"][field].as_array().map(|xs|xs.iter().filter_map(|v|v.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                        ui.weak(format!("  Architecture: {} · distribution: {}",list("architectures"),list("distributions")));
                        if let Some(sdk)=row["sdk"].as_array(){for item in sdk{ui.weak(format!("  {}: {}",item["name"].as_str().unwrap_or("?"),item["state"].as_str().unwrap_or("?")));}}
                        ui.weak("Device not qualified; configured SDK paths are not evidence.");
                        if let Some(needs)=row["requiredEvidence"].as_array(){for item in needs{ui.weak(format!("  Required: {}",item.as_str().unwrap_or("?")));}}
                    }}
                }
                if let Some(result)=&self.production_output{
                    ui.label(format!("Latest local manifest: {}",result.manifest_sha256));
                    if ui.button("Open production package").clicked(){ctx.open_path(&result.path);}
                }
                if self.production_job.is_some(){ui.spinner();}
            });
            let clipping=ctx.build_options.feature_profile_snapshot.is_some();
            if let Some(i)=&ctx.build_options.feature_profile_snapshot{
                ui.colored_label(egui::Color32::YELLOW,format!("FC3/FC4 active: {} · preset mode must match saved profile. Verified again on worker; no fallback.",i.profile_id));
                ui.weak("Save presets BEFORE evaluating the profile. Selected Engine ESM + declarations + FC4 resource closure. Scene dependencies are kept automatically; checked extra packs preserve all members. See fc4-plan.json for reasons and measured bytes.");
            }
            ui.add_enabled_ui(!busy,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if ui.button(if dirty{"Discard Draft / Reload"}else{"Reload Presets"}).clicked(){self.reload(ctx)}
                    if ui.add_enabled(dirty,egui::Button::new("Save Presets")).clicked(){
                        match ctx.save_export_presets(self.base.as_ref().unwrap(),self.draft.clone()){
                            Ok(())=>{self.base=Some(self.draft.clone());self.message="Export presets saved".into();self.marked.retain(|id|self.draft.presets.iter().any(|p|&p.id==id));}
                            Err(e)=>self.message=e,
                        }
                    }
                });
                let scenes:Vec<_>=ctx.assets.iter().filter(|a|a.asset_type=="scene"&&!a.is_dir&&!a.editor_only).map(|a|(a.uuid.clone(),a.url.clone())).collect();
                ui.horizontal_wrapped(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.new_id).hint_text("web-release").desired_width(120.));
                    if ui.add_enabled(!scenes.is_empty()&&self.draft.presets.len()<MAX_PRESETS&&crate::application::export_presets::slug(&self.new_id)&&!self.draft.presets.iter().any(|p|p.id==self.new_id),egui::Button::new("Add Preset")).clicked(){
                        let uuid=scenes.iter().find(|(_,u)|Some(u.as_str())==ctx.scene_url.as_deref()).unwrap_or(&scenes[0]).0.clone();
                        self.draft.presets.push(Preset{id:std::mem::take(&mut self.new_id),target:Target::Webgl2,scene_uuid:uuid,mode:BuildMode::Debug,bundles:BTreeSet::new(),size:Default::default()});self.selected=self.draft.presets.len()-1;
                    }
                });
                if !self.draft.presets.is_empty(){
                    self.selected=self.selected.min(self.draft.presets.len()-1);
                    egui::ComboBox::from_id_salt("gd15-preset").selected_text(&self.draft.presets[self.selected].id).show_ui(ui,|ui|{
                        for (i,p) in self.draft.presets.iter().enumerate(){ui.selectable_value(&mut self.selected,i,&p.id);}
                    });
                    let compare_ids:Vec<_>=self.draft.presets.iter().enumerate().filter(|(i,_)|*i!=self.selected).map(|(_,p)|p.id.clone()).collect();
                    let p=&mut self.draft.presets[self.selected];
                    ui.horizontal(|ui|{ui.label("Preset ID");ui.text_edit_singleline(&mut p.id);});
                    ui.label("Saved startup scene");
                    let scene_label=scenes.iter().find(|(id,_)|id==&p.scene_uuid).map(|(_,u)|u.as_str()).unwrap_or("Missing scene");
                    egui::ComboBox::from_id_salt("gd15-scene").selected_text(scene_label).show_ui(ui,|ui|{
                        for (id,url) in &scenes{ui.selectable_value(&mut p.scene_uuid,id.clone(),url);}
                    });
                    ui.horizontal_wrapped(|ui|{ui.label("Mode");ui.radio_value(&mut p.mode,BuildMode::Debug,"Debug (uncompressed)");ui.radio_value(&mut p.mode,BuildMode::Release,"Release (compressed)");});
                    ui.label("Extra resource packs · declared dependencies included automatically");
                    let mut all=self.bundles.clone();for id in &p.bundles{if !all.contains(id){all.push(id.clone());}}
                    ui.horizontal_wrapped(|ui|{for id in all{let mut on=p.bundles.contains(&id);if ui.checkbox(&mut on,&id).changed(){if on{p.bundles.insert(id);}else{p.bundles.remove(&id);}}}});
                    if let Some(old)=self.base.as_ref().and_then(|b|b.presets.iter().find(|old|old.id==p.id)){
                        if old!=p{ui.weak(format!("Saved → Draft: {:?} → {:?}; scene {} → {}; bundle set {:?} → {:?}",old.mode,p.mode,old.scene_uuid,p.scene_uuid,old.bundles,p.bundles));}
                    }else{ui.weak("New / renamed preset, not yet saved.");}
                    if ui.button("Audit Resource Packs").clicked(){
                        self.message=match ctx.export_bundle_config().and_then(|cfg|crate::application::asset_bundles::build_report(ctx.assets_repo(),&cfg)).and_then(|report|crate::application::export_presets::plan_packs(&report,&p.bundles)){
                            Ok(plan)=>format!("Packs: {:?}; {} files · {} source bytes · {} scripts excluded (runtime bytes measured on build)",plan.included,plan.assets,plan.source_bytes,plan.skipped_scripts),
                            Err(e)=>e,
                        };
                    }
                    egui::CollapsingHeader::new("FC6 · Size Analyzer & budgets").default_open(true).show(ui,|ui|{
                        ui.weak("Measured raw and gzip/Brotli bodies, installed bytes. Full baseline = all admitted managed WebGL2 modules and raw assets, not native/legacy. Same scene, source, mode, quality and compiler are required for comparison.");
                        if ui.checkbox(&mut p.size.full_baseline,"Full managed baseline (measurement only)").changed()&&p.size.full_baseline{
                            p.size.compare_to=None;p.size.baseline_sha256=None;p.size.max_increase_bytes.clear();p.size.max_increase_bps.clear();
                        }
                        ui.add_enabled_ui(!p.size.full_baseline,|ui|{
                            let old=p.size.compare_to.clone();
                            egui::ComboBox::from_id_salt("fc6-baseline").selected_text(p.size.compare_to.as_deref().unwrap_or("No comparison")).show_ui(ui,|ui|{
                                ui.selectable_value(&mut p.size.compare_to,None,"No comparison");
                                for id in &compare_ids{ui.selectable_value(&mut p.size.compare_to,Some(id.clone()),id);}
                            });
                            if p.size.compare_to!=old{p.size.baseline_sha256=None;p.size.max_increase_bytes.clear();p.size.max_increase_bps.clear();}
                            if let Some(id)=p.size.compare_to.clone(){
                                ui.horizontal(|ui|{
                                    ui.label("Baseline SHA-256");
                                    let mut hash=p.size.baseline_sha256.clone().unwrap_or_default();
                                    if ui.add(egui::TextEdit::singleline(&mut hash).hint_text("Exact archived export receipt").desired_width(240.)).changed(){p.size.baseline_sha256=(!hash.is_empty()).then_some(hash);}
                                    if ui.small_button("Pin current archive").clicked(){
                                        let result=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())).ok_or("Project path unavailable".to_owned()).and_then(|root|{
                                            crate::infrastructure::build::pin_size_baseline(&root,&id)
                                        });
                                        match result{Ok(h)=>{p.size.baseline_sha256=Some(h);self.message="Pinned measured baseline receipt; save presets and re-evaluate profile.".into()},Err(e)=>self.message=e}
                                    }
                                });
                            }
                        });
                        ui.weak("Caps are bytes, not MiB. Disabled = no cap. 0 = enforce zero. Regression caps require pinned comparable baseline.");
                        egui::Grid::new("fc6-size-budget").num_columns(3).striped(true).show(ui,|ui|{
                            ui.label("Metric");ui.label("Absolute max (B)");ui.label("Max increase (B)");ui.end_row();
                            for key in crate::application::export_presets::SIZE_METRICS{
                                ui.label(*key);
                                ui.horizontal(|ui|{let mut on=p.size.limits.contains_key(*key);if ui.checkbox(&mut on,"").changed(){if on{p.size.limits.insert((*key).into(),0);}else{p.size.limits.remove(*key);}}if let Some(v)=p.size.limits.get_mut(*key){ui.add(egui::DragValue::new(v).range(0..=1024*1024*1024u64));}});
                                ui.add_enabled_ui(p.size.compare_to.is_some()&&p.size.baseline_sha256.is_some(),|ui|{
                                    let mut on=p.size.max_increase_bytes.contains_key(*key);if ui.checkbox(&mut on,"").changed(){if on{p.size.max_increase_bytes.insert((*key).into(),0);}else{p.size.max_increase_bytes.remove(*key);}}if let Some(v)=p.size.max_increase_bytes.get_mut(*key){ui.add(egui::DragValue::new(v).range(0..=1024*1024*1024u64));}
                                });ui.end_row();
                            }
                        });
                        ui.weak("Percentage regression caps (basis points) can also be set in the saved preset JSON. Saved budget failures retain previous export.");
                    });
                    if ui.button("Remove Preset (keep outputs)").clicked(){self.marked.remove(&p.id);self.draft.presets.remove(self.selected);self.selected=0;}
                }
                ui.separator();
                ui.label("Queue saved presets in listed order");
                for p in &ctx.profile.project.export_presets.presets{
                    let mut on=self.marked.contains(&p.id);
                    if ui.checkbox(&mut on,format!("{} · {:?}",p.id,p.mode)).changed(){if on{self.marked.insert(p.id.clone());}else{self.marked.remove(&p.id);}}
                }
                let can_queue=self.base.as_ref()==Some(&self.draft)&&!self.marked.is_empty();
                let saved_addressables=ctx.has_saved_addressables();
                let packed=saved_addressables.as_ref().is_ok_and(|v|*v);
                let label=if packed{"Build Packed Player (.data)"}else if clipping{"Build legacy clipped presets"}else{"Build legacy loose presets"};
                if ui.add_enabled(can_queue&&saved_addressables.is_ok(),egui::Button::new(label)).clicked(){
                    let ids:Vec<_>=ctx.profile.project.export_presets.presets.iter().filter(|p|self.marked.contains(&p.id)).map(|p|p.id.clone()).collect();
                    match ctx.queue_default_exports(&ids){Ok(())=>self.message=if packed{"Addressables packed queue started".into()}else{"Legacy export queue started".into()},Err(e)=>self.message=e}
                }
                if packed{
                    ui.weak("Saved Addressables selects the packed route. Admission failure never falls back to loose files.");
                    if ui.add_enabled(can_queue,egui::Button::new("Loose Diagnostic Build (FC6 / compatibility)")).on_hover_text("Explicit separate legacy artifact; not a packed runtime fallback").clicked(){
                        let ids:Vec<_>=ctx.profile.project.export_presets.presets.iter().filter(|p|self.marked.contains(&p.id)).map(|p|p.id.clone()).collect();
                        match ctx.queue_exports(&ids){Ok(())=>self.message="Explicit loose diagnostic queue started".into(),Err(e)=>self.message=e}
                    }
                }else if saved_addressables.is_ok(){
                    ui.weak("No saved Addressables settings; save the default PerBundle profile to enable packed builds.");
                    if ui.button("Open Addressables").clicked(){ctx.post("open-panel",serde_json::json!({"panel":"addressables"}));}
                }else if let Err(e)=saved_addressables{ui.colored_label(egui::Color32::LIGHT_RED,e);}

                if dirty{ui.weak("Save or discard the draft before starting a build.");}
            });
            crate::presentation::panels::bundle_feature_capabilities::show_build_summary(ui,ctx);
            if !self.message.is_empty(){ui.label(&self.message);}
            let mut cancel=None;let mut folder=None;let mut launch=None;let mut report_file=None;let mut production=None;
            for (i,row) in ctx.export_history.iter().enumerate(){
                ui.group(|ui|{
                    ui.horizontal_wrapped(|ui|{
                        ui.strong(format!("{} · {:?}",row.preset.id,row.state));
                        if row.state==JobState::Queued&&ui.small_button("Cancel queued").clicked(){cancel=Some(i)}
                        if row.state==JobState::Running{
                            if let Some(stage)=ctx.build_stage(){ui.label(stage.label());}
                        }
                        if let Some(out)=&row.output{
                            if ui.small_button("Open output").clicked(){folder=Some(out.clone());}
                            if !row.archived&&row.state==JobState::Complete&&ui.add_enabled(!busy,egui::Button::new("Launch Web (local)")).clicked(){if let Some(sha)=&row.receipt_sha256{launch=Some((out.clone(),sha.clone()));}}
                            if row.archived&&row.state==JobState::Complete&&ui.add_enabled(!busy&&row.archive.as_ref().is_some_and(|a|a.player()),egui::Button::new("Packed Preview (exact player)")).clicked(){if let Some(a)=&row.archive{if let Err(e)=crate::infrastructure::build::preview_addressable_output(a){self.message=e}}}

                            if !row.archived&&row.state==JobState::Complete&&row.preset.mode==BuildMode::Release&&!row.preset.size.full_baseline&&row.size_report.as_ref().is_some_and(|s|s.kind=="clipped")
                                &&ui.add_enabled(!busy,egui::Button::new("Package FC8 (local)")).clicked(){if let Some(sha)=&row.receipt_sha256{production=Some((row.preset.id.clone(),sha.clone()));}}
                        }
                    });
                    ui.small(&row.message);
                    if let Some(size)=&row.size_report{
                        ui.label(format!("{} · installed {} B · raw/gzip/Brotli {}/{}/{} B",size.kind,size.totals.installed_bytes,size.totals.raw_transfer_bytes,size.totals.gzip_transfer_bytes,size.totals.brotli_transfer_bytes));
                        if let Some(path)=&size.report_path{if ui.small_button("Open full FC6 JSON report").clicked(){report_file=Some(path.clone());}}
                        if let Some(c)=&size.comparison{
                            ui.label(format!("vs {} · installed delta {:+} B · reusable resource {} B · new unique {} B",c.baseline_kind,c.deltas.get("installedBytes").copied().unwrap_or(0),c.reusable_resource_bytes,c.new_unique_resource_bytes));
                        }
                        ui.collapsing(format!("FC6 category breakdown · {}",row.preset.id),|ui|{
                            egui::Grid::new(("fc6-categories",i)).num_columns(4).striped(true).show(ui,|ui|{
                                ui.label("Category");ui.label("Installed B");ui.label("gzip B");ui.label("Brotli B");ui.end_row();
                                for c in &size.categories{ui.label(&c.name);ui.label(c.raw_bytes.to_string());ui.label(c.gzip_transfer_bytes.to_string());ui.label(c.brotli_transfer_bytes.to_string());ui.end_row();}
                            });
                        });
                    }
                });
            }
            if let Some((id,sha))=production{
                if let Some(root)=ctx.assets_repo().absolute_path("db://assets").and_then(|p|p.parent().map(|p|p.to_owned())){
                    let (send,recv)=mpsc::channel();self.production_job=Some(recv);self.message="FC8 packaging exact local Release receipt…".into();
                    std::thread::spawn(move||{let _=send.send(crate::infrastructure::build::package_production(&root,&id,&sha).map(ProductionResult::Package));});
                }else{self.message="FC8 project path unavailable".into();}
            }
            if let Some(i)=cancel{ctx.cancel_queued_export(i);}
            if let Some(p)=folder{ctx.open_path(&p);}
            if let Some(p)=report_file{ctx.open_path(&p);}
            if let Some((p,sha))=launch{match crate::infrastructure::build::launch(&p,&sha){Ok(())=>self.message="Local server started in a separate console. Close it or Ctrl+C to stop.".into(),Err(e)=>self.message=e}}
            if ctx.export_history.iter().any(|r|r.state==JobState::Running)&&ui.button("Cancel export queue").clicked(){ctx.cancel_build();}
        });
    }
}
