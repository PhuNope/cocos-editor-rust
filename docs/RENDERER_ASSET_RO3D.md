# RO3d · Reusable Renderer Asset
- Camera Inspector selects a project `.renderer` asset by Assets UUID, or leaves
  the slot empty to use the Camera's inline list. A selected asset replaces the
  list for Play; the inline draft stays editable and clearing the slot restores it.
- Save an inline list as an independent asset from Camera Inspector; inspect or
  edit a Renderer Asset in Assets. Preserve feature order, enable flags and
  individual Material/Pass choices.
- Read the selected asset once on the Camera Play worker, through bounded
  plain-file project resolution. A missing/invalid asset is an error, never a
  fallback. Flatten into the existing V2 stack in the private build snapshot;
  leave the authored scene and assets untouched. Managed Camera stays single-camera.
- Verify equivalent inline/asset native packets; independent Material passes,
  selection undo/redo, missing/duplicate/hidden files, strict JSON, source
  immutability, and unchanged inline scenes. Paired Windows/Linux Play is a
  separate qualification gate.

## Try it
1. Open `sample-project/assets/scenes/runtime-renderer-asset.scene`.
2. Select **Main Camera**. **Renderer Asset** points to `mixed-material.renderer`.
3. Open the asset, reorder/duplicate/toggle a feature, customize its properties,
   then **Apply Renderer Asset**. Assignment and explicit edits support Undo.
4. To author from a scene, use **Save inline stack as Renderer Asset** and select
   the copy in the Camera. The original stack stays intact.
5. With a configured Engine and Chromium, use **Play Camera V2**. A malformed or
   missing asset stops Play rather than falling back. Clearing the picker uses
   the inline stack. Reassign after moving/renaming a URL-derived asset.

This version is for the managed Sprite Stack Camera only. It does not add
multi-camera, extra pipeline injection points or support in other build targets.
