// S7 bounded JSON data boundary. No Node, eval, or implicit object coercion.
export const MAX_MANAGED_DOCUMENT_BYTES = 8 * 1024 * 1024;
export const MAX_MANAGED_STRING_BYTES = 1024 * 1024;
export const MAX_MANAGED_KEY_UNITS = 1024;
const MAX_JSON_DEPTH = 112;
const MAX_JSON_NODES = 800_000;

export function utf8Size(value:string):number {
    let count=0;
    for(let i=0;i<value.length;i++){
        const code=value.charCodeAt(i);
        if(code>=0xd800&&code<=0xdbff){
            const low=value.charCodeAt(++i);
            if(!(low>=0xdc00&&low<=0xdfff))throw Error('Malformed Unicode surrogate in managed JSON');
            count+=4;
        }else if(code>=0xdc00&&code<=0xdfff)throw Error('Malformed Unicode surrogate in managed JSON');
        else count+=code<0x80?1:code<0x800?2:3;
    }
    return count;
}
export function safeManagedKey(key:string):boolean{
    return key.length>0&&key.length<=MAX_MANAGED_KEY_UNITS&&key!=='__proto__'&&key!=='constructor'&&key!=='prototype';
}
export function safeManagedField(key:string):boolean{
    return safeManagedKey(key)&&!/[\u0000-\u001f\u007f]/.test(key)&&key!=='__editor_managed_document_v1'&&key!=='_managedGraphDocument'&&key!=='_managedGraphReferences';
}
function budgetString(value:string):number{
    const size=utf8Size(value);
    if(size>MAX_MANAGED_STRING_BYTES)throw Error('Managed JSON string exceeds 1 MiB');
    return size;
}
/** Validate data objects before accessing a wire or registry field. Wire data
 * may be normal JSON objects or null-prototype dictionaries, not accessors,
 * executable values, sparse arrays or cyclic containers. This does not
 * sandbox arbitrary already-running JavaScript or hostile Proxy traps. */
export function checkedJsonSize(root:unknown,maxBytes=MAX_MANAGED_DOCUMENT_BYTES):number{
    const ancestors=new Set<object>();
    type Visit={value:unknown;depth:number;exit?:boolean};
    const stack:Visit[]=[{value:root,depth:0}];
    let nodes=0, lower=0;
    while(stack.length){
        const item=stack.pop()!, value=item.value;
        if(item.exit){ancestors.delete(value as object);continue;}
        if(++nodes>MAX_JSON_NODES||item.depth>MAX_JSON_DEPTH)throw Error('Managed JSON structure quota exceeded');
        lower++;
        if(typeof value==='string')lower+=budgetString(value);
        else if(value===null||typeof value==='boolean'){}
        else if(typeof value==='number'){if(!Number.isFinite(value))throw Error('Non-finite managed JSON number');}
        else if(typeof value==='object'){
            if(ancestors.has(value as object))throw Error('Cyclic managed JSON container');
            const array=Array.isArray(value);
            const proto=Object.getPrototypeOf(value);
            if(array?proto!==Array.prototype:proto!==Object.prototype&&proto!==null)throw Error('Expected plain managed JSON data');
            const keys=Reflect.ownKeys(value as object);
            if(keys.length>100001||nodes+keys.length>MAX_JSON_NODES)throw Error('Managed JSON container quota exceeded');
            if(array&&keys.length!==(value as unknown[]).length+1)throw Error('Sparse or extended managed JSON array');
            ancestors.add(value as object);stack.push({value,depth:item.depth,exit:true});
            for(const key of keys){
                if(array&&key==='length')continue;
                if(typeof key!=='string'||!safeManagedKey(key))throw Error('Unsafe managed JSON key');
                if(array&&(!/^(0|[1-9][0-9]*)$/.test(key)||Number(key)>=(value as unknown[]).length))throw Error('Extended managed JSON array');
                const desc=Object.getOwnPropertyDescriptor(value,key);
                if(!desc||!desc.enumerable||!('value' in desc))throw Error('Managed JSON accessors or hidden fields are forbidden');
                if(!array)lower+=budgetString(key);
                stack.push({value:desc.value,depth:item.depth+1});
            }
        }else throw Error('Expected managed JSON data, not executable or undefined value');
        if(lower>maxBytes)throw Error('Managed JSON byte budget exceeded');
    }
    const bytes=utf8Size(JSON.stringify(root));
    if(bytes>maxBytes)throw Error('Managed JSON byte budget exceeded');
    return bytes;
}
/** Scan bounded JSON text before native JSON.parse. JSON.parse alone silently
 * accepts duplicate members, including differently escaped equivalent keys.
 * Each token is validated by the real JSON grammar after the lexical pass. */
export function parseManagedJson(raw:string,maxBytes=MAX_MANAGED_DOCUMENT_BYTES):unknown{
    if(typeof raw!=='string'||raw.length>maxBytes||utf8Size(raw)>maxBytes)throw Error('Managed JSON byte budget exceeded');
    let i=0,nodes=0;
    const whitespace=()=>{while(i<raw.length&&/[ \t\r\n]/.test(raw[i]))i++;};
    function string():string{
        const start=i++;while(i<raw.length){
            const ch=raw[i++];
            if(ch==='\\'){i++;continue;}
            if(ch==='"'){
                const decoded:unknown=JSON.parse(raw.slice(start,i));
                if(typeof decoded!=='string')throw Error('Expected managed JSON string');
                budgetString(decoded);return decoded;
            }
        }
        throw Error('Unterminated managed JSON string');
    }
    function value(depth:number):void{
        whitespace();
        if(depth>MAX_JSON_DEPTH||++nodes>MAX_JSON_NODES)throw Error('Managed JSON structure quota exceeded');
        if(raw[i]==='{'){
            i++;whitespace();const seen=new Set<string>();
            if(raw[i]==='}'){i++;return;}
            while(true){
                whitespace();if(raw[i]!=='"')throw Error('Invalid managed JSON object key');
                const key=string();
                if(!safeManagedKey(key)||seen.has(key))throw Error('Unsafe or duplicate managed JSON key');
                seen.add(key);if(seen.size>100000)throw Error('Managed JSON container quota exceeded');
                whitespace();if(raw[i++]!==':')throw Error('Invalid managed JSON object');
                value(depth+1);whitespace();const ch=raw[i++];
                if(ch==='}')return;if(ch!==',')throw Error('Invalid managed JSON object delimiter');
            }
        }
        if(raw[i]==='['){
            i++;whitespace();let size=0;
            if(raw[i]===']'){i++;return;}
            while(true){if(++size>100000)throw Error('Managed JSON container quota exceeded');value(depth+1);whitespace();const ch=raw[i++];if(ch===']')return;if(ch!==',')throw Error('Invalid managed JSON array delimiter');}
        }
        if(raw[i]==='"'){string();return;}
        const start=i;
        while(i<raw.length&&!/[ \t\r\n,\]}]/.test(raw[i]))i++;
        if(i===start)throw Error('Invalid managed JSON token');
        const scalar:unknown=JSON.parse(raw.slice(start,i));
        if(scalar!==null&&typeof scalar!=='boolean'&&(typeof scalar!=='number'||!Number.isFinite(scalar)))throw Error('Invalid managed JSON scalar');
    }
    value(0);whitespace();if(i!==raw.length)throw Error('Trailing managed JSON data');
    return JSON.parse(raw);
}
export function freezeJson<T>(value:T):T{
    const stack:unknown[]=[value];while(stack.length){const item=stack.pop();if(item&&typeof item==='object'&&!Object.isFrozen(item)){for(const k of Object.keys(item))stack.push((item as Record<string,unknown>)[k]);Object.freeze(item);}}return value;
}
