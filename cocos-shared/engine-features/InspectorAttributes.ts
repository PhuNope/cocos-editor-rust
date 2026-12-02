// Engine feature: Inspector attributes for fields, like Unity's [Header], [Space],
// [HideInInspector], [TextArea]. They do nothing at run time; the editor reads them from the
// script source and lays out the Inspector accordingly.
//
//   @header('Movement') @property speed = 3;
//   @property @space(12) jumpHeight = 2;
//   @property @hideInInspector cachedValue = 0;
//   @property @readOnly spawnCount = 0;
//   @property @textArea description = '';

type FieldDecorator = (target: object, key: string) => void;

const noop: FieldDecorator = () => {};

/** A bold title above the field. */
export function header(_title: string): FieldDecorator {
    return noop;
}

/** Empty space above the field (pixels, default 8). */
export function space(_pixels = 8): FieldDecorator {
    return noop;
}

/** Saved with the node but not shown in the Inspector. */
export function hideInInspector(_target: object, _key: string): void {}

/** Shown but not editable in the Inspector. */
export function readOnly(_target: object, _key: string): void {}

/** Multi-line text box for a string field. */
export function textArea(_target: object, _key: string): void {}
