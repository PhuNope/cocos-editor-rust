// Engine feature: customising the editor from TypeScript, like Unity's CustomEditor,
// PropertyDrawer, EditorWindow and MenuItem. Put these scripts in a folder named `editor` (or
// marked "Editor-only" in the Assets panel): they are read by the editor and never built into
// the game.
//
// The editor is written in Rust and does not run game code, so editor scripts are declarative:
// a static `layout` describes the UI (the same widgets as JSON extensions) and menu items list
// editor actions. Example:
//
//   @customEditor(Player)
//   export class PlayerEditor extends Editor {
//       static layout: InspectorLayout = {
//           header: [{ type: 'progress', value: 'prop.lives', max: '9', label: 'Lives {prop.lives}' }],
//           sections: [{ title: 'Movement', properties: ['jumpHeight', 'spawnPoint'] }],
//       };
//       @menuItem('Tools/Player/Reset Lives')
//       static resetLives: EditorAction[] = [
//           { action: 'set-property', component: 'Player', property: 'lives', value: 3 },
//       ];
//   }
//
//   @editorWindow('Level Tools')
//   export class LevelTools extends EditorWindow {
//       static layout: EditorWidget[] = [{ type: 'label', text: 'Nodes: {scene.nodes}' }];
//   }
//
//   @customPropertyDrawer(Stats)   // how a nested ISerializable type is drawn
//   export class StatsDrawer extends PropertyDrawer {
//       static layout: InspectorLayout = { sections: [{ title: 'Stats', properties: ['maxHp', 'armor'] }] };
//   }

/** One UI element of a layout (label, button, progress, property, row, group, if...). */
export interface EditorWidget {
    type: string;
    [key: string]: unknown;
}

export interface InspectorSection {
    title: string;
    properties?: string[];
    widgets?: EditorWidget[];
    collapsed?: boolean;
}

/** A custom Inspector: header / footer widgets and property sections. */
export interface InspectorLayout {
    header?: EditorWidget[];
    sections?: InspectorSection[];
    hide?: string[];
    footer?: EditorWidget[];
}

/** An editor action: log, set-property, add-property, set-node, create-node, add-component,
 *  set-store, add-store, toggle-store, post, open-panel. */
export interface EditorAction {
    action: string;
    [key: string]: unknown;
}

/** Base for custom Inspectors (Unity: Editor). */
export abstract class Editor {}

/** Base for drawers of a nested serializable type (Unity: PropertyDrawer). */
export abstract class PropertyDrawer {}

/** Base for editor windows (Unity: EditorWindow). */
export abstract class EditorWindow {}

type ClassDecorator = (target: Function) => void;
type StaticDecorator = (target: object, key: string) => void;

const noopClass: ClassDecorator = () => {};
const noopStatic: StaticDecorator = () => {};

/** The Inspector of components of `target` uses this class's static `layout`. */
export function customEditor(_target: Function | string): ClassDecorator {
    return noopClass;
}

/** Fields of the nested type `target` are drawn with this class's static `layout`. */
export function customPropertyDrawer(_target: Function | string): ClassDecorator {
    return noopClass;
}

/** A window (panel) listed in the Panel menu, built from this class's static `layout`. */
export function editorWindow(_title: string): ClassDecorator {
    return noopClass;
}

/** A menu entry (`Menu/Sub/Label`) that runs the static field's editor actions. */
export function menuItem(_path: string): StaticDecorator {
    return noopStatic;
}
