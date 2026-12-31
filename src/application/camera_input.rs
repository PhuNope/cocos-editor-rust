//! Session-local, bounded editor-to-game input. No general command channel.
use std::sync::{Arc, Mutex, atomic::{AtomicU64,Ordering}};
use serde::Serialize;
use super::managed_game_lifecycle::GameSessionId;

const MAX_EVENTS: usize = 16;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub(crate) enum CameraKey {
    KeyB, KeyC, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyT, KeyU, KeyV, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    KeyW, KeyA, KeyS, KeyD, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Space, Tab, Enter, ShiftLeft, Backspace, Delete, Home, End,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub(crate) struct ScenePose{
    pub position:[f64;3],pub euler:[f64;3],pub projection:u8,pub ortho_height:f64,pub near:f64,pub far:f64,
}
impl ScenePose{
    pub(crate) fn valid(self)->bool{
        self.position.iter().all(|p|p.is_finite()&&p.abs()<=1e6)
            &&(-90. ..=90.).contains(&self.euler[0])&&(-180. ..=180.).contains(&self.euler[1])&&self.euler[2]==0.
            &&self.projection<=1&&(0.001..=1e6).contains(&self.ortho_height)
            &&self.near.is_finite()&&self.near>0.&&self.far.is_finite()&&self.far>self.near&&self.far<=2e6
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum CameraEvent {
    Move { x: u16, y: u16 },
    Button { x: u16, y: u16, down: bool },
    Wheel { x:u16,y:u16,delta:i16 },
    Text { text:String, composing:bool, selection_start:u16, selection_end:u16 },
    Key { code: CameraKey, down: bool },
    Pilot { enabled: bool },
    Reset,
    ScenePose {revision:u64,position:[f64;3],euler:[f64;3],projection:u8,ortho_height:f64,near:f64,far:f64},
    SceneTransform{revision:u64,child:u16,position:[f64;3],euler:[f64;3],scale:[f64;3]},
    SceneBindingTransform{revision:u64,binding:u16,position:[f64;3],euler:[f64;3],scale:[f64;3]},
}

#[derive(Clone)]
pub(crate) struct CameraInput {
    session: GameSessionId,
    pending: Arc<Mutex<Vec<CameraEvent>>>,
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
    last_scene_revision:Arc<AtomicU64>,
}

impl CameraInput {
    pub(crate) fn new(session: GameSessionId) -> Self {
        Self { session, pending: Arc::default(), notify: None,last_scene_revision:Arc::new(AtomicU64::new(0)) }
    }

    pub(crate) fn with_notify(mut self, notify: impl Fn() + Send + Sync + 'static) -> Self {
        self.notify = Some(Arc::new(notify));
        self
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pending.lock().expect("camera input queue").is_empty()
    }

    pub(crate) fn submit(&self, session: GameSessionId, event: CameraEvent) {
        if let CameraEvent::Text{text,composing,selection_start,selection_end}=&event{
            if text.len()>1024||!crate::domain::runtime_ui::text_valid(text,false,256)||selection_start>selection_end||usize::from(*selection_end)>text.encode_utf16().count()||(!*composing&&(*selection_start!=0||*selection_end!=0)){return}
        }
        if matches!(event,CameraEvent::Wheel{delta,..} if delta==0||!(-1200..=1200).contains(&delta)){return}
        if session != self.session||matches!(event,CameraEvent::ScenePose{..}|CameraEvent::SceneTransform{..}|CameraEvent::SceneBindingTransform{..}) { return; }
        let mut events = self.pending.lock().expect("camera input queue");
        let wake = events.is_empty();
        if matches!(event, CameraEvent::Move { .. })
            && matches!(events.last(), Some(CameraEvent::Move { .. })) {
            events.pop();
        }
        // Never drop just one release edge and leave the host holding a key.
        if events.len() >= MAX_EVENTS {
            // A toggle is persistent session state. Preserve its latest value
            // even when the transient movement queue has to be discarded.
            let pilot = std::iter::once(&event).chain(events.iter().rev())
                .find(|item| matches!(item, CameraEvent::Pilot { .. })).cloned();
            events.clear();
            events.push(CameraEvent::Reset);
            events.extend(pilot);
        } else {
            events.push(event);
        }
        drop(events);
        if wake {
            if let Some(notify) = &self.notify { notify(); }
        }
    }

    pub(crate) fn submit_scene_pose(&self,session:GameSessionId,revision:u64,pose:ScenePose)->bool{
        if session!=self.session||revision==0||revision>(1<<53)-1||!pose.valid(){return false}
        let mut events=self.pending.lock().expect("camera input queue");
        if events.iter().any(|e|!matches!(e,CameraEvent::ScenePose{..}))||revision<=self.last_scene_revision.load(Ordering::Relaxed){return false}
        self.last_scene_revision.store(revision,Ordering::Relaxed);
        let wake=events.is_empty();
        events.clear();events.push(CameraEvent::ScenePose{revision,position:pose.position,euler:pose.euler,projection:pose.projection,ortho_height:pose.ortho_height,near:pose.near,far:pose.far});
        drop(events);if wake{if let Some(notify)=&self.notify{notify();}}true
    }

    pub(crate) fn submit_scene_transform(&self,session:GameSessionId,revision:u64,child:u16,t:super::scene3d_edit::Transform)->bool{
        if session!=self.session||revision==0||revision>(1<<53)-1||child>=1024||!t.valid(){return false}
        let arr=|v:crate::domain::Vec3|[v.x,v.y,v.z];
        let mut events=self.pending.lock().expect("camera input queue");
        // Never overwrite another owner's restore or a pending camera pose.
        if events.iter().any(|e|!matches!(e,CameraEvent::SceneTransform{child:other,..} if *other==child))
            ||revision<=self.last_scene_revision.load(Ordering::Relaxed){return false}
        self.last_scene_revision.store(revision,Ordering::Relaxed);
        let wake=events.is_empty();
        events.clear();events.push(CameraEvent::SceneTransform{revision,child,position:arr(t.position),euler:arr(t.rotation),scale:arr(t.scale)});
        drop(events);if wake{if let Some(notify)=&self.notify{notify();}}true
    }
    pub(crate) fn submit_scene_binding_transform(&self,session:GameSessionId,revision:u64,binding:u16,t:super::scene3d_edit::Transform)->bool{
        if session!=self.session||revision==0||revision>(1<<53)-1||binding>=64||!t.valid(){return false}
        let arr=|v:crate::domain::Vec3|[v.x,v.y,v.z];
        let mut events=self.pending.lock().expect("camera input queue");
        if events.iter().any(|e|!matches!(e,CameraEvent::SceneBindingTransform{binding:other,..} if *other==binding))
            ||revision<=self.last_scene_revision.load(Ordering::Relaxed){return false}
        self.last_scene_revision.store(revision,Ordering::Relaxed);
        let wake=events.is_empty();events.clear();
        events.push(CameraEvent::SceneBindingTransform{revision,binding,position:arr(t.position),euler:arr(t.rotation),scale:arr(t.scale)});
        drop(events);if wake{if let Some(notify)=&self.notify{notify();}}true
    }
    pub(crate) fn take(&self) -> Vec<CameraEvent> {
        std::mem::take(&mut *self.pending.lock().expect("camera input queue"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::managed_game_lifecycle::ManagedGameLifecycle;

    #[test]
    fn submitting_an_empty_queue_wakes_once_per_batch_outside_the_lock() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let session = ManagedGameLifecycle::default().begin().unwrap();
        let queue = CameraInput::new(session);
        let reader = queue.clone();
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let input = queue.with_notify(move || {
            assert!(!reader.is_empty());
            count.fetch_add(1, Ordering::Relaxed);
        });
        input.submit(session, CameraEvent::Reset);
        input.submit(session, CameraEvent::Reset);
        assert_eq!(wakes.load(Ordering::Relaxed), 1);
        assert_eq!(input.take().len(), 2);
        input.submit(session, CameraEvent::Reset);
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn scene_absolute_pose_latest_wins_and_replay_is_rejected(){
        let mut ledger=ManagedGameLifecycle::default();let id=ledger.begin().unwrap();let input=CameraInput::new(id);
        let pose=ScenePose{position:[1.,2.,3.],euler:[0.,10.,0.],projection:1,ortho_height:2.,near:0.1,far:100.};
        for revision in 1..50{assert!(input.submit_scene_pose(id,revision,pose))}
        assert!(matches!(input.take().as_slice(),[CameraEvent::ScenePose{revision:49,..}]));
        assert!(!input.submit_scene_pose(id,48,pose));assert!(!input.submit_scene_pose(id,50,ScenePose{position:[f64::NAN,0.,0.],..pose}));
        assert!(input.submit_scene_pose(id,50,pose));
        let event=input.take()[0].clone();input.submit(id,event);assert!(input.is_empty());
    }

    #[test]
    fn scene_transform_coalesces_same_child_without_erasing_camera_or_restore(){
        use crate::{domain::Vec3,application::scene3d_edit::Transform};
        let id=ManagedGameLifecycle::default().begin().unwrap();let input=CameraInput::new(id);
        let t=Transform{position:Vec3::ZERO,rotation:Vec3::ZERO,scale:Vec3::ONE};
        assert!(input.submit_scene_transform(id,1,3,t));
        assert!(!input.submit_scene_transform(id,2,4,t));
        assert!(!input.submit_scene_transform(id,2,3,Transform{scale:Vec3::ZERO,..t}));
        assert!(input.submit_scene_transform(id,2,3,Transform{position:Vec3::new(2.,0.,0.),..t}));
        assert!(matches!(input.take().as_slice(),[CameraEvent::SceneTransform{revision:2,child:3,..}]));
        assert!(!input.submit_scene_transform(id,2,3,t));assert!(input.submit_scene_transform(id,3,3,t));
        let pose=ScenePose{position:[1.,2.,3.],euler:[0.,10.,0.],projection:1,ortho_height:2.,near:0.1,far:100.};
        assert!(!input.submit_scene_pose(id,4,pose));let e=input.take()[0].clone();input.submit(id,e);assert!(input.is_empty());
        assert!(input.submit_scene_pose(id,4,pose));assert!(!input.submit_scene_transform(id,5,3,t));
    }

    #[test]
    fn nested_binding_queue_bounds_and_category_separation(){
        use crate::{domain::Vec3,application::scene3d_edit::Transform};
        let id=ManagedGameLifecycle::default().begin().unwrap();let queue=CameraInput::new(id);
        let t=Transform{position:Vec3::ZERO,rotation:Vec3::ZERO,scale:Vec3::ONE};
        assert!(!queue.submit_scene_binding_transform(id,1,64,t));
        assert!(queue.submit_scene_binding_transform(id,1,2,t));
        assert!(!queue.submit_scene_transform(id,2,2,t));
        assert!(!queue.submit_scene_binding_transform(id,2,3,t));
        assert!(queue.submit_scene_binding_transform(id,2,2,t));
        let events=queue.take();assert!(matches!(events.as_slice(),[CameraEvent::SceneBindingTransform{binding:2,revision:2,..}]));
        queue.submit(id,events[0].clone());assert!(queue.is_empty());
    }

    #[test]
    fn preserves_taps_coalesces_moves_and_resets_on_overflow() {
        let mut ledger = ManagedGameLifecycle::default();
        let id = ledger.begin().unwrap();
        let input = CameraInput::new(id);
        for x in 1..500 { input.submit(id, CameraEvent::Move { x, y: 1 }); }
        let button = |down| CameraEvent::Button { x: 3, y: 4, down };
        input.submit(id, button(true));
        input.submit(id, button(false));
        assert_eq!(input.take(), [CameraEvent::Move { x: 499, y: 1 }, button(true), button(false)]);
        for _ in 0..=MAX_EVENTS { input.submit(id, button(true)); }
        assert_eq!(input.take(), [CameraEvent::Reset]);
        input.submit(id, CameraEvent::Pilot { enabled: true });
        for _ in 0..MAX_EVENTS { input.submit(id, button(true)); }
        assert_eq!(input.take(), [CameraEvent::Reset, CameraEvent::Pilot { enabled: true }]);
        for _ in 0..MAX_EVENTS { input.submit(id, button(true)); }
        input.submit(id, CameraEvent::Pilot { enabled: false });
        assert_eq!(input.take(), [CameraEvent::Reset, CameraEvent::Pilot { enabled: false }]);
        ledger.worker_joined(id, Err(super::super::managed_game_lifecycle::GameFailure::Build)).unwrap();
        let next = CameraInput::new(ledger.begin().unwrap());
        next.submit(id, button(true));
        assert!(next.take().is_empty());
    }
}
