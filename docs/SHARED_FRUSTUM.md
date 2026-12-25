# CRP2h–CRP2al · Shared Mesh culling and re-entry

Open `sample-project/assets/scenes/runtime-shared-mesh.scene`. The three
renderers reference one Mesh. Left and Right also share a blue Material.
Center uses jade. The orthographic Camera looks down −Z from z = 100.

## Paired check and interactive viewer

Use the matching Engine and Editor checkouts, Rust 1.100.1, Node 22.16.0
and Chromium with WebGL2. Run from the Editor root on Linux.

```sh
export COCOS_MANAGED_GAME_ENGINE="$(realpath ../cc-engine-custom)"
export COCOS_MANAGED_GAME_NODE="$(command -v node)"
export COCOS_TEST_CHROME="$(command -v google-chrome)"
(cd "$COCOS_MANAGED_GAME_ENGINE" && npm ci --ignore-scripts --no-audit --no-fund && npm run build:debug-infos)
export COCOS_FRUSTUM_DEMO_DIR="$(mktemp -d)/frustum"
cargo test --locked --lib --features eframe/x11 actual_shared_frustum_reentry -- --ignored
node "$COCOS_FRUSTUM_DEMO_DIR/serve-frustum.mjs"
```

The export directory must be new. Omit COCOS_FRUSTUM_DEMO_DIR for a test-only run.
Open the printed loopback URL. The default **Pan và Zoom** mode changes orthoHeight. **Di chuyển Camera**
moves the orthographic Camera along X. Select **Di chuyển vật thể** to
exercise the previous object movement cases in the same viewer.

## CRP2al · Save Scene, cold reopen and managed Camera

Layout import is an authored command, not a disk write. Apply/Undo/Redo
leave the original scene bytes untouched; explicit Save Scene writes the
current scene URL. Open a fresh Editor context on the same URL before
Play. The disk-backed acceptance fixture copies the shared crystal scene
and its three Mesh/Material resources to an isolated temporary project.
It checks the unchanged asset bytes, clean history on reopen, stable root
and owner UUIDs, and a no-op re-import. The saved runtime packet keeps
all three owners (one shared mesh, two materials), including Right at
x=90 outside the Camera's frustum.

The detached qualification stages the cold-reopened graph using the real
Engine compiler/receipt and boots the original game entry, not the
interactive viewer. It checks the blue Left at (-9.25, 2, 0), jade Center
at (1.5, -2, 0), no Right pixels, live Director frames, pause and clean
Chromium exit. No wheel input or generated scene substitution is involved.
The separate OS-contained EditorApp test opens a fresh app, clicks Play
Camera V2, verifies the streamed Game View pixels twice, clicks Stop and
checks cleanup and unchanged source files. This test requires delegated
Linux cgroup or Windows Job; the detached browser check is not evidence
of that containment.

From Editor root with the matching Engine/Node/Chromium environment:
```sh
cargo test --locked --lib --features eframe/x11 saved_layout_cold_reopen_preserves_complete_managed_packet
cargo test --locked --lib --features eframe/x11 actual_saved_layout_managed_artifact -- --ignored --nocapture
```
Set `COCOS_SAVED_LAYOUT_DEMO_DIR` to a new directory to preserve the actual
verified game assets and PNG evidence. The additional independent CI
qualification pins the matching Editor revision; it does not change the
older wheel oracle or the Engine rendering runtime.

## CRP2ak · Export native layout to the viewer

Open the saved shared mesh scene and choose **File → Export Viewer Layout...**.
Enter an absolute path ending in .json (on Windows **Choose destination...**
opens the system path chooser) and click **Export JSON**. Export evaluates the
current authored graph at the click, including applied but not scene-saved
changes, and never substitutes pending import ghost destinations. Every eligible
direct static leaf mesh owner is included, even off-camera, in stable node-id
order. Scene and owner UUIDs/names, world XYZ and JSON v1 remain the same as
the viewer; the viewer requires the original scene identity and unchanged Z.
Unsupported roots/owners, busy sessions, blank names, nonfinite or
Float32-overflow coordinates and exports greater than 1 MiB are rejected.
The native JSON parser enables exact Float64 round-tripping so even
non-binary decimals and large finite coordinates do not create phantom edits.

The file adapter uses an exclusive new-file create, never overwriting an
existing file, link or scene. Choose a new destination for another export.
No history command, selection change, scene save, or preview apply occurs.
Use the existing viewer **Nhập JSON** to import, **Hoàn tác** to undo,
and **Xuất JSON** to export back; native import remains explicit Preview/Apply.
The Engine runtime and v1 format are unchanged.

## CRP2aj · Scene View ghost preview

The native importer shares a single pending LayoutImportPlan with the
Scene panel. After a valid Preview, Scene View draws read-only 2D world-XY
markers: amber authored origins, aqua imported destinations, displacement
arrows and owner names. They are editor overlays, not new nodes, actual
3D mesh draws, or hit-test targets. The original scene and selection stay
unchanged. The legend includes the number of destinations outside the
visible viewport. **Frame Preview** opens/activates Scene View and fits
before and after positions with the existing zoom limits. Preview itself
does not change camera pan/zoom. Offscreen/extreme coordinates are not
submitted as non-finite painter geometry.

Cancel Preview, Apply, editing/replacing input, or closing/resetting the
import panel removes the ghost. Switching tabs with the importer still
open preserves it. A scene/history change or Play/build/package/prefab
session invalidates the pending plan permanently; preview again to apply.
Apply still creates one native Batch command; normal Undo/Redo and
explicit Save Scene are unchanged. No v1 format or Engine runtime change.

## CRP2ai · Import a native JSON file

In the Editor, open the saved shared mesh scene and choose File → Import
Viewer Layout.... Choose **Browse JSON...** on Windows, type an absolute
path and click **Load JSON** on any desktop host, or drop a single .json
file onto the labeled drop area. All three paths load a read-only bounded
UTF-8 snapshot and run the existing preflight immediately. The file name
and before/after positions appear in the panel; Apply is still explicit.
Cancelling the Windows chooser preserves the current preview. Reject
outside-target drops (when a pointer position is reported), multiple files,
missing/non-regular files, non-JSON extension, non-UTF-8 and files larger
than 1 MiB. A rejected replacement clears the old actionable preview.
Paste and Preview remain available. No asset copy, automatic save or
mutation of the disk file; Undo restores the entire native Batch.
The Windows system chooser is platform-specific; other desktop hosts
use text path or drop. The viewer's v1 schema and Engine rendering path
are unchanged.

## CRP2ah · Import viewer layout into the Rust Editor

Open the saved scene at **db://assets/scenes/runtime-shared-mesh.scene**.
In the WebGL2 viewer built from this authored fixture, export JSON v1.
In the Rust Editor choose **File → Import Viewer Layout...**, paste the
JSON text, click Preview, inspect old/new XYZ values, then **Apply as
one Undo step**. Cancel does not change the scene; Save Scene remains an
explicit separate action. The importer uses the normal Editor Batch and
History, not the viewer's separate movement history.

The old packaged CRP2ag test fixture used db://assets/main.scene for its
runtime namespace. It cannot be imported into the differently located
sample just by name. CRP2ah stages the authored fixture with the correct
scene URL; runtime node UUIDs are derived through the same identity helper
used by native export. No fallback by node name or index.

The first native scope is saved scenes with an identity root and active,
DEFAULT-layer direct leaf MeshRenderer owners (one component, no prefab
link); the full owner UUID set must match exactly, with fixed Z and finite
Float32-range positions. The plan is read-only until Apply and bound to the
exact graph, URL and history generation. Play/build/Prefab Edit block
import. Undo or Redo changes all imported positions together. Invalid,
no-op and stale previews do not consume history. The next CRP2ai section adds file input; arbitrary nested/prefab/world-to-local transforms remain future work.

Local qualification used Rust 1.100.1 on Linux/x11: 318 library tests passed
(69 external/device tests ignored), including real egui pointer preview,
cancel and apply, 18 editor-flow integration tests, and 9 native scene-export integration tests passed.
Rust exported a canonical native scene table, differing from the packaged
CRP2ag fixture only in six runtime IDs. The existing WebGL2 runtime drew
all 19 presets; the viewer imported and re-exported real JSON including the
off-camera owner. The exported JSON is the native editor-flow fixture.
No hosted CI, native Windows build or physical desktop acceptance is claimed.

## CRP2ag · Import the committed layout

In **Pan và Zoom**, click **Nhập JSON** and choose a v1 layout exported by
this viewer. Import works without a selection and maps all three owners
by UUID, independently of JSON array order and frustum visibility.
The complete file is validated before any edit: exact format/version/world
space, scene UUID/name, every owner UUID/name exactly once, numeric finite
positions that fit finite Float32, and unchanged Z (the viewer edits XY).
Files over 1 MiB, malformed JSON, wrong scene, unknown/duplicate/missing
owners and unsupported Z are rejected. No runtime properties are imported.

A changed layout uses one existing movement-history entry, independent of
selection, axis locks and grid snap. Undo restores all prior positions;
Redo reapplies all imported positions. Invalid or identical files keep
the current draft and redo branch. A file read that finishes after the
committed layout changes is rejected. The real scene in Rust is not saved.

Verification: check-layout-import.mjs uses the browser's File and Blob
paths, exports snapshots to confirm round-trip equality, checks the off-
camera owner and checks one Undo/Redo, rejection, no-op and reset.
The local packaged WebGL2 viewer passed 19 fixed presets and the existing
wheel/selection/layout regression suite; the paired native Rust build and
hosted CI were not run for this change.

## CRP2af · Export the committed layout

In **Pan và Zoom**, click **Xuất JSON** beside **Khôi phục**. The browser
downloads **runtime-shared-mesh.layout.json** locally. No selection is
required. The export contains Left, Center and Right in that order,
including owners outside the frustum. It leaves the current view, draft,
selection and undo/redo branch intact. It does not edit the source scene.

The UTF-8 file contains format "cocos-rust-layout", version 1, space
"world", scene { uuid, name } and nodes [{ uuid, name, position: { x, y, z } }].
The UUIDs come from the deserialized scene. Each mesh owner is a direct
child of the identity root, so stored positions are world coordinates.
Export preserves finite numbers without display rounding. It omits the
camera, selection, gap proposal, preferences and movement history.

To verify, move Center by 1,25 on X and apply. Export while previewing
a new spacing. Center still has x = 1.25. A live drag enters the exported
state on release. Undo, redo and reset change the snapshot immediately.
The paired check covers 19 presets and 213 interactive observations.
The viewer does not yet load saved layouts.

## CRP2ae · Choose automatic or manual preview framing

Select two or more crystals and choose **Di chuyển** → **Khoảng cách**.
The **Tự căn** switch starts on in a fresh session. Click it or use Tab
and Space. Try X, **Neo trái** and a gap of 24.

| Tự căn | Effect while editing |
| --- | --- |
| On | After 200 ms without input, fit both layouts on overflow. A framed draft tracks further edits. |
| Off | Keep the current camera. Resizing preserves its center and horizontal extent. |

Switching off cancels a pending timer without moving the camera or
discarding the draft. **Căn cả hai** still fits the latest bounds on
demand. F does the same outside text fields and selectors. Turning the
switch back on schedules a check of the current draft. Escape still
restores a saved view unless manual navigation has superseded it.
Only applying a changed layout adds a movement history entry.

The viewer stores the choice in sessionStorage under cocos.frustum.autoFrame.
It survives selection changes, **Khôi phục** and reloads at the same
origin in the same tab. If storage is blocked, the switch works for
the current page and reloading returns it to the default. The preference
has no effect on the native Editor.

The CRP2ae check covered 19 presets and 202 interactive observations.
The 12 new observations cover pending cancellation, manual framing by
button and keyboard, DPR and viewport changes, re-enabling on a live
draft, camera restoration, redo and reset.

## CRP2ad · Frame the current and proposed layouts

Select all three crystals, enable **Di chuyển** and choose **Khoảng cách**.
Select X and **Neo trái**, type 24 and pause. After 200 ms the camera
fits both layouts if the current view would clip either one. The solid
crystals stay put. The mint outlines show the proposal. The numeric field
keeps focus. Try Y or another anchor while framed to update the camera.

**Căn cả hai** frames both layouts immediately. F does the same outside
text fields and selectors. Resizing refits the combined bounds. Escape or
**Hủy** cancels the draft and restores the pre-frame view. Manual pan, zoom
or preset selection takes precedence and discards that saved view. Applying
a changed gap keeps the current view and records one movement. Camera
changes alone leave both movement history stacks intact.

The fit uses both sets of world bounds, including selected owners that are
currently culled. It reserves space for the header and footer. A focused
view can be wider than the normal wheel limit. Pan preserves that scale
and the wheel can zoom back in gradually. Very large gaps can make objects
smaller than a pixel. When a side crystal would span fewer than eight
framebuffer pixels, the translated-view probe samples a clear column away
from the owners. Renderer submissions, transforms, triangle counts and
resource identity remain checked.

The CRP2ad check covered 19 presets and 190 interactive observations.
The 16 new observations exercise overflow, fixed anchors, axis locks,
DPR changes, gap 10000, camera restoration, redo preservation, explicit
framing of culled owners, confirmation and undo.

## CRP2ac · Preview spacing before applying

In **Pan và Zoom**, select Center, then Shift-click Left and Right.
Enable **Di chuyển**, switch **Dịch** to **Khoảng cách**, select X and
**Neo tâm** and enter 3,5. The blue crystals stay in place while the
dashed mint outlines show their proposed positions. The gold line and
dot mark the anchor. Try **Neo trái** or **Neo phải**. On Y the same
controls fix the bottom or top edge. The preview follows axis locks.

Press Escape or **Hủy** to clear the entry without changing the selection
or movement history. Invalid or incomplete input hides the overlay.
Changing selection, leaving Move, resetting or starting another edit
also discards the preview. Press Enter in the gap field or click
**Áp dụng** to commit one change. Repeating the same placement adds
no history entry. Undo, preview another gap and cancel to test redo.

The overlay follows camera pan, zoom and resize. If the hint reports
**vượt khung**, zoom out to see the proposed outlines. The count includes
outlines crossing a canvas edge. Picking and marquee selection still
use the current meshes. The viewer projects the translated mesh vertices
without changing transforms, materials, draw calls or the Rust scene.

The CRP2ac check covered 19 presets and 174 interactive observations.
The eight new observations and the DOM assertions between them verify
anchor positions at DPR 2, cancellation, invalid input, redo, resizing
to DPR 1, both axes and reset. Committed and proposed outline bounds
must match within 0.1 CSS pixel.

## CRP2ab · Set a custom gap

In **Pan và Zoom**, select Center and Shift-click Left and Right. Turn on
**Di chuyển** and switch **Dịch** to **Khoảng cách**. Choose X, enter 2
and select **Neo phải**. Press Enter or **Áp dụng**. Right stays at X = 7.
Center moves to −1.192 and Left moves to −9.384. Both gaps measure 2
world units. Ctrl+Z restores the entire layout and Ctrl+Y reapplies it.
Undo before comparing another anchor with the same gap.

The field accepts 0 through 10000 with a decimal comma or point. Zero
places adjacent bounds in contact. Empty, malformed and negative values
keep the previous layout and redo history. A repeated edit makes no new
history entry. The axis selector follows the current lock. Typed gaps
bypass grid snapping. Press F to frame the selection after expansion.

| Anchor | X | Y |
| --- | --- | --- |
| Start | Neo trái (minimum X) | Neo dưới (minimum Y) |
| Center | Neo tâm (group center X) | Neo tâm (group center Y) |
| End | Neo phải (maximum X) | Neo trên (maximum Y) |

The command works with two or more owners. It keeps the original order
of bounds centers with renderer index as the tie break. The new span is
the sum of the selected sizes plus one gap per adjacent pair. The anchor
is measured on the original combined bounds, even for offscreen owners.
The automatic buttons below still compute a gap inside the existing span.

The CRP2ab check covered 19 presets and 166 interactive observations.
The 12 new observations cover a pair, three owners, all three anchors,
decimal input, axis lock, touching edges, validation, history and reset.
Edits are local to the WebGL2 viewer session.

## CRP2aa · Distribute objects

In **Pan và Zoom**, select Center and enable **Di chuyển**. Enter 2
in ΔX under **Dịch** and press Enter. Shift-click Left and Right.
The last button of each axis group appears when at least three owners
are selected. Click **Chia đều khoảng cách theo X**. Center moves back
to X = 0 and each horizontal gap measures 0.808 world units.

With the three objects still on the same row, distributing on Y reports
**Thiếu chỗ**. Move Left alone to Y = −10 and Right alone to Y = 12.
Select all three again and distribute on Y. Center moves to Y = 1
and the vertical gaps measure 0.68 units.

The viewer subtracts the sum of the selected widths or heights from
the full span of their world bounds and divides the remainder by the
number of gaps. The two outer edges stay fixed. Touching edges are valid.
The order follows the original bounds centers, then renderer index.
Offscreen selections count. Press F to frame the group. The operation
respects the axis lock and bypasses grid rounding. Ctrl+Z undoes the
whole change and Ctrl+Y redoes it. A repeated command or insufficient
space leaves both stacks intact. Edits stay in the viewer session.

The CRP2aa check covered 19 presets and 154 interactive observations.
The 12 new observations cover distribution on both axes, selection,
camera stability, locks, repeated commands, insufficient space, history
and reset at DPR 2.

## CRP2z · Align objects

In **Pan và Zoom**, choose Left and Shift-click Center. Enable **Di chuyển**. Hover over a toolbar icon for its command. The X group aligns
left edges, horizontal centers or right edges. The Y group aligns top
edges, vertical centers or bottom edges. Positive Y points upward.

Try **Căn trên**. Center stays at Y = 0. The smaller Left moves up by
1.68 units so both upper edges reach Y = 6. Ctrl+Z restores the previous
layout. Ctrl+Y reapplies alignment. Shared X or Y coordinates can cause
objects to overlap. Press F to frame all selected owners.

Each command measures the original combined bounds, including culled
owners. It moves each owner only along the chosen axis. The axis lock
disables the other three commands and grid rounding is bypassed. A
successful alignment clears pending numeric input and creates one undo
step. Repeating an already satisfied command creates no step.

The CRP2z check covered 19 presets and 142 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid, 7 axis,
11 keyboard movement, 16 history, 9 numeric movement, 11 world position,
11 group center and 17 alignment). The alignment sequence starts with
different-sized owners at different heights and checks all six commands,
axis locks, repeated commands, undo, redo and reset.

## CRP2y · Group center

In **Pan và Zoom**, click Left and Shift-click Center. The gold crosshair
marks the center of their combined world-space bounds. The readout shows
X near -2.996 because the two owners have different widths. The entire
selection contributes to the bounds even if some owners are off screen.

Enable **Di chuyển** and choose **Tâm**. Set X to 1,25 and Y to -0.5.
Press Enter or **Áp dụng**. One shared translation preserves spacing and
depth. Blank or locked coordinates remain fixed. Typed targets bypass grid
rounding. Undo moves the whole selection back. Repeating the same target
leaves history unchanged. **F** frames the same combined bounds.

Changing the selection clears drafts and returns to **Dịch**. The second
option is **Vị trí** for a single owner and **Tâm** for a group. Only the
viewer session changes.

The CRP2y check covered 19 presets and 125 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid, 7 axis,
11 keyboard movement, 16 history, 9 numeric movement, 11 world position
and 11 group center). It checks marker projection, locked axes, history,
off-screen edits, focus and reset on a 480 × 760 viewport at DPR 2.

## CRP2x · World position

In **Pan và Zoom**, select one crystal. The header displays world X, Y
and Z to four decimal places at most. The readout follows drag previews,
cancellation, arrows, undo and redo, even when the owner leaves the view.
Press F to frame it again.

Enable **Di chuyển**. **Dịch** remains the default and applies offsets.
Choose **Vị trí** to set an absolute destination. For Left at X = -7,
enter -2,5 in X and leave Y empty. Press Enter or **Áp dụng**. The new
X is -2.5. Empty coordinates retain their original values at full precision.
An explicit zero moves to the origin on that axis. Depth is read-only.
Typed values follow the numeric range below and ignore grid rounding.
Locked axes remain unchanged. Both axes commit as one history step.
Resubmitting the current position leaves redo available.

Changing entry mode or pressing Esc clears pending text. Changing selection
or leaving Move resets the form to offsets. The Vị trí option applies to
one owner. CRP2y adds Tâm for absolute placement of a group.

The CRP2x check covered 19 presets and 114 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid, 7 axis,
11 keyboard movement, 16 history, 9 numeric movement and 11 world
position). The world sequence checks a nonzero starting point, mode
changes, axis locks, blank fields, explicit zero, undo and group fallback.

## CRP2w · Numeric XY offsets

In **Pan và Zoom**, select one or more owners and enable **Di chuyển**.
Enter **ΔX** of 1,25 and **ΔY** of -0.5. Press Enter or **Áp dụng**.
Every selected owner moves right by 1.25 and down by 0.5 world units,
even with a two-unit grid. Depth, relative spacing and camera stay fixed.
One Undo restores the entire group on both axes. Press F to find a group
that has moved off screen.

The fields accept signed decimals from -10000 through 10000 per axis.
Use either a dot or a comma as the decimal separator. Empty means zero.
The axis lock clears and disables the excluded field. Esc discards the
entry and restores viewer shortcuts. Changing selection, leaving Move or
resetting also discards pending input. Invalid entries focus the first
offending field and preserve both coordinates. Zero and invalid offsets
leave the redo branch intact.

The CRP2w check covered 19 presets and 103 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid, 7 axis,
11 keyboard movement, 16 history and 9 numeric movement). The numeric
sequence exercises grouped submission, input focus, grid independence,
validation, Escape, empty values, both locks, undo, redo and reset.

## CRP2v · Undo and redo movement

In **Pan và Zoom**, select a group, enable **Di chuyển**, drag and release.
Hold an arrow for several steps. Click **Hoàn tác** or press Ctrl+Z to
reverse the entire held key. Undo again to restore the pre-drag layout.
Use **Làm lại**, Ctrl+Y or Ctrl+Shift+Z to replay. On macOS use Cmd+Z
and Cmd+Shift+Z. Leave the grid selector before using shortcuts.

Each step restores all affected owners even after deselection. The current
camera, selected owners, grid and axis settings stay in place. Esc, lost
capture, a drag back to its starting point and blocked arrows leave the redo
branch intact. A new committed edit replaces that branch. The viewer retains
the latest 100 edits in memory. **Khôi phục**, mode changes and reloads
clear the history. The source scene remains unchanged.

The CRP2v check covered 19 presets and 94 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid, 7 axis,
11 keyboard movement and 16 history). The history sequence checks held
keys, snapped drag previews, commit, cancellation, redo invalidation,
deselection, camera stability and reset. The unit tests also cover the
history limit and shortcut guards.

## CRP2u · Nudge selected owners

In **Pan và Zoom**, click an owner, Shift-click a second and enable
**Di chuyển**. Press or hold an arrow key to translate both owners.
With **Lưới tắt** each event moves 0.25 world units at any zoom level.
Choose 0.5, 1 or 2 for one grid step per event. The hint shows the
active step. Click **XY**, **X** or **Y** to leave the grid selector
and choose the permitted directions. The selector keeps its native
arrow-key behavior while focused.

Nudges share the drag displacement rules. They preserve group offsets,
depth and camera position. Perpendicular arrows have no effect on a
locked axis. Shortcuts ignore modifiers, text composition and editable
controls. Pointer gestures suppress nudges from press through release
or cancellation. **F** frames the selection even after it moves outside
the view. **Khôi phục** resets the session.

The CRP2u check covered 19 presets and 78 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid, 7 axis and
11 keyboard movement). The DPR 2 sequence also checks native selector
focus, held-key input, drag cancellation and reset.

## CRP2t · Move along a single axis

Select a group in **Pan và Zoom** and enable **Di chuyển**. Choose **X**
for horizontal motion, **Y** for vertical motion or **XY** for both axes.
The X and Y keys toggle their respective constraints before a drag. Repeat
the same key to return to XY. Shortcuts ignore modifiers, key repeats and
focused selectors. The red X or green Y guide and the displacement label
are visible even with **Lưới tắt**.

Drag diagonally from a selected owner. The press-time constraint sets the
other component of the shared displacement to zero before rounding to the
chosen step. Movement perpendicular to the chosen axis requires no new
layout. The other coordinate, depth and group spacing stay unchanged.
Dragging the background still pans. Shift-drag still selects a rectangle.

Release to commit or press **Esc** to cancel. Cancellation retains the
axis and step. **F** fits the group. **Khôi phục** and switching modes
reset the controls to XY and free movement. All edits are viewer-local.

The CRP2t check covered 19 presets and 67 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move, 7 grid and 7 axis).
The DPR 2 axis sequence checks selector focus, perpendicular motion,
diagonal free X movement, Y snapping after focus, cancellation, shortcut
toggling and reset. Unit tests cover both axes at two zoom levels with
free, fractional and two-unit steps.

## CRP2s · Move a group in grid steps

In **Pan và Zoom**, select Left and Center, enable **Di chuyển** and
choose **Lưới 2**. Drag from a selected crystal. The dotted grid starts
at the grabbed point. The marker shows the snapped point and the badge
reports XY displacement in scene units. A drag of 1.6 units left and
1.6 up moves both crystals by (−2, +2). Their seven-unit spacing stays
intact even though it is not a multiple of the step.

**Lưới tắt** is the default. Choose 0.5, 1 or 2 scene units per step.
Each drag starts a fresh relative grid at the current position. Release
to commit or press **Esc** to restore the previous positions and camera.
The selected step survives cancellation, zoom and camera presets.
**Khôi phục** or switching modes returns to free movement.

The viewer converts CSS deltas to scene units using the horizontal
Camera extent at press time. It snaps each axis of the shared delta
to its nearest step. Exact half steps round away from zero on both axes.
A sample within the same cell requires no new layout. The SVG guide
tracks the same delta and adds no game draws.

The CRP2s check covered 19 presets and 60 interactive observations
(22 navigation, 14 framing, 6 rectangle, 11 move and 7 snap). The new
DPR 2 sequence checks the initial cell, negative X, positive Y, shared
spacing, a fractional step after zoom, Escape and reset. Node tests
also cover off-grid positions and both signs at half-step boundaries.

## CRP2r · Move a selection

In **Pan và Zoom**, Shift-drag across Left and Center. Click **Di chuyển**
and drag either selected crystal. Both translate on the XY plane with the
same displacement. Right stays put. Release to keep the positions for
this viewer session. **Esc** during a drag restores the last committed
positions. A wheel event, blur, resize or pointer interruption also cancels
the active move. Dragging the background pans. Shift-drag still selects.

Press **F** to frame the moved group. The camera presets preserve the
edited positions. **Khôi phục**, switching modes or reloading restores
the original scene. The viewer does not write to the sample scene or
change native Editor commands.

The axis-aligned orthographic view uses twice the horizontal half extent
divided by canvas CSS width as units per pixel. Subtract the press point,
invert Y and apply the same delta to the captured positions. All sample
owners share a parent. Z, rotation, scale, Mesh and Material remain intact.
Use the displayed camera projection and a stable layout per observed frame.
Checks compare world matrices and draw submissions against the requested
positions. Pixel checks sample unobstructed centers. Overlapping bounding
boxes can suppress those probes and SVG outlines can include hidden edges.

The CRP2r check covered 19 fixed presets and 53 interactive observations
(22 navigation, 14 framing, 6 rectangle and 11 move), plus 17 click and
7 rectangle checks. At DPR 2 the move sequence pans, zooms, moves two
owners, verifies the stationary third, cancels a second move with Escape,
focuses the committed group, cancels on blur and resets. The focus check
compares the restored camera as well as the object positions.

## CRP2q · Select with a rectangle

In **Pan và Zoom**, hold Shift before pressing the primary mouse button.
Drag in either direction. The dashed SVG box previews intersecting
crystals with gold outlines. Release to replace the selection, including
clearing it when the region is empty. Press **F** to fit the result.
Use Shift-click to adjust individual members. A plain drag still pans.
The click threshold is four CSS pixels. A zero-area drag has no effect.

**Esc**, wheel input, resize, loss of pointer capture, blur or leaving
the page cancels the preview and preserves the committed group. Input
released during a Camera refresh waits for the rendered view.

The viewer clips the rectangle to the canvas and maps CSS coordinates
to the top-left SVG viewBox. It tests the rectangle axes and each edge
normal of the projected convex hull. Edge contact counts. Empty corners
of a model's bounding box do not. The sample uses non-overlapping convex
crystals. Concave meshes and occlusion would require additional tests.
Preview reuses the cached submitted outlines and adds no game draws.

The CRP2q run covered 19 presets and 42 interactive observations (22
navigation, 14 framing and 6 with the rectangle tool), plus 17 clicks
and 7 rectangle gestures. At DPR 2 it checks preview before release,
Escape, a corner miss, reverse drag, the gap after pan and wheel zoom,
a clipped edge, group framing and reset.

## CRP2p · Select and frame a group

In **Pan và Zoom**, click Left and Shift-click Right. Both blue crystals
get a gold outline. Press **Chỉ giữa** to hide the pair, then **F** or
**Căn giữa** to fit both again. The label lists selected owners in scene
order and counts those outside the view. Shift-click a member to remove
it. A Shift-click on the background keeps the group. A plain click
replaces the group with the hit or clears it on a miss.

The selection set holds MeshRenderer references. Only visible selections
have an SVG polygon. Each fit starts from a copy of the first model's world
AABB and merges all other selected bounds, including culled models. This
keeps each model's culling box intact. The outline uses a convex hull for
these sample crystals. This interaction is confined to the developer viewer.

The CRP2p test covered 19 presets and 36 interactive observations (22
navigation and 14 framing), plus 17 click checks. It selects both shared
blue owners in reverse order, toggles Center, recovers both culled models,
then frames differently sized Left and Center at DPR 2. It checks the
projected group midpoint, visible outlines, clearance from controls and
reset state.

## CRP2o · Frame the selected crystal

In **Pan và Zoom**, pick a crystal and press **F** or click **Căn giữa**.
To try recovery from culling, pick the left crystal, press **Chỉ giữa**,
then press **F**. Selection survives the preset and the Camera returns
to the left crystal. **Khôi phục** clears selection and restores the
original fitted view. The button requires a selection. Modified shortcuts,
key repeats, text entry and the mode selector do not trigger framing.

The developer viewer uses the selected model's world bounds even when
the model is outside the Camera. It places the center at the viewport
midpoint. For this axis-aligned orthographic camera the required horizontal
half extent is the greater of the model half width and its half height
scaled by viewport width divided by the unobstructed symmetric height.
Reserve 10% padding and enforce the existing minimum half extent of 4.
The compact toolbar leaves room for the projected outline. Resize recomputes
the fit until a manual pan, wheel input, selection change or preset ends it.

The CRP2o test covered 19 presets and 29 interactive observations.
The last seven exercise recovery via keyboard, resizing to 480 × 760
at DPR 2, button framing of the larger Center model and reset. Measure
the SVG outline against the viewport midpoint and UI edges. The number
of visible neighbors depends on aspect ratio and control layout.
The Rust Scene panel retains its existing Frame action and shortcut.

## CRP2n · Pick a crystal

In **Pan và Zoom**, click a crystal to see its name and gold outline.
Click empty space to clear. Pan and zoom preserve the selected owner.
The outline disappears when the owner is culled and returns with it.
**Khôi phục** and changing mode clear selection. A movement of at least
four CSS pixels starts a drag. Returning to the starting point after a
drag, scrolling while pressed or losing pointer capture cannot pick.

The viewer maps the canvas rectangle to Camera pixels with the Y axis
flipped. Camera.screenPointToRay starts on the orthographic near plane.
geometry.intersect.rayModel tests submitted, enabled models against their
triangles, retaining the nearest hit within the remaining clip distance.
Both faces count because the sample uses CULL_NONE. Model identity
distinguishes Left and Right even though the Mesh and Material are shared.
A pointer-transparent SVG traces the projected convex hull of the selected
crystal. This outline is specific to the convex sample. It leaves materials
and the WebGL command stream unchanged.

The paired test checks eight clicks, including a clipped facet and a gap
at DPR 2, both blue owners, the Center crystal, empty space inside a
bounding box and a pick after drag and zoom. Three additional observations
have 3, 1 and 3 draws. Through CRP2n the run has 19 preset and 22 interactive frames.
Gesture tests also cover jitter, drag-return and cancellation.

## CRP2m · Zoom at the pointer

In **Pan và Zoom**, choose **Sát hai mép**, point at the blue facet near
the right edge and scroll up. That point stays under the cursor as the
opposite crystal leaves the frustum. Scroll down to reverse the zoom or
choose **Khôi phục** to fit the original view.

Map client coordinates to the canvas rectangle in CSS pixels. Normalize
both axes to [−1, 1] with positive Y up. For horizontal half extents L
and L′, translate the Camera by (L − L′) times the normalized pointer,
dividing the Y component by the Camera aspect. Use the bounded value
of L′. The projection and camera position update together, including
during pointer capture. A wheel event at the center preserves translation.
The canvas occupies the CSS viewport even when its framebuffer is larger.

The paired check adds six observations after CRP2l. At 480 × 760 CSS
pixels and DPR 2 it checks the canvas bounds, captures the same blue
pixel before, during and after a wheel round trip, and reprojects the
anchor with a tolerance of 0.01 CSS pixels per axis. The zoomed view
must submit Center and Right. Reset and restore the original viewport
to verify the fitted measurement. The new draw counts are 3, 3, 2, 3, 3, 3.

## CRP2l · Drag and wheel

In **Pan và Zoom**, drag with the primary button to move the scene under the
pointer. Wheel input changes the scale
of the next drag delta. Each CSS pixel spans twice the current horizontal
half extent divided by the canvas CSS width. The Camera moves opposite
horizontal pointer motion and follows positive screen Y in world Y.
Selecting a preset recenters the Camera. **Khôi phục** also fits the view.

The canvas captures one primary pointer. Release, cancellation, lost capture,
missing primary button, blur, visibility changes and resize end the drag.
Test these paths with wheel and drag tests under scripts/managed-game/crp-builtin.
During free pan the center crystal may be offscreen, so the viewer hides its
width and checks Camera coordinates, stationary mesh transforms, projected
center pixels where visible, AABB submissions and the empty background.

The Chromium input check continues after the eight wheel observations.
It selects Center, drags diagonally, zooms during capture, moves again,
simulates blur and checks that further motion leaves the view unchanged.
Reset must restore the original measurement. The five additional draw
counts are 1, 2, 3, 3 and 3. Input is confined to the developer viewer.

## CRP2k · Wheel zoom

In **Pan và Zoom**, scroll up or down over the canvas to zoom in or out.
**Khôi phục** fits the current viewport. Camera and object movement modes
ignore wheel input. Ctrl and Meta combinations bypass the viewer handler.
One line maps to 16 CSS pixels, one page to the canvas client height.
Multiply the horizontal half extent by exp(deltaPixels / 600) and clamp
it between 4 and 1.5 times the fitted extent. During resize a wheel view
retains its horizontal extent within the new bounds. Presets recompute
from the viewport. Input during a render updates the pending extent and
the next observation uses the latest value.

Side crystals leave the frustum below 7 − 3.6 × 0.72 = 4.408 world
units of half extent. The interactive check uses Chromium wheel input,
resizes to 480 × 760 at the close limit, checks the center crystal spans
432 ± 2 pixels, then restores the previous viewport and resets the zoom.
Expect 3, 3, 1, 1, 3, 3, 3, 3 draws across these observations.
This runs after the 19 preset frames in a separate browser profile.
The CDP input driver stays outside the demo and the production stage.

## CRP2j · Orthographic zoom

The paired test starts with five views. The Camera and all three MeshRenderer
world matrices must match their initial values. Only orthoHeight changes.
F is the fitted horizontal half extent, at least 11 world units. Divide the
requested half extent by the aspect ratio to get orthoHeight.

| View | Half extent | Draws | Triangles |
| --- | ---: | ---: | ---: |
| Toàn cảnh | F | 3 | 51 |
| Thu nhỏ | 1.5 F | 3 | 51 |
| Sát hai mép | 6.5 | 3 | 51 |
| Chỉ giữa | 4 | 1 | 17 |
| Khôi phục | F | 3 | 51 |

The center crystal spans 7.2 units on the middle scanline. Count consecutive
non-background pixels from the center to both sides, stopping before the
detached blue crystals. Compare this width with 3.6 × buffer height divided
by orthoHeight, allowing two pixels of rasterization error. Require exact
restoration of the measured span and orthoHeight in the last view.
The clipped view probes x = ±6.1 for blue. At maximum zoom x = ±3.8 must
show the clear color and only Center can submit a draw. This checks
horizontal coverage of opaque geometry under software WebGL2.

## CRP2i · Stationary shared meshes

The paired test then runs these seven Camera poses. Let L be the horizontal
half extent after fitting the viewport. The view spans [x − L, x + L].

| Pose | Camera x | Submitted owners | Draws | Triangles |
| --- | --- | --- | ---: | ---: |
| origin | 0 | Left, Center, Right | 3 | 51 |
| clip | L − 6.5 | Left, Center, Right | 3 | 51 |
| pair | L − 3.5 | Center, Right | 2 | 34 |
| right | L + 4.5 | Right | 1 | 17 |
| away | L + 13 | None | 0 | 0 |
| left | −L − 4.5 | Left | 1 | 17 |
| return | 0 | Left, Center, Right | 3 | 51 |

Check each renderer's world matrix against its starting value and verify
the Camera position after rendering. Compute framebuffer probe positions
directly from the requested view and drawing buffer width. This keeps
the oracle independent of Camera.worldToScreen. At clip, the Left origin
lies 0.5 units outside and its blue facet must still be visible 0.4 units
inside the left plane. The two single-draw poses require different
InputAssemblers even though their Mesh and Material are identical.

## CRP2h · Moving objects

The Camera returns to its starting position before the next seven frames.
Select **Sát mép** to see a fragment of
Right at the right border. Try **Ẩn cả ba** then **Quay lại**. The controls
change transforms on a separate page without editing the scene on disk.

| Mode | Position change | Submitted owners | Draws | Triangles |
| --- | --- | --- | ---: | ---: |
| home | Original | Left, Center, Right | 3 | 51 |
| edge | Right origin 0.5 units beyond right plane | Left, Center, Right | 3 | 51 |
| outside | Right origin 6 units beyond right plane | Left, Center | 2 | 34 |
| behind | Right at z = 104 | Left, Center | 2 | 34 |
| far | Right at z = −920 | Left, Center | 2 | 34 |
| empty | All outside lateral planes | None | 0 | 0 |
| back | Original | Left, Center, Right | 3 | 51 |

The paired test checks the initial and live PNGs against the Rust-staged
game before opening the developer page. Each object-mode render checks
primary command buffer submissions by InputAssembler, queue counters and
RGB at x = −7, 0, 7 and 0.4 units inside the right plane. The edge sample
must be blue only in edge mode. All samples must show the clear color in
empty mode. Draw order is immaterial here.

All nodes and renderers must stay active. Compare each owner's Mesh,
Material, model, InputAssembler, vertex and index buffers and WebGL handles
against the original references and check both handles with gl.isBuffer.
This detects replacement across sampled frames. It does not measure
temporary allocations or GPU uploads into an existing buffer.

Scope is Builtin orthographic WebGL2 under Chromium with software rendering.
The game entry, meshV2 schema and production rendering path are unchanged.
