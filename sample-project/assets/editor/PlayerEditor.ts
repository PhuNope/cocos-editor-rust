// Editor-only (this folder is named `editor`): customises the editor, never built into the game.
import { Editor, EditorAction, EditorWidget, EditorWindow, InspectorLayout, PropertyDrawer, customEditor, customPropertyDrawer, editorWindow, menuItem } from 'cc';
import { Player } from '../scripts/Player';
import { Stats } from '../scripts/Combat';

/** Custom Inspector for Player (Unity: [CustomEditor(typeof(Player))]). */
@customEditor(Player)
export class PlayerEditor extends Editor {
    static layout: InspectorLayout = {
        header: [
            { type: 'progress', value: 'prop.lives', max: '9', label: 'Lives {prop.lives} / 9', color: '#4CAF50' },
            { type: 'row', children: [
                { type: 'button', label: 'Full lives', message: 'script-menu:Tools/Player/Full Lives' },
            ] },
        ],
        sections: [
            { title: 'Player', properties: ['playerName', 'lives'] },
            { title: 'Movement', properties: ['jumpHeight', 'spawnPoint'] },
            { title: 'Links', properties: ['camera', 'firstEnemy'], collapsed: true },
        ],
    };

    /** Unity: [MenuItem("Tools/Player/Full Lives")] */
    @menuItem('Tools/Player/Full Lives')
    static fullLives: EditorAction[] = [
        { action: 'set-property', component: 'Player', property: 'lives', value: 9 },
        { action: 'log', level: 'info', text: 'Lives refilled on {selection.count} node(s)' },
    ];
}

/** How every Stats field is drawn (Unity: [CustomPropertyDrawer(typeof(Stats))]). */
@customPropertyDrawer(Stats)
export class StatsDrawer extends PropertyDrawer {
    static layout: InspectorLayout = {
        sections: [
            { title: 'Defence', properties: ['maxHp', 'armor'] },
        ],
    };
}

/** A tool window listed in the Panel menu (Unity: EditorWindow). */
@editorWindow('Scene Stats')
export class SceneStatsWindow extends EditorWindow {
    static layout: EditorWidget[] = [
        { type: 'label', text: 'Scene {scene.name}', strong: true },
        { type: 'label', text: '{scene.nodes} nodes, {selection.count} selected ({selection.name})' },
        { type: 'button', label: 'Refill selected players', message: 'script-menu:Tools/Player/Full Lives' },
    ];
}
