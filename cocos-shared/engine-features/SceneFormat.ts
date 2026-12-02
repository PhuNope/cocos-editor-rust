/**
 * Shape of a scene saved by the Rust editor (`.scene`, JSON), for a loader in the engine.
 * Values in `props` are tagged like data assets: { t: kind, v: value } (see ScriptableObject.ts).
 */
export interface EditorScene {
    name: string;
    root: number;
    nodes: Record<string, EditorNode>;
}

export interface EditorNode {
    id: number;
    name: string;
    active: boolean;
    parent: number | null;
    children: number[];
    position: { x: number; y: number; z: number };
    /** Euler angles in degrees. */
    rotation: { x: number; y: number; z: number };
    scale: { x: number; y: number; z: number };
    layer: number;
    components: EditorComponent[];
}

export interface EditorComponent {
    id: number;
    /** The ccclass name, e.g. `cc.Sprite` or `Player`. */
    type_id: string;
    enabled: boolean;
    props: Record<string, { t: string; v?: any }>;
}
