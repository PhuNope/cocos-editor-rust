/** Ordered dictionary with native Map identity semantics. The codec owns persistence. */
export class SerializableMap<K, V> implements Iterable<[K, V]> {
    private readonly data: Map<K, V>;
    constructor(entries?: Iterable<readonly [K, V]>) { this.data = new Map(entries); }
    get size(): number { return this.data.size; }
    set(key: K, value: V): this { this.data.set(key, value); return this; }
    get(key: K): V | undefined { return this.data.get(key); }
    has(key: K): boolean { return this.data.has(key); }
    delete(key: K): boolean { return this.data.delete(key); }
    clear(): void { this.data.clear(); }
    keys(): IterableIterator<K> { return this.data.keys(); }
    values(): IterableIterator<V> { return this.data.values(); }
    entries(): IterableIterator<[K, V]> { return this.data.entries(); }
    [Symbol.iterator](): IterableIterator<[K, V]> { return this.entries(); }
    forEach(callback: (value: V, key: K, map: SerializableMap<K, V>) => void, thisArg?: unknown): void {
        this.data.forEach((value, key) => callback.call(thisArg, value, key, this));
    }
}
