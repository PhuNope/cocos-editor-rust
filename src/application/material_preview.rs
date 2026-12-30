//! Detached V2 material pass preview; no alternate shader implementation.
use super::{EditorContext,build::BuildSnapshot,commands::{Batch,SetProperty,Command},scene3d::Stamp};
use crate::domain::{Scene,NodeId,Component,ComponentId,Value,Vec2,Vec3,Color,asset::AssetInfo,material::Material,render_objects,renderer_asset};

const BASE:i64=1<<25;
const EFFECT:i64=1<<23;

#[derive(Clone,Debug,PartialEq)]
pub struct Request{
    pub url:String,pub material:String,pub source:String,pub pass:usize,pub texture:String,pub background:Color,
    pub stamp:Stamp,
}
fn asset<'a>(assets:&'a[AssetInfo],id:&str,kind:&str,suffix:&str,limit:u64)->Result<&'a AssetInfo,String>{
    let mut matches=assets.iter().filter(|a|a.uuid==id);
    let a=matches.next().ok_or("Asset missing")?;
    if matches.next().is_some()||a.editor_only||a.is_dir||a.asset_type!=kind||a.size>limit||!a.url.to_ascii_lowercase().ends_with(suffix){
        return Err(format!("Expected one runtime {suffix} within the size limit"));
    }
    Ok(a)
}
pub(crate) fn textures(assets:&[AssetInfo])->Vec<&AssetInfo>{
    assets.iter().filter(|a|!a.is_dir&&!a.editor_only&&a.asset_type=="texture"&&a.size<=4*1024*1024&&a.url.to_ascii_lowercase().ends_with(".png")).take(256).collect()
}
/// Resolve each exact Effect meta UUID; match the runtime reader's limit.
pub(crate) fn dependencies(ctx:&EditorContext,doc:&Material,pass:usize)->Result<(String,Vec<String>),String>{
    let mut found=None;
    for (i,a) in ctx.assets.iter().filter(|a|a.asset_type=="effect"&&!a.is_dir&&!a.editor_only).enumerate(){
        if i>=256{return Err("Too many indexed Effects".into())}
        let Ok(text)=ctx.assets_repo().read_text(&format!("{}.meta",a.url))else{continue};
        let Ok(meta)=serde_json::from_str::<serde_json::Value>(&text)else{continue};
        if meta["importer"]=="effect"&&meta["uuid"].as_str()==Some(doc.effect.as_str()){
            if a.size>128*1024||!a.url.to_ascii_lowercase().ends_with(".effect"){return Err("Effect exceeds preview limits".into())}
            if found.replace(a.url.clone()).is_some(){return Err("Ambiguous Effect UUID".into())}
        }
    }
    let effect=found.ok_or("Missing runtime Effect .meta UUID")?;
    doc.clone().with_effect(&ctx.assets_repo().read_text(&effect)?)?;

    let refs=doc.texture_ids(pass)?.iter().map(|id|{
        asset(&ctx.assets,id,"texture",".png",4*1024*1024).map(|a|a.url.clone())
    }).collect::<Result<Vec<_>,_>>()?;
    Ok((effect,refs))
}
fn validate(ctx:&EditorContext,url:&str,id:&str,source:&str,pass:usize)->Result<(),String>{
    if ctx.runtime_reserved()||ctx.playing||ctx.build_busy()||ctx.prefab_edit_url().is_some(){return Err("Stop runtime/build work and exit Prefab Stage first".into())}
    let a=asset(&ctx.assets,id,"material",".mtl",64*1024)?;
    if a.url!=url||ctx.assets_repo().identity_for_url(url)?!=id||ctx.assets_repo().read_text(url)?!=source{return Err("Material changed; Reload Inspector".into())}
    let doc=Material::parse(source)?;
    dependencies(ctx,&doc,pass)?;
    Ok(())
}
fn component(scene:&mut Scene,owner:NodeId,kind:&str,fields:Vec<(&str,Value)>){
    let id=ComponentId(scene.alloc_id());
    scene.node_mut(owner).expect("private preview owner").components.push(Component{id,type_id:kind.into(),enabled:true,props:fields.into_iter().map(|(k,v)|(k.into(),v)).collect()});
}
pub(crate) fn prepare(ctx:&EditorContext,req:&Request)->Result<BuildSnapshot,String>{
    if !req.stamp.is_current(ctx){return Err("Material preview request is stale".into())}
    validate(ctx,&req.url,&req.material,&req.source,req.pass)?;
    let a=asset(&ctx.assets,&req.texture,"texture",".png",4*1024*1024)?;
    if ctx.assets_repo().identity_for_url(&a.url)?!=req.texture{return Err("Texture identity changed".into())}
    let mut s=ctx.capture_build_snapshot();
    let mut scene=Scene::new("Material Pass Preview");
    let root=scene.root;
    let camera=scene.create_node(root,"Preview Camera",None).map_err(|e|e.to_string())?;
    scene.node_mut(camera).unwrap().position=Vec3::new(0.,0.,100.);
    component(&mut scene,camera,"cc.Camera",vec![
        ("projection",Value::Enum(0)),("priority",Value::Int(0)),("orthoHeight",Value::Float(180.)),
        ("near",Value::Float(1.)),("far",Value::Float(1000.)),("clearFlags",Value::Enum(7)),
        ("visibility",Value::Int(BASE|EFFECT)),("clearColor",Value::Color(req.background)),
    ]);
    component(&mut scene,camera,render_objects::TYPE,vec![
        ("featureName",Value::String("Preview selected pass".into())),("injectionPoint",Value::Enum(0)),
        ("filterLayers",Value::Int(EFFECT)),("stencilLayers",Value::Int(0)),("stencil",Value::Enum(0)),
        ("overrideMaterial",Value::Enum(3)),("overrideColor",Value::Color(Color::rgba(255,255,255,255))),
        ("materialAsset",Value::Asset(Some(req.material.clone()))),("passIndex",Value::Int(req.pass as i64)),
    ]);
    for (name,x,layer) in [("Reference",-140.,BASE),("Material",140.,EFFECT)]{
        let id=scene.create_node(root,name,None).map_err(|e|e.to_string())?;
        let n=scene.node_mut(id).unwrap();n.position=Vec3::new(x,0.,0.);n.layer=layer;
        component(&mut scene,id,"cc.UITransform",vec![("contentSize",Value::Vec2(Vec2::new(220.,220.))),("anchorPoint",Value::Vec2(Vec2::new(0.5,0.5)))]);
        component(&mut scene,id,"cc.Sprite",vec![("spriteFrame",Value::Asset(Some(req.texture.clone()))),("type",Value::Enum(0)),("sizeMode",Value::Enum(0)),("color",Value::Color(Color::rgba(255,255,255,255)))]);
    }
    s.scene=scene;s.scene_url=None;s.design=(640.,360.);s.interfaces.clear();s.implementations.clear();
    Ok(s)
}
pub(crate) fn targets(ctx:&EditorContext)->Vec<(NodeId,ComponentId,String)>{
    ctx.scene.nodes().filter(|n|ctx.editor_can_select(n.id)&&n.component("cc.Camera").is_some_and(|c|c.get(renderer_asset::PROPERTY).is_none_or(|v|matches!(v,Value::Asset(None)|Value::Null))))
        .flat_map(|n|render_objects::features(n).map(move|f|(n.id,f.id,format!("{} / {} #{}",n.name,render_objects::name(f).unwrap_or("Render Objects"),f.id.0))))
        .take(128).collect()
}
pub(crate) fn assign(ctx:&mut EditorContext,url:&str,id:&str,source:&str,pass:usize,target:(NodeId,ComponentId))->Result<(),String>{
    validate(ctx,url,id,source,pass)?;
    let (owner,feature)=target;
    if !targets(ctx).iter().any(|(n,c,_)|(*n,*c)==target){return Err("Choose an editable inline Camera Render Objects feature".into())}
    let c=ctx.scene.node(owner).and_then(|n|n.component_by_id(feature)).ok_or("Feature no longer exists")?;
    render_objects::event(c)?;render_objects::name(c)?;
    let pairs=[("overrideMaterial",Value::Enum(3)),("materialAsset",Value::Asset(Some(id.into()))),("passIndex",Value::Int(pass as i64))];
    let commands:Vec<Box<dyn Command>>=pairs.into_iter().filter(|(k,v)|c.get(k)!=Some(v)).map(|(k,v)|Box::new(SetProperty::new(owner,feature,k,v)) as Box<dyn Command>).collect();
    if commands.is_empty(){return Ok(())}
    if !ctx.execute(Box::new(Batch::new("Assign Material pass",commands))){return Err("Could not assign Material".into())}
    Ok(())
}
