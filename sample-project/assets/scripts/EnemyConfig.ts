import { _decorator, CCInteger, Color, SpriteFrame, ScriptableObject } from 'cc';
const { ccclass, property } = _decorator;

export enum Behaviour { Patrol, Chase, Guard = 5 }

/** Shared stats for one kind of enemy: edit once, every enemy using it follows. */
@ccclass('EnemyConfig')
export class EnemyConfig extends ScriptableObject {
    @property({ type: CCInteger, min: 1, max: 1000, tooltip: 'Health at spawn' })
    maxHp = 100;

    @property({ min: 0, max: 600, slide: true, unit: 'px/s' })
    speed = 120;

    @property({ type: Behaviour })
    behaviour = Behaviour.Patrol;

    @property
    tint: Color = new Color(224, 108, 76, 255);

    @property(SpriteFrame)
    sprite: SpriteFrame | null = null;

    @property([CCInteger])
    dropTable: number[] = [10, 25, 50];
}
