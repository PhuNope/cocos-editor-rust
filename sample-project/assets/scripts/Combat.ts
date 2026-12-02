import { _decorator, Component, CCInteger, ISerializable } from 'cc';
import { EDITOR } from 'cc/env';

const { ccclass, property } = _decorator;

/** Anything that can be hit. `node.getComponent<IDamageable>()` works after build. */
export interface IDamageable {
    takeDamage(amount: number): void;
}

/** A plain data class: implementing ISerializable makes the editor show and save it inline. */
@ccclass('Stats')
export class Stats implements ISerializable {
    @property({ type: CCInteger, min: 1 })
    maxHp = 100;

    @property({ min: 0, max: 50, slide: true })
    armor = 2;

    @property
    canBlock = false;
}

@ccclass('Health')
export class Health extends Component implements IDamageable {
    @property({ type: Stats })
    stats: Stats = new Stats();

    @property([Stats])
    phases: Stats[] = [];

    private hp = 0;

    start() {
        this.hp = this.stats.maxHp;
        if (EDITOR) {
            // Editor-only: removed from builds and previews.
            console.log('[editor] Health ready on', this.node.name);
        }
        // #if DEBUG
        console.log('debug build: hp =', this.hp);
        // #endif
    }

    takeDamage(amount: number) {
        this.hp = Math.max(0, this.hp - Math.max(0, amount - this.stats.armor));
    }
}

@ccclass('Hitter')
export class Hitter extends Component {
    hit() {
        // Interface lookup: rewritten at build time to getComponentByInterface(this.node, "IDamageable").
        const target = this.node.getComponent<IDamageable>();
        target?.takeDamage(10);
        // Class lookup: rewritten to getComponent(Health).
        const health = this.getComponent<Health>();
        return health;
    }
}
