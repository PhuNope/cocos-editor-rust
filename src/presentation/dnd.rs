//! Drag and drop helpers. egui's `Response::dnd_release_payload::<T>()` takes the payload out
//! before checking its type, so asking for the wrong type throws away what is being dragged
//! (a prefab dropped where a node drop is checked first simply vanished). Every drop target
//! goes through [`released`], which only takes a payload of the asked type.

use std::any::Any;
use std::sync::Arc;

use egui::Response;

/// The payload of type `P` dropped on `resp` this frame; other payloads are left alone.
pub fn released<P: Any + Send + Sync>(resp: &Response) -> Option<Arc<P>> {
    if egui::DragAndDrop::has_payload_of_type::<P>(&resp.ctx) { resp.dnd_release_payload::<P>() } else { None }
}
