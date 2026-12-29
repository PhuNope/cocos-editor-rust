// GD3d contract, synchronized to Engine. Only the explicit Button adapters
// are admissible; no arbitrary property/method lookup or implicit coercion.
export const SIGNAL_ACTIONS = [
    'cc.Label.SetText.v1', 'cc.Label.SetFontSize.v1', 'cc.Sprite.SetGrayscale.v1',
    'cc.Sprite.SetEnabled.v1', 'cc.Button.SetInteractable.v1',
] as const;
export type SignalAction = typeof SIGNAL_ACTIONS[number];
export type SignalArgument = string | number | boolean;

export interface SerializedSignalRecord<T> {
    id: string;
    enabled: boolean;
    action: string;
    target: T | null;
    textValue: string;
    numberValue: number;
    boolValue: boolean;
}

function utf8Size(text: string): number {
    let bytes = 0;
    for (const char of text) {
        const point = char.codePointAt(0)!;
        bytes += point <= 0x7f ? 1 : point <= 0x7ff ? 2 : point <= 0xffff ? 3 : 4;
        if (bytes > 4096) break;
    }
    return bytes;
}
export function signalArgument(record: SerializedSignalRecord<unknown>): SignalArgument | undefined {
    switch (record.action) {
    case 'cc.Label.SetText.v1':
        return typeof record.textValue === 'string' && utf8Size(record.textValue) <= 4096
            ? record.textValue : undefined;
    case 'cc.Label.SetFontSize.v1':
        return typeof record.numberValue === 'number' && Number.isFinite(record.numberValue)
            && record.numberValue >= 1 && record.numberValue <= 512 ? record.numberValue : undefined;
    case 'cc.Sprite.SetGrayscale.v1':
    case 'cc.Sprite.SetEnabled.v1':
    case 'cc.Button.SetInteractable.v1':
        return typeof record.boolValue === 'boolean' ? record.boolValue : undefined;
    default: return undefined;
    }
}

// Fixed-size ordered snapshot. An invalid row never invokes a target, and an
// adapter failure cannot prevent subsequent listeners from being considered.
export function dispatchSerializedSignals<T>(
    records: readonly SerializedSignalRecord<T>[],
    invoke: (action: SignalAction, target: T, argument: SignalArgument) => boolean,
    diagnostic: (message: string) => void,
): void {
    if (!Array.isArray(records) || records.length > 64) {
        diagnostic('Invalid serialized signal list'); return;
    }
    const snapshot = records.map((record) => record && ({
        id: record.id, enabled: record.enabled, action: record.action, target: record.target,
        textValue: record.textValue, numberValue: record.numberValue, boolValue: record.boolValue,
    }));
    const seen = new Set<string>();
    for (const row of snapshot) {
        if (!row || typeof row.id !== 'string' || !/^[A-Za-z0-9_-]{1,80}$/.test(row.id) || seen.has(row.id)) {
            diagnostic('Invalid or duplicate signal identity'); continue;
        }
        seen.add(row.id);
        if (row.enabled === false) continue;
        const argument = signalArgument(row);
        if (row.enabled !== true || argument === undefined || row.target == null) {
            diagnostic('Invalid enabled signal: ' + row.id); continue;
        }
        try {
            if (!invoke(row.action as SignalAction, row.target, argument)) diagnostic('Unresolved signal target: ' + row.id);
        } catch {
            diagnostic('Signal listener failed: ' + row.id);
        }
    }
}
