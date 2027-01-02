# BF6 — Saved Engine Features policy and Build Player

Addressables → Settings / Engine Features → Saved stripping policy (BF6).
Enable the versioned policy on the selected package profile. The default
legacy project-clipped AB8 path remains unchanged until explicitly enabled.
Pick **Full Engine** (managed WebGL2 baseline), **Project Clipped** or
**Bundle Lazy**. Profile-level Auto/Include/Strip/Force Boot applies to
the logical bundles; a bundle can inherit, or explicitly override it
(including Auto). Physical packing is independent of executable placement.
Mandatory host units and unsupported features have disabled controls
with capability reasons. Generated shared bundles inherit the profile.

- Save/Discard uses the existing atomic Addressables settings revision.
  Selected preset/profile/mode and source fingerprints are checked.
- Analyze calculates actual FC1/BF1 demand and the BF2 source DAG, merges
  the inherited policy, propagates dependent bundle requirements and boot
  demands. Strip of required, preserved or full-baseline features conflicts;
  Unknown or unsupported scope blocks Build rather than falling back.
  Per-bundle Strip does not remove a shared feature required by another
  bundle from the installed application. Source size is advisory until
  actual compilation. Profile Strip may remove an otherwise undemanded
  conservative optional unit. Full managed baseline and Project Clipped
  keep selected features resident; Bundle Lazy keeps only boot/forced
  feature closure resident.
- Normal Build Player and Update Previous use the exact same saved
  policy, not a separate Build override. Existing FC2/FC4 staging remains
  needed to capture verified managed resources; the final executable is
  the freshly compiled BF3 policy output, with BF4 verified ESM loader
  and BF5 binding. The old monolithic executable is not published.
  Existing AB5 controlled publication preserves previous output on
  stale settings, failure or cancellation. Build Content performs saved
  policy preflight without claiming executable qualification.
- Packed Preview serves precisely the verified Build Player. Boot loads
  only the selected resident compiled closure; ResourcePackage bundle
  admission handles later loads. Actual reports record saved policy hash,
  revision, compiler ABI, admission and binding pins, boot/total engine
  bytes and request counts. AB7 budgets apply to the final packed player.
- Native/device, arbitrary gameplay-script runtime and remote executable
  content remain unqualified. The legacy signed archive update API is
  intentionally absent from BF6 players until BF7 installed-ABI policy;
  no hidden executable fallback. BF8 covers production qualification.

Example profile setting:
```json
"engineFeatures": {
  "version": 1,
  "baseline": "bundle-lazy",
  "overrides": [],
  "bundles": [
    {"bundleId":"levels","overrides":[{"feature":"tween","mode":"force-boot"}]},
    {"bundleId":"ui","overrides":[{"feature":"graphics","mode":"include"}]}
  ]
}
```
A BF6 report is a scoped local player candidate. No native or production
certification is implied by the saved setting or compile.
