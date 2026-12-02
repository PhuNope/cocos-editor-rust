import { _decorator, Component, Node, CCInteger, Vec3, UITransform } from 'cc';
import { EnemyConfig } from './EnemyConfig';
const { ccclass, property, requireComponent, disallowMultiple } = _decorator;

/** A component written in TypeScript: the editor reads its @property fields. */
@ccclass('Player')
@requireComponent(UITransform)
@disallowMultiple
export class Player extends Component {
    @property({ type: CCInteger, min: 0, max: 9, tooltip: 'Lives left' })
    lives = 3;

    @property({ range: [0, 20, 0.5], slide: true })
    jumpHeight = 6;

    @property
    playerName = 'Hero';

    @property
    spawnPoint = new Vec3(0, -200, 0);

    @property(Node)
    camera: Node | null = null;

    @property({ type: EnemyConfig, tooltip: 'Enemy stats this player fights first' })
    firstEnemy: EnemyConfig | null = null;

    update(dt: number) {
        // Game logic stays in TypeScript and runs in the engine.
    }
}
