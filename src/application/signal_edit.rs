//! A detached authoring draft; only an explicitly applied, current draft writes.
use crate::{application::{commands::SetProperty,context::EditorContext},
    domain::{ComponentId,NodeId,Value,signals::{self,Binding}}};

#[derive(Clone,Debug)]
pub struct SignalEdit {
    pub owner:NodeId,pub source:ComponentId,pub bindings:Vec<Binding>,
    epoch:u64,revision:u64,before:Option<Value>,
}
impl SignalEdit {
    pub fn open(ctx:&EditorContext,owner:NodeId,source:ComponentId)->Result<Self,String>{
        let c=ctx.scene.node(owner).and_then(|n|n.component_by_id(source)).filter(|c|c.type_id=="cc.Button").ok_or("Select an exact Button component")?;
        if c.props.contains_key(crate::domain::semantic::managed_authoring::SLOT){return Err("EV4 typed events own this Button; use Serializable Events Inspector".into())}
        let before=c.get(signals::PROPERTY).cloned();
        let bindings=signals::decode(before.as_ref())?;
        Ok(Self{owner,source,bindings,epoch:ctx.scene_document_epoch(),revision:ctx.history.version(),before})
    }
    pub fn current(&self,ctx:&EditorContext)->bool{
        self.epoch==ctx.scene_document_epoch()&&self.revision==ctx.history.version()
            &&ctx.scene.node(self.owner).and_then(|n|n.component_by_id(self.source))
                .is_some_and(|c|c.type_id=="cc.Button"&&!c.props.contains_key(crate::domain::semantic::managed_authoring::SLOT)&&c.get(signals::PROPERTY)==self.before.as_ref())
    }
    pub fn changed(&self)->bool{signals::decode(self.before.as_ref()).is_ok_and(|b|b!=self.bindings)}
    pub fn apply(&self,ctx:&mut EditorContext)->Result<(),String>{
        if ctx.playing||ctx.runtime_reserved()||ctx.build_busy()||ctx.packages_busy(){return Err("Cannot edit signals while runtime/build/package is active".into())}
        if !self.current(ctx){return Err("Signal draft is stale; reload before applying".into())}
        if !ctx.editor_can_select(self.owner){return Err("Source node is not editable".into())}
        signals::validate(&ctx.scene,&self.bindings)?;
        if !self.changed(){return Ok(())}
        if !ctx.execute(Box::new(SetProperty::new(self.owner,self.source,signals::PROPERTY,signals::encode(&self.bindings)))){return Err("Signal edit rejected; inspect Console".into())}
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn signal_draft_applies_once_undo_redo_and_stale_source_is_rejected(){
    use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
    use crate::domain::{signals::Action,Component};
    let f=LayoutSaveFixture::new();
    let mut ctx=f.open();
    let root=ctx.scene.root;
    let owner=ctx.scene.create_node(root,"Source Button",None).unwrap();
    let target=ctx.scene.create_node(root,"Target",None).unwrap();
    let source=ComponentId(ctx.scene.alloc_id());
    let component=ComponentId(ctx.scene.alloc_id());
    ctx.scene.node_mut(owner).unwrap().components.push(Component{id:source,type_id:"cc.Button".into(),enabled:true,props:Default::default()});
    ctx.scene.node_mut(target).unwrap().components.push(Component{id:component,type_id:"cc.Label".into(),enabled:true,props:Default::default()});
    let mut draft=SignalEdit::open(&ctx,owner,source).unwrap();
    draft.bindings.push(Binding{id:"test-1".into(),enabled:true,target:Some(target),action:Action::LabelText,arg:Value::String("click".into())});
    let version=ctx.history.version();
    assert!(draft.apply(&mut ctx).is_ok());
    assert_eq!(ctx.history.version(),version+1);
    assert!(draft.apply(&mut ctx).is_err());
    ctx.undo();
    assert!(ctx.scene.node(owner).unwrap().component_by_id(source).unwrap().get(signals::PROPERTY).is_none());
    ctx.redo();
    let current=SignalEdit::open(&ctx,owner,source).unwrap();
    assert_eq!(current.bindings,draft.bindings);
}
