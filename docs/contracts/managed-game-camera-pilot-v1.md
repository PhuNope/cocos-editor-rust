# Managed Game Camera pilot v1

This optional interaction demo extends Camera input v1. It starts off in
each new session. The Running Game panel may send a pilot event with exactly
two fields, type set to pilot and enabled set to a boolean. Keep the most
recent toggle on input queue overflow, after resetting held controls. The
existing packet, sequence, size and session limits still apply.

Only the Camera profile stages camera-pilot.mjs. Include its bytes in the
sealed game inventory. The private host releases held controls on toggle and
imports the fixed module on the current game page. No caller-supplied code,
module path or resource URL is accepted.

The module owns one transient cc.Node, cc.input subscriptions and two
Director callbacks. Display a pixel ship in the visible canvas crop through
a WebGL draw after Camera rendering, before presentation. Space recenters,
primary press and drag place it, WASD and arrows move it with bounded delta
time. Disable removes listeners and destroys the temporary node. Stop and
window close dispose the isolated game. No changes to the authored snapshot,
scene file or history. This does not enable user scripts or general Sprite
or Canvas scene deserialization.
