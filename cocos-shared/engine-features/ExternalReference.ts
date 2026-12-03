/** A synchronous port over already-loaded assets and scene objects. No loading or construction here. */
export type ExternalReferenceKind = 'asset' | 'scriptable' | 'node' | 'component';
export interface ExternalReferenceSchema {
    kind: 'external-reference';
    referenceKind: ExternalReferenceKind;
    classId: string;
    nullable?: boolean;
}
export interface ExternalReferenceId { kind: ExternalReferenceKind; id: string }
export interface ExternalReferenceResolver {
    identify(value: object, kind: ExternalReferenceKind): string | undefined;
    resolve(kind: ExternalReferenceKind, id: string): object | undefined;
    isAssignable(value: object, schema: ExternalReferenceSchema): boolean;
}
export interface ExternalReferenceOptions {
    scope: 'scene' | 'asset';
    resolver: ExternalReferenceResolver;
}
const kinds: readonly ExternalReferenceKind[] = ['asset','scriptable','node','component'];
export function isExternalKind(value: unknown): value is ExternalReferenceKind {
    return kinds.indexOf(value as ExternalReferenceKind) >= 0;
}
function fail(path: string, reason: string): never { throw new Error(path + ': ' + reason); }
function validId(id: unknown): id is string {
    return typeof id === 'string' && id.length > 0 && id.length <= 1024 && id.trim() === id && !/[\u0000-\u001f\u007f]/.test(id);
}
export function externalIdentity(ref: ExternalReferenceId): string { return JSON.stringify([ref.kind,ref.id]); }

/** One operation's identity cache. A resolver must return canonical preloaded instances. */
export class ExternalReferenceSession {
    private readonly objects = new Map<string, object>();
    private readonly identities = new Map<object, string>();
    constructor(private readonly options: ExternalReferenceOptions | undefined,
        private readonly allowed: (value: object) => boolean) {}
    contains(value: object): boolean { return this.identities.has(value); }
    private port(rule: ExternalReferenceSchema, path: string): ExternalReferenceResolver {
        const options = this.options;
        if (!options || (options.scope !== 'scene' && options.scope !== 'asset')) fail(path,'External reference resolver and scope required');
        if (options.scope === 'asset' && (rule.referenceKind === 'node' || rule.referenceKind === 'component')) fail(path,'Asset scope cannot reference scene objects');
        return options.resolver;
    }
    private check(value: object, rule: ExternalReferenceSchema, port: ExternalReferenceResolver, path: string): void {
        if (!this.allowed(value)) fail(path,'External reference overlaps managed graph or host');
        if (!port.isAssignable(value,rule)) fail(path,'Incompatible external reference class');
    }
    read(raw: unknown, rule: ExternalReferenceSchema, path: string): object {
        const port = this.port(rule,path);
        if (!raw || typeof raw !== 'object' || [Object.prototype,null].indexOf(Object.getPrototypeOf(raw)) < 0) fail(path,'Invalid external reference');
        const ref = raw as Record<string,unknown>;
        if (Object.keys(ref).sort().join(',') !== 'id,kind' || ref.kind !== rule.referenceKind || !validId(ref.id)) fail(path,'Invalid external reference kind or ID');
        const kind = rule.referenceKind, id = ref.id, identity = externalIdentity({kind,id});
        let value = this.objects.get(identity);
        if (!value) {
            value = port.resolve(kind,id);
            if (!value || typeof value !== 'object') fail(path,'Unresolved external reference');
            if (port.identify(value,kind) !== id) fail(path,'Noncanonical external reference ID');
            const previous = this.identities.get(value);
            if (previous !== undefined && previous !== identity) fail(path,'Conflicting external reference identity');
            this.check(value,rule,port,path);
            this.objects.set(identity,value);
            this.identities.set(value,identity);
        } else this.check(value,rule,port,path);
        return value;
    }
    write(value: unknown, rule: ExternalReferenceSchema, path: string): ExternalReferenceId {
        const port = this.port(rule,path);
        if (!value || typeof value !== 'object') fail(path,'Expected external object');
        this.check(value,rule,port,path);
        const id = port.identify(value,rule.referenceKind);
        if (!validId(id)) fail(path,'Missing or invalid external reference ID');
        const ref = {kind:rule.referenceKind,id};
        if (this.read(ref,rule,path) !== value) fail(path,'External reference does not resolve to the original instance');
        return ref;
    }
}
