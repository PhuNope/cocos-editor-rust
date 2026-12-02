import { _decorator, CCInteger, Color, ScriptableObject } from 'cc';
const { ccclass, property } = _decorator;

/** A data asset type. Create instances in the editor: Assets > Create > ScriptableObject. */
@ccclass('NewData')
export class NewData extends ScriptableObject {
    @property({ type: CCInteger, min: 0, tooltip: 'Example number' })
    amount = 10;

    @property
    label = 'Hello';

    @property
    tint: Color = new Color(255, 255, 255, 255);
}
