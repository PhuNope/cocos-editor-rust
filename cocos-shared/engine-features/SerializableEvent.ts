// EV1: standalone typed event core; data never names a JavaScript property or
// invokes a method during validation. The trusted callable registry lives in CallableRegistry.
export type SerializableEventTuple = readonly [] | readonly [unknown] | readonly [unknown, unknown]
    | readonly [unknown, unknown, unknown] | readonly [unknown, unknown, unknown, unknown];
export type SerializableEventScalar = boolean | number | string;
export type SerializableEventScalarType = 'boolean' | 'number' | 'string';
export interface SerializableEventParameter {
    readonly id: string;
    readonly type: SerializableEventScalarType;
}
export interface SerializableEventDeclaration {
    readonly version: 1;
    readonly eventId: string;
    readonly parameters: readonly SerializableEventParameter[];
}
export interface SerializableEventMethod {
    readonly id: string;
    readonly declaringTypeId: string;
    readonly signatureId: string;
    readonly parameters: readonly SerializableEventParameter[];
}
export interface SerializableEventTarget {
    readonly kind: 'component' | 'scriptable' | 'static';
    readonly id: string;
}
export type SerializableEventArgument = { readonly parameterId: string; readonly source: 'event'; readonly eventParameterId: string }
    | { readonly parameterId: string; readonly source: 'constant'; readonly value: SerializableEventScalar }
    | { readonly parameterId: string; readonly source: 'converted'; readonly eventParameterId: string; readonly converterId: string };
export interface SerializableEventBinding {
    readonly listenerId: string;
    readonly enabled: boolean;
    readonly target: SerializableEventTarget;
    readonly method: SerializableEventMethod;
    readonly arguments: readonly SerializableEventArgument[];
}
export interface SerializableEventDocument {
    readonly declaration: SerializableEventDeclaration;
    readonly bindings: readonly SerializableEventBinding[];
}
export interface SerializableEventSubscription {
    readonly active: boolean;
    dispose(): void;
}
export interface SerializableEventDiagnostic {
    readonly kind: 'arguments' | 'unresolved' | 'listener-failed' | 'depth';
    readonly id: string;
}
// Only a host-generated trusted registry may resolve these opaque IDs. Its
// type checks, exact instance lookup and lifetime invalidation are EV2.
export type SerializableEventResolver = (target: SerializableEventTarget, method: SerializableEventMethod) =>
    ((...args: SerializableEventScalar[]) => void) | undefined;

export type SerializableEventConversionResolver = (id: string, from: SerializableEventScalarType, to: SerializableEventScalarType) =>
    ((value: SerializableEventScalar) => SerializableEventScalar) | undefined;
const MAX_ROWS = 64;
const MAX_SUBSCRIPTIONS = 256;
const MAX_DEPTH = 32;
const MAX_DIAGNOSTICS = 16;
function fail(message: string): never { throw new Error('SerializableEvent: ' + message); }
function exact(input: unknown, keys: readonly string[]): Record<string, unknown> {
    if (input === null || typeof input !== 'object' || Array.isArray(input)) fail('expected data object');
    const proto = Object.getPrototypeOf(input);
    if (proto !== null && proto !== Object.prototype) fail('expected plain data object');
    const names = Reflect.ownKeys(input);
    if (names.length !== keys.length || keys.some(key => names.indexOf(key) < 0)) fail('unexpected data fields');
    const result: Record<string, unknown> = Object.create(null);
    for (const name of keys) {
        const property = Object.getOwnPropertyDescriptor(input, name);
        if (!property || !('value' in property)) fail('expected data field');
        result[name] = property.value;
    }
    return result;
}
function list(input: unknown, max: number): readonly unknown[] {
    if (!Array.isArray(input) || input.length > max) fail('invalid list length');
    // Reject sparse/accessor arrays and extra own properties, not just JSON input.
    if (Reflect.ownKeys(input).length !== input.length + 1) fail('invalid list shape');
    const result: unknown[] = [];
    for (let i = 0; i < input.length; i++) {
        const descriptor = Object.getOwnPropertyDescriptor(input, String(i));
        if (!descriptor || !('value' in descriptor)) fail('invalid list element');
        result.push(descriptor.value);
    }
    return result;
}
function id(input: unknown): string {
    if (typeof input !== 'string' || !/^[A-Za-z0-9_.:@/-]{1,128}$/.test(input)) fail('invalid stable identity');
    return input;
}
function unique<T>(values: readonly T[], key: (value: T) => string): readonly T[] {
    const ids = new Set<string>();
    for (const value of values) {
        const k = key(value);
        if (ids.has(k)) fail('duplicate stable identity');
        ids.add(k);
    }
    return values;
}
function scalarType(input: unknown): SerializableEventScalarType {
    if (input !== 'boolean' && input !== 'number' && input !== 'string') fail('unsupported scalar type');
    return input;
}
function validString(input: string): boolean {
    let bytes = 0;
    for (const char of input) {
        const point = char.codePointAt(0)!;
        if (point >= 0xd800 && point <= 0xdfff) return false;
        bytes += point <= 0x7f ? 1 : point <= 0x7ff ? 2 : point <= 0xffff ? 3 : 4;
        if (bytes > 4096) return false;
    }
    return true;
}
export function acceptsEventScalar(type: SerializableEventScalarType, input: unknown): input is SerializableEventScalar {
    switch (type) {
    case 'boolean': return typeof input === 'boolean';
    case 'number': return typeof input === 'number' && Number.isFinite(input);
    case 'string': return typeof input === 'string' && validString(input);
    }
}
function parameters(input: unknown): readonly SerializableEventParameter[] {
    return Object.freeze(unique(list(input, 4).map(v => {
        const p = exact(v, ['id', 'type']);
        return Object.freeze({ id: id(p.id), type: scalarType(p.type) });
    }), p => p.id));
}
function declaration(input: unknown): SerializableEventDeclaration {
    const d = exact(input, ['version', 'eventId', 'parameters']);
    if (d.version !== 1) fail('unsupported version');
    return Object.freeze({ version: 1, eventId: id(d.eventId), parameters: parameters(d.parameters) });
}
export function validateEventMethod(input: unknown): SerializableEventMethod {
    const m = exact(input, ['id', 'declaringTypeId', 'signatureId', 'parameters']);
    return Object.freeze({
        id: id(m.id), declaringTypeId: id(m.declaringTypeId), signatureId: id(m.signatureId),
        parameters: parameters(m.parameters),
    });
}
function target(input: unknown, m: SerializableEventMethod): SerializableEventTarget {
    const t = exact(input, ['kind', 'id']);
    if (t.kind !== 'component' && t.kind !== 'scriptable' && t.kind !== 'static') fail('invalid target kind');
    const targetId = id(t.id);
    if (t.kind === 'static' && targetId !== m.declaringTypeId) fail('static target type mismatch');
    return Object.freeze({ kind: t.kind, id: targetId });
}
function binding(input: unknown, event: SerializableEventDeclaration): SerializableEventBinding {
    const b = exact(input, ['listenerId', 'enabled', 'target', 'method', 'arguments']);
    if (typeof b.enabled !== 'boolean') fail('invalid enabled state');
    const m = validateEventMethod(b.method);
    const args = list(b.arguments, 4);
    if (args.length !== m.parameters.length) fail('argument count mismatch');
    const checked = unique(args.map(raw => {
        // Read the discriminator from a data descriptor (no getter execution).
        const source = raw && typeof raw === 'object' ? Object.getOwnPropertyDescriptor(raw, 'source') : undefined;
        const s = source && 'value' in source ? source.value : undefined;
        if (s === 'event') {
            const a = exact(raw, ['parameterId', 'source', 'eventParameterId']);
            const parameterId = id(a.parameterId);
            const eventParameterId = id(a.eventParameterId);
            const from = event.parameters.find(p => p.id === eventParameterId);
            const to = m.parameters.find(p => p.id === parameterId);
            if (!from || !to || from.type !== to.type) fail('dynamic source type or identity mismatch');
            return Object.freeze({ parameterId, source: 'event' as const, eventParameterId });
        }
        if (s === 'converted') {
            const a = exact(raw, ['parameterId', 'source', 'eventParameterId', 'converterId']);
            const parameterId = id(a.parameterId), eventParameterId = id(a.eventParameterId), converterId = id(a.converterId);
            if (!event.parameters.some(p => p.id === eventParameterId) || !m.parameters.some(p => p.id === parameterId)) fail('converted source identity mismatch');
            return Object.freeze({ parameterId, source: 'converted' as const, eventParameterId, converterId });
        }
        if (s === 'constant') {
            const a = exact(raw, ['parameterId', 'source', 'value']);
            const parameterId = id(a.parameterId);
            const to = m.parameters.find(p => p.id === parameterId);
            if (!to || !acceptsEventScalar(to.type, a.value)) fail('constant type mismatch');
            return Object.freeze({ parameterId, source: 'constant' as const, value: a.value });
        }
        return fail('unknown argument source');
    }), a => a.parameterId);
    // Canonical method parameter order, independent of stored row ordering.
    const ordered = m.parameters.map(p => checked.find(a => a.parameterId === p.id)!);
    return Object.freeze({ listenerId: id(b.listenerId), enabled: b.enabled, method: m,
        target: target(b.target, m), arguments: Object.freeze(ordered) });
}

export function validateEventDocument(input: unknown): SerializableEventDocument {
    const d = exact(input, ['declaration', 'bindings']);
    const event = declaration(d.declaration);
    const bindings = unique(list(d.bindings, MAX_ROWS).map(row => binding(row, event)), row => row.listenerId);
    return Object.freeze({ declaration: event, bindings: Object.freeze(bindings) });
}
type Listener<TArgs extends SerializableEventTuple> = (...args: [...TArgs]) => void;
interface Entry<TArgs extends SerializableEventTuple> {
    listener: Listener<TArgs>;
    once: boolean;
    active: boolean;
    consumed: boolean;
}

type ProfileOutcome = 'called' | 'disabled' | 'unresolved' | 'failed' | 'arguments' | 'depth';
export interface EventProfileRow {
    readonly eventId: string;
    readonly listenerId: string;
    readonly called: number;
    readonly disabled: number;
    readonly unresolved: number;
    readonly failed: number;
    readonly arguments: number;
    readonly depth: number;
    readonly totalMs: number;
    readonly maxMs: number;
}
export interface EventProfileSnapshot {
    readonly version: 1;
    readonly dropped: number;
    readonly rows: readonly EventProfileRow[];
}
type Mutable<T> = { -readonly [P in keyof T]: T[P] };
interface ProfileCapture { rows: Map<string, Mutable<EventProfileRow>>; dropped: number; }
let profile: ProfileCapture | undefined;
const PROFILE_LIMIT = 256;
const profileClock = (): number => typeof performance !== 'undefined' ? performance.now() : Date.now();
/** Trusted, explicit debug API; no payloads, target objects or callbacks retained. */
export function startEventProfile(): void { profile = {rows: new Map(), dropped: 0}; }
export function eventProfileSnapshot(): EventProfileSnapshot | undefined {
    return profile && {version: 1, dropped: profile.dropped, rows: Array.from(profile.rows.values(), row => ({...row}))};
}
export function stopEventProfile(): EventProfileSnapshot | undefined {
    const result = eventProfileSnapshot();
    profile = undefined;
    return result;
}
function observe(capture: ProfileCapture | undefined, eventId: string, listenerId: string, outcome: ProfileOutcome, started: number): void {
    if (!capture || capture !== profile) return;
    const key = eventId + '|' + listenerId;
    let row = capture.rows.get(key);
    if (!row) {
        if (capture.rows.size >= PROFILE_LIMIT) { capture.dropped = Math.min(Number.MAX_SAFE_INTEGER, capture.dropped + 1); return; }
        row = {eventId, listenerId, called: 0, disabled: 0, unresolved: 0, failed: 0, arguments: 0, depth: 0, totalMs: 0, maxMs: 0};
        capture.rows.set(key, row);
    }
    row[outcome] = Math.min(Number.MAX_SAFE_INTEGER, row[outcome] + 1);
    const elapsed = Math.max(0, profileClock() - started);
    row.totalMs = Math.min(Number.MAX_SAFE_INTEGER, row.totalMs + elapsed);
    row.maxMs = Math.max(row.maxMs, elapsed);
}
type PreparedArgument = (args: readonly unknown[]) => SerializableEventScalar;
interface PreparedBinding { readonly row: SerializableEventBinding; readonly readers: readonly PreparedArgument[]; }

export class SerializableEvent<TArgs extends SerializableEventTuple = []> {
    private document?: SerializableEventDocument;
    private resolver?: SerializableEventResolver;
    private prepared: readonly PreparedBinding[] = [];
    private runtimeSnapshot?: readonly Entry<TArgs>[];
    private readonly entries = new Set<Entry<TArgs>>();
    private depth = 0;
    private reported = 0;
    private reporting = false;
    private disposed = false;
    public enabled = true;

    constructor(private readonly diagnostic: (notice: SerializableEventDiagnostic) => void = () => {}, private readonly ownerLive: () => boolean = () => true) {}

    /** Explicit detached data replace; validation failure never mutates state. */
    public configure(input: unknown, resolver: SerializableEventResolver, conversions?: SerializableEventConversionResolver): void {
        if (this.disposed) fail('event is disposed');
        if (typeof resolver !== 'function') fail('missing trusted resolver');
        const next = validateEventDocument(input);
        const prepared = next.bindings.map(row => ({
            row,
            readers: row.arguments.map((arg): PreparedArgument => {
                if (arg.source === 'constant') return () => arg.value;
                const index = next.declaration.parameters.findIndex(p => p.id === arg.eventParameterId);
                if (arg.source === 'event') return args => args[index] as SerializableEventScalar;
                const from = next.declaration.parameters[index].type;
                const to = row.method.parameters.find(p => p.id === arg.parameterId)!.type;
                const convert = conversions?.(arg.converterId, from, to);
                if (typeof convert !== 'function') fail('missing or incompatible converter');
                return args => {
                    const result = convert(args[index] as SerializableEventScalar);
                    if (!acceptsEventScalar(to, result)) fail('converter returned incompatible scalar');
                    return result;
                };
            }),
        }));
        this.document = next;
        this.resolver = resolver;
        this.prepared = prepared;
    }

    /** Runtime subscriptions never enter the serialized document. */
    public get persistentDocument(): SerializableEventDocument | undefined { return this.document; }

    public subscribe(listener: Listener<TArgs>): SerializableEventSubscription { return this.add(listener, false); }
    public once(listener: Listener<TArgs>): SerializableEventSubscription { return this.add(listener, true); }
    private add(listener: Listener<TArgs>, once: boolean): SerializableEventSubscription {
        if (this.disposed || typeof listener !== 'function') fail('cannot subscribe');
        if (this.entries.size >= MAX_SUBSCRIPTIONS) fail('runtime subscription budget exceeded');
        const entry: Entry<TArgs> = { listener, once, active: true, consumed: false };
        this.entries.add(entry);
        this.runtimeSnapshot = undefined;
        return { get active() { return entry.active; }, dispose: () => this.remove(entry) };
    }
    private remove(entry: Entry<TArgs>): void { entry.active = false; this.entries.delete(entry); this.runtimeSnapshot = undefined; }
    /** Remove every registration of this function; duplicates are otherwise distinct. */
    public unsubscribe(listener: Listener<TArgs>): void {
        for (const entry of this.entries) if (entry.listener === listener) this.remove(entry);
    }
    private report(kind: SerializableEventDiagnostic['kind'], opaqueId: string): void {
        if (this.reporting || this.reported >= MAX_DIAGNOSTICS) return;
        this.reported++;
        this.reporting = true;
        try { this.diagnostic({ kind, id: opaqueId }); } catch { /* diagnostic cannot break dispatch */ }
        finally { this.reporting = false; }
    }
    private ownerAlive(): boolean {
        if (this.disposed) return false;
        if (!this.ownerLive()) { this.dispose(); return false; }
        return true;
    }
    public invoke(...args: [...TArgs]): void {
        if (!this.ownerAlive() || !this.enabled) return;
        const capture = profile;
        const eventId = this.document?.declaration.eventId ?? '$runtime';
        if (this.depth >= MAX_DEPTH) {
            observe(capture, eventId, '$event', 'depth', capture ? profileClock() : 0);
            this.report('depth', this.document?.declaration.eventId ?? 'runtime'); return;
        }
        if (this.depth === 0) this.reported = 0;
        const doc = this.document;
        const resolver = this.resolver;
        const prepared = this.prepared;
        if (doc && (args.length !== doc.declaration.parameters.length
            || !doc.declaration.parameters.every((p, i) => acceptsEventScalar(p.type, args[i])))) {
            observe(capture, eventId, '$event', 'arguments', capture ? profileClock() : 0);
            this.report('arguments', doc.declaration.eventId);
            return;
        }
        // Ordinary mutation affects the next invocation, including reentrant
        // dispatch. A once registration is consumed before callback invocation.
        // ccbuild Babel loose spreads Sets as concat(Set), not iteration.
        const runtime = this.runtimeSnapshot ?? (this.runtimeSnapshot = Array.from(this.entries));
        this.depth++;
        try {
            if (doc && resolver) for (const {row, readers} of prepared) {
                if (!this.ownerAlive()) break;
                const started = capture ? profileClock() : 0;
                if (!row.enabled) { observe(capture, eventId, row.listenerId, 'disabled', started); continue; }
                try {
                    const call = resolver(row.target, row.method);
                    if (typeof call !== 'function') {
                        observe(capture, eventId, row.listenerId, 'unresolved', started);
                        this.report('unresolved', row.listenerId); continue;
                    }
                    if (!this.ownerAlive()) break;
                    // Evaluate in method parameter order, with no per-row mapped array.
                    const a = readers.length > 0 ? readers[0](args) : undefined;
                    const b = readers.length > 1 ? readers[1](args) : undefined;
                    const c = readers.length > 2 ? readers[2](args) : undefined;
                    const d = readers.length > 3 ? readers[3](args) : undefined;
                    if (!this.ownerAlive()) break;
                    switch (readers.length) {
                    case 0: call(); break;
                    case 1: call(a!); break;
                    case 2: call(a!, b!); break;
                    case 3: call(a!, b!, c!); break;
                    case 4: call(a!, b!, c!, d!); break;
                    }
                    observe(capture, eventId, row.listenerId, 'called', started);
                } catch {
                    observe(capture, eventId, row.listenerId, 'failed', started);
                    this.report('listener-failed', row.listenerId);
                }
            }
            for (const entry of runtime) {
                if (!this.ownerAlive()) break;
                if (entry.once) {
                    if (entry.consumed) continue;
                    entry.consumed = true;
                    this.remove(entry);
                }
                const started = capture ? profileClock() : 0;
                try { entry.listener(...args); observe(capture, eventId, '$runtime', 'called', started); }
                catch { observe(capture, eventId, '$runtime', 'failed', started); this.report('listener-failed', 'runtime'); }
            }
        } finally { this.depth--; }
    }
    /** Owner teardown is terminal and immediately stops pending callbacks. */
    public dispose(): void {
        this.disposed = true;
        for (const entry of this.entries) this.remove(entry);
        this.document = undefined;
        this.resolver = undefined;
        this.prepared = [];
        this.runtimeSnapshot = undefined;
    }
}
