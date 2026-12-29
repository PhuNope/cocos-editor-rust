# GD5c · Array, nested record and curve/gradient Inspector
Windows Editor only. Retain existing Value wire representation and custom schema drawer system; no new runtime animation semantics. Explicit detached draft for component and ScriptableObject arrays/objects, from filtered/multi Inspector and normal component field. Cancel no mutation; checked Apply one history transaction, rechecks selection/stage/history/raw file and schema. Mixed complex requires explicit replacement consent; reject if unrecognized managed fields would be overwritten. Unknown untouched nested fields and legacy data preserved.
- Array drawer supports typed Add, Remove, Duplicate, Up/Down, defaults from element schema (including serializable records), nested schema-drawn fields and asset/node refs, size/depth limit. Unknown record fields remain opaque. Hidden/read-only fields and conditions are honored; validation recursively checks only changed values, not arbitrary coercion. Normal Scriptable and component inline edits use same validation.
- Color editor uses exact RGBA8 and HEX input. Opt-in drawer ui: "curve" for Vec2 array (strict ordered t=0..1, finite y, piecewise linear graph); ui: "gradient" for serializable object array with position(Float 0..1), color(Color) fields and ordered stops; exact stored Value representation, linear preview only, no native runtime conversion. Existing custom drawers retain precedence.
- Tests recursive typed edits/unknown data, Cancel/stale/Undo, mixed replacement guard, reference validation, normalized curve/gradient sample and controls, actual egui draft Apply/Cancel; GD5b compile semicolon fix and GD5a settled collapse retest. Windows ZIP/G0/paired runtime.

## Schema declarations (JSON extension component property examples)

    {"name":"response","kind":"array","element_kind":"vec2","ui":"curve"}
    {"name":"ramp","kind":"array","element_kind":"object","object_type":"MyGame.GradientStop","ui":"gradient"}

Register MyGame.GradientStop as a serializable record with editable float position and color color fields. The editor stores Value::Array/Value::Object exactly as with other properties. The previews are editor-only linear interpolation of those authored values; they do not introduce a native Cocos AnimationCurve or Gradient serializer.

## Windows qualification correction
Initial GD5c ZIP and G0 reproduced two existing real egui UI tests timing out on epaint RwLock: ColorDrawer invoked Response::has_focus inside Context::data_mut, recursively acquiring Context. Evaluate the input/focus state before acquiring the data write lock; add focused and unfocused idle color frames with exact unpremultiplied RGBA checks. Retain both original palette/prefab tests and all previous phase assertions.
