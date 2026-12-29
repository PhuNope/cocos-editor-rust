//! Undo/redo stack over [`Command`]s.

use std::time::{Duration, Instant};

use super::commands::{CmdResult, Command};
use crate::domain::Scene;

pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    limit: usize,
    merge_window: Duration,
    /// Increases on every change (execute, undo, redo); views that cache data watch it.
    version: u64,
    /// Next state id handed to a new or merged step.
    next_state: u64,
    /// State id of the newest step when the scene was saved (0: no step, the loaded scene).
    saved_state: u64,
}

struct Entry {
    cmd: Box<dyn Command>,
    gesture: Option<u64>,
    at: Instant,
    /// The scene state this step leads to. It moves with the step between the undo and redo
    /// stacks, so undoing back to the saved state (or redoing to it) is clean again.
    state: u64,
}

impl History {
    pub fn new(limit: usize, merge_window_ms: u64) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
            merge_window: Duration::from_millis(merge_window_ms),
            version: 0,
            next_state: 1,
            saved_state: 0,
        }
    }

    fn new_state(&mut self) -> u64 {
        let s = self.next_state;
        self.next_state += 1;
        s
    }

    /// The state the scene is in now: the newest step's, or 0 with nothing to undo.
    fn current_state(&self) -> u64 {
        self.undo.last().map(|e| e.state).unwrap_or(0)
    }

    /// Apply a command and record it. Commands carrying the same `gesture` key in quick
    /// succession (a drag on one field) fold into a single undo step.
    pub fn execute(&mut self, scene: &mut Scene, cmd: Box<dyn Command>, gesture: Option<u64>) -> CmdResult {
        self.execute_with_merge(scene,cmd,gesture,false)
    }

    /// Explicit Inspector gesture. The panel calls end_gesture on pointer
    /// release; a slow or paused drag does not split the undo transaction.
    pub fn execute_continuous(&mut self,scene:&mut Scene,cmd:Box<dyn Command>,gesture:Option<u64>)->CmdResult{
        self.execute_with_merge(scene,cmd,gesture,true)
    }

    fn execute_with_merge(&mut self,scene:&mut Scene,mut cmd:Box<dyn Command>,gesture:Option<u64>,continuous:bool)->CmdResult{
        cmd.apply(scene)?;
        self.redo.clear();
        let now = Instant::now();
        if let (Some(g), Some(top)) = (gesture, self.undo.last_mut())
            && top.gesture == Some(g)
            && (continuous || now.duration_since(top.at) <= self.merge_window)
            && top.cmd.can_merge(cmd.as_ref())
        {
            top.cmd.merge(cmd.as_ref());
            top.at = now;
            self.version += 1;
            let state = self.next_state;
            self.next_state += 1;
            if let Some(top) = self.undo.last_mut() {
                top.state = state;
            }
            return Ok(());
        }
        self.version += 1;
        let state = self.new_state();
        self.undo.push(Entry { cmd, gesture, at: now, state });
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        Ok(())
    }

    pub fn undo(&mut self, scene: &mut Scene) -> Option<String> {
        self.try_undo(scene).ok().flatten()
    }

    pub fn try_undo(&mut self, scene: &mut Scene) -> Result<Option<String>, String> {
        let Some(mut e) = self.undo.pop() else { return Ok(None) };
        if let Err(error) = e.cmd.try_revert(scene) {
            self.undo.push(e);
            return Err(error);
        }
        self.version += 1;
        let label = e.cmd.label();
        self.redo.push(e);
        Ok(Some(label))
    }

    pub fn redo(&mut self, scene: &mut Scene) -> Option<String> {
        self.try_redo(scene).ok().flatten()
    }

    pub fn try_redo(&mut self, scene: &mut Scene) -> Result<Option<String>, String> {
        let Some(mut e) = self.redo.pop() else { return Ok(None) };
        if let Err(error) = e.cmd.apply(scene) {
            self.redo.push(e);
            return Err(error);
        }
        self.version += 1;
        let label = e.cmd.label();
        e.gesture = None;
        e.at = Instant::now();
        self.undo.push(e);
        Ok(Some(label))
    }

    /// End a drag merge boundary before moving between document activations.
    pub fn end_gesture(&mut self) {
        if let Some(top) = self.undo.last_mut() { top.gesture = None; }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<String> {
        self.undo.last().map(|e| e.cmd.label())
    }

    pub fn redo_label(&self) -> Option<String> {
        self.redo.last().map(|e| e.cmd.label())
    }

    pub fn len(&self) -> usize {
        self.undo.len()
    }

    pub fn is_empty(&self) -> bool {
        self.undo.is_empty()
    }

    pub fn mark_saved(&mut self) {
        self.saved_state = self.current_state();
        self.end_gesture();
    }

    /// Changes on every execute/undo/redo; views that cache data reload when it moves.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The scene differs from what was saved (or loaded). Undoing every change since the save
    /// makes it clean again.
    pub fn is_dirty(&self) -> bool {
        self.current_state() != self.saved_state
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.version += 1;
        self.saved_state = 0;
    }

    /// Labels of the undo stack, newest first (for the History view).
    pub fn labels(&self) -> Vec<(u64, String)> {
        self.undo.iter().rev().map(|e| (e.state, e.cmd.label())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::commands::{NodeField, SetNodeField};
    use crate::domain::Vec3;

    #[test]
    fn drags_merge_into_one_step() {
        let mut s = Scene::new("s");
        let n = s.create_node(s.root, "n", None).unwrap();
        let mut h = History::new(50, 1000);
        for x in 1..=5 {
            let c = SetNodeField::new(n, NodeField::Position(Vec3::new(x as f64, 0.0, 0.0)));
            h.execute(&mut s, Box::new(c), Some(7)).unwrap();
        }
        assert_eq!(h.len(), 1);
        h.undo(&mut s);
        assert_eq!(s.node(n).unwrap().position, Vec3::ZERO);
        h.redo(&mut s);
        assert_eq!(s.node(n).unwrap().position.x, 5.0);
    }

    #[test]
    fn undoing_back_to_the_save_is_clean() {
        let mut s = Scene::new("s");
        let n = s.create_node(s.root, "n", None).unwrap();
        let mut h = History::new(50, 0);
        let mv = |x: f64| Box::new(SetNodeField::new(n, NodeField::Position(Vec3::new(x, 0.0, 0.0))));
        assert!(!h.is_dirty());
        h.execute(&mut s, mv(1.0), None).unwrap();
        assert!(h.is_dirty());
        h.undo(&mut s);
        assert!(!h.is_dirty(), "nothing left to undo: same as loaded");
        h.redo(&mut s);
        h.mark_saved();
        h.execute(&mut s, mv(2.0), None).unwrap();
        h.undo(&mut s);
        assert!(!h.is_dirty(), "back at the save");
        h.undo(&mut s);
        assert!(h.is_dirty(), "before the save");
        h.redo(&mut s);
        assert!(!h.is_dirty(), "redo back to the save");
    }
}
