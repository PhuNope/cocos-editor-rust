//! Explicit stable UUID migration/repair. Discovery and selection do not
//! write metadata. Repair buttons operate on the current on-disk inventory.
use crate::{application::{EditorContext,Selection},domain::asset_identity::{IdentityReport,IdentityRow,IdentityStatus},
    extension::api::{Panel,PanelEnv}};
use egui::{ComboBox,RichText,Ui};

#[derive(Default)]
pub struct AssetIdentityPanel{
    report:Option<Result<IdentityReport,String>>,status:String,search:String,
    missing:String,replacement:String,keep:String,change:String,source:String,folder:String
}
fn choose(ui:&mut Ui,id:&str,value:&mut String,rows:impl Iterator<Item=String>){
    ComboBox::from_id_salt(id).selected_text(if value.is_empty(){"Select exact asset URL".into()}else{value.clone()}).show_ui(ui,|ui|{
        ui.selectable_value(value,String::new(),"None");
        for url in rows.take(400){ui.selectable_value(value,url.clone(),url);}
    });
}
impl AssetIdentityPanel{
    fn refresh(&mut self,ctx:&EditorContext){self.report=Some(ctx.assets_repo().identity_report());}
    fn result(&mut self,ctx:&EditorContext,result:Result<String,String>){
        self.status=result.unwrap_or_else(|e|format!("Not applied: {e}"));
        self.refresh(ctx);
    }
}
impl Panel for AssetIdentityPanel{
    fn ui(&mut self,ui:&mut Ui,env:&mut PanelEnv){
        let ctx=&mut *env.ctx;
        if self.report.is_none(){self.refresh(ctx);}
        let busy=ctx.asset_identity_busy();
        ui.heading("Asset Identity · Stable UUID");
        ui.label("Metadata is separate from Cocos .meta. Migration preserves existing legacy IDs. Scanning never writes.");
        ui.horizontal(|ui|{
            if ui.button("Refresh").clicked(){self.refresh(ctx);}
            let migrate=ui.add_enabled(!busy,egui::Button::new("Migrate / Register Assets"));
            #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("asset-id-migrate"),migrate.rect));
            if migrate.clicked(){let r=ctx.migrate_asset_identities().map(|n|format!("{n} asset identities registered"));self.result(ctx,r);}
        });
        if !self.status.is_empty(){ui.label(&self.status);}
        let Some(report)=&self.report else{return};
        let report=match report{Ok(r)=>r.clone(),Err(e)=>{ui.colored_label(egui::Color32::LIGHT_RED,e);return;}};
        let rows=&report.rows;
        let count=|kind|rows.iter().filter(|r|r.status==kind).count();
        ui.strong(format!("{} · {} registered · {} legacy · {} missing · {} collisions",
            if report.migrated{"Metadata v1"}else{"Legacy project"},count(IdentityStatus::Tracked),count(IdentityStatus::Legacy),count(IdentityStatus::Missing),count(IdentityStatus::Collision)));
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Filter by path or UUID"));
        let q=self.search.to_lowercase();
        let matched=|r:&&IdentityRow|r.url.to_lowercase().contains(&q)||r.uuid.contains(&q);
        egui::ScrollArea::vertical().max_height(195.).id_salt("asset-identity-rows").show(ui,|ui|{
            for row in rows.iter().filter(matched).take(400){
                ui.horizontal_wrapped(|ui|{
                    let color=match row.status{IdentityStatus::Tracked=>egui::Color32::LIGHT_GREEN,IdentityStatus::Legacy=>egui::Color32::GRAY,_=>egui::Color32::LIGHT_RED};
                    ui.colored_label(color,format!("{:?}",row.status));ui.label(&row.url);ui.label(RichText::new(&row.uuid).monospace().weak());
                });
            }
        });
        ui.separator();
        ui.strong("Repair external move / rename");
        ui.label("Select a missing registered source and an unregistered replacement. No source files are moved.");
        choose(ui,"missing",&mut self.missing,rows.iter().filter(|r|r.status==IdentityStatus::Missing).map(|r|r.url.clone()));
        choose(ui,"replacement",&mut self.replacement,rows.iter().filter(|r|matches!(r.status,IdentityStatus::Legacy|IdentityStatus::Collision)).map(|r|r.url.clone()));
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(!busy&&!self.missing.is_empty()&&!self.replacement.is_empty(),egui::Button::new("Reattach old UUID")).clicked(){
                let r=ctx.repair_asset_identity_move(&self.missing,&self.replacement).map(|_|"Identity reattached; source unchanged".into());
                self.result(ctx,r);
            }
            if ui.add_enabled(!busy&&!self.missing.is_empty(),egui::Button::new("Retire missing UUID (references stay missing)")).clicked(){
                let r=ctx.retire_missing_asset_identity(&self.missing).map(|_|"Missing UUID retired; never reused".into());
                self.result(ctx,r);
            }
        });
        ui.separator();
        ui.strong("Repair duplicate identity");
        ui.label("Choose the asset that keeps existing references and the asset receiving a fresh ID.");
        choose(ui,"survivor",&mut self.keep,rows.iter().filter(|r|r.status==IdentityStatus::Collision).map(|r|r.url.clone()));
        choose(ui,"duplicate",&mut self.change,rows.iter().filter(|r|r.status==IdentityStatus::Collision).map(|r|r.url.clone()));
        if ui.add_enabled(!busy&&!self.keep.is_empty()&&!self.change.is_empty()&&self.keep!=self.change,egui::Button::new("Keep first UUID / re-ID second")).clicked(){
            let r=ctx.repair_asset_identity_collision(&self.keep,&self.change).map(|_|"Collision repaired; source files unchanged".into());
            self.result(ctx,r);
        }
        ui.separator();
        ui.strong("Move asset or folder");
        if let Selection::Asset(url)=ctx.selection.current(){
            if ui.small_button("Use selected asset").clicked(){self.source=url.clone();}
        }
        choose(ui,"move-source",&mut self.source,rows.iter().filter(|r|matches!(r.status,IdentityStatus::Tracked|IdentityStatus::Legacy)).map(|r|r.url.clone()));
        choose(ui,"move-folder",&mut self.folder,std::iter::once("db://assets".into()).chain(rows.iter().filter(|r|r.is_dir&&matches!(r.status,IdentityStatus::Tracked|IdentityStatus::Legacy)).map(|r|r.url.clone())));
        if ui.add_enabled(!busy&&!self.source.is_empty()&&!self.folder.is_empty(),egui::Button::new("Move (preserve UUID)")).clicked(){
            let r=ctx.move_asset(&self.source,&self.folder).map(|u|format!("Moved to {u}"));
            self.result(ctx,r);
        }
    }
}

#[cfg(test)]
#[test]
fn asset_identity_panel_migration_is_explicit_and_preserves_uuid(){
    use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
    use egui::{Event,Id,Modifiers,PointerButton,Pos2,RawInput,Rect};
    let fixture=LayoutSaveFixture::new();let mut ctx=fixture.open();
    let original=ctx.assets.clone();let meta=fixture.root().join("settings/asset-identities.json");
    let gui=egui::Context::default();let mut panel=AssetIdentityPanel::default();
    let reg=crate::extension::registry::Registries::default();
    let frame=|ctx:&mut EditorContext,panel:&mut AssetIdentityPanel,events:Vec<Event>|{
        let mut out=gui.run_ui(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,egui::vec2(1000.,900.))),focused:true,events,..Default::default()},
            |ui|panel.ui(ui,&mut PanelEnv{ctx,reg:&reg,focused:true}));out.textures_delta.clear();
    };
    frame(&mut ctx,&mut panel,vec![]);frame(&mut ctx,&mut panel,vec![]);
    assert!(!meta.exists());
    let pos=gui.data(|d|d.get_temp::<Rect>(Id::new("asset-id-migrate"))).unwrap().center();
    frame(&mut ctx,&mut panel,vec![Event::PointerMoved(pos)]);
    for pressed in [true,false]{frame(&mut ctx,&mut panel,vec![Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);}
    frame(&mut ctx,&mut panel,vec![]);
    assert!(meta.exists(),"explicit migration should write metadata");
    for a in original{assert_eq!(ctx.asset(&a.url).unwrap().uuid,a.uuid);}
}
