# CRP2aq · Explicit pivot spacing

Scene View Layout gains a numeric Pivot gap (world units), Gap X and Gap Y
and Start / Center / End anchors. This is pivot-to-pivot distance, not mesh
edge clearance. Selected direct-root static mesh owners sort along the chosen
axis, with NodeId tie-break; two or more. Start keeps the lowest coordinate,
End keeps the highest, Center keeps their original midpoint. Zero gap is
allowed (coincident pivots); reject negative, invalid, nonfinite or out of
Float32 range values and any proposed out-of-range position. Keep other axes,
Z, assets and unselected owners unchanged.

Preview is read-only; changing anchor or gap invalidates the old preview.
Frame, Cancel, Apply one native Batch, Undo/Redo, and Save separately reuse
CRP2ap. UI default gap 2, anchor Center; not persisted in project.

CRP2ap Editor 406 tests/ZIP/G0 passed; original Windows Game View passed,
but the new native Align Y test was not dispatched (missing exact allowlist
entry). Add only the two intended ignored tests to the strict runner and a
workflow-dispatch contract check so this cannot silently recur. Preserve
original tests; add actual saved Gap Y (End, 1.5) cold reopen and pixel/Stop
qualification. Windows Editor only; no runtime feature/schema change.
