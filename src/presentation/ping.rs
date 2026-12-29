//! Cross-panel requests made from inside property drawers (which can't reach the editor
//! context): "locate this asset in the Assets panel" and "select this node".

use egui::{Context, Id};

use crate::domain::NodeId;

const PING: &str = "ping-asset";
const SELECT: &str = "select-node";

/// Highlight an asset in the Assets panel for a moment (and open its folders).
pub fn ping_asset(ctx: &Context, url: &str) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(Id::unique(PING), (url.to_owned(), now)));
}

/// The asset being pinged and how long ago (seconds), if within the highlight time.
pub fn current_ping(ctx: &Context) -> Option<(String, f64)> {
    let now = ctx.input(|i| i.time);
    ctx.data(|d| d.get_temp::<(String, f64)>(Id::unique(PING))).map(|(u, t)| (u, now - t)).filter(|(_, age)| *age < 2.0)
}

const PING_NODE: &str = "ping-node";

/// Highlight a node in the Hierarchy for a moment (its parents open) without selecting it.
pub fn ping_node(ctx: &Context, id: NodeId) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(Id::unique(PING_NODE), (id, now)));
}

/// The node being pinged and how long ago (seconds), if within the highlight time.
pub fn current_node_ping(ctx: &Context) -> Option<(NodeId, f64)> {
    let now = ctx.input(|i| i.time);
    ctx.data(|d| d.get_temp::<(NodeId, f64)>(Id::unique(PING_NODE))).map(|(n, t)| (n, now - t)).filter(|(_, age)| *age < 2.0)
}

pub fn request_select_node(ctx: &Context, id: NodeId) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(SELECT), Some(id)));
}

pub fn take_select_request(ctx: &Context) -> Option<NodeId> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Option<NodeId>>(Id::unique(SELECT)).take())
}


/// Drop local-ID requests made by the outgoing graph. Asset pings are project-wide.
pub(super) fn clear_node_requests(ctx:&Context){
    ctx.data_mut(|d|{
        d.remove::<(NodeId,f64)>(Id::unique(PING_NODE));
        d.remove::<Option<NodeId>>(Id::unique(SELECT));
    });
}
