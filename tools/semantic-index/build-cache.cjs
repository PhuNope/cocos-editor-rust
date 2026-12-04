'use strict';
const ID = /^if_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const compare = (a,b) => a < b ? -1 : a > b ? 1 : 0;
const MAX_BYTES = 48 * 1024 * 1024;

function snapshotRequest(entries, previous, options) {
    if (!Array.isArray(entries) || !entries.length || entries.length > 2048 || entries.some(e => typeof e !== 'string' || !e)) throw Error('Explicit Web entry list required');
    if (!previous || typeof previous !== 'object' || Array.isArray(previous)) throw Error('Invalid ID mapping');
    const ids = Object.entries(previous).sort(([a],[b])=>compare(a,b));
    if (ids.some(([key,id])=>!key || typeof id !== 'string' || !ID.test(id)) || new Set(ids.map(([,id])=>id)).size !== ids.length) throw Error('Invalid or duplicate persistent interface ID');
    if (!options || typeof options !== 'object' || Array.isArray(options) || Object.keys(options).some(k=>!['defines','declarations'].includes(k))) throw Error('Unsupported cache build options');
    const copyList = (value,name) => {
        if (!Array.isArray(value) || value.length > 256 || value.some(s=>typeof s !== 'string')) throw Error('Invalid '+name);
        return [...value];
    };
    return { entries:[...entries], previous:Object.fromEntries(ids), options:{defines:copyList(options.defines ?? [],'defines'),declarations:copyList(options.declarations ?? [],'declarations')} };
}
const keyOf = request => JSON.stringify(request);

// One successful result per project/compiler lifetime. Compilation is injected
// so cache policy is independent from the compiler and testable in isolation.
// compile returns {result, revalidate}; the latter must replay input observations.
function createBuildCache(compile) {
    let cached, busy = false;
    async function build(entries, previous = {}, options = {}) {
        if (busy) throw Error('Build cache is busy');
        busy = true;
        try {
            const request = snapshotRequest(entries,previous,options);
            const key = keyOf(request);
            if (cached?.key === key) {
                let fresh = false;
                try { fresh = cached.revalidate() === cached.result.fingerprint; } catch { /* fail closed; compile again */ }
                if (fresh) return { ...structuredClone(cached.result), cache:{status:'hit'} };
            }
            cached = undefined;
            const {result,revalidate} = await compile(request.entries,request.previous,request.options);
            // Only the accepted output mapping may produce a subsequent hit.
            const accepted = snapshotRequest(request.entries,result.index.ids,request.options);
            if (Buffer.byteLength(JSON.stringify(result)) <= MAX_BYTES) {
                cached = {key:keyOf(accepted),result:structuredClone(result),revalidate};
            }
            return { ...result, cache:{status:'miss'} };
        } finally { busy = false; }
    }
    function clear() {
        if (busy) throw Error('Build cache is busy');
        cached = undefined;
    }
    return {build,clear};
}
module.exports = { createBuildCache };
