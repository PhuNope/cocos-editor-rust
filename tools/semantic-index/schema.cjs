'use strict';
const {createHash}=require('node:crypto');
const stable=(prefix,...parts)=>prefix+'_'+createHash('sha256').update(JSON.stringify(parts)).digest('hex').slice(0,32);

// Host-side schema inference only. This never constructs game objects.
function createSchemaReader(ts, checker, interfaces, registered, engine, fail) {
    const literal = t => t.flags & ts.TypeFlags.StringLiteral ? t.value
        : t.flags & ts.TypeFlags.NumberLiteral ? t.value : undefined;
    const generic = t => t.objectFlags & ts.ObjectFlags.Reference ? checker.getTypeArguments(t) : [];
    const builtinAlias = (s,name) => s?.getName()===name && (s.declarations||[]).some(d=>d.getSourceFile().hasNoDefaultLib);
    function aliasArgs(t,name,seen=new Set()) {
        if (builtinAlias(t.aliasSymbol,name)) return t.aliasTypeArguments;
        const sym=t.aliasSymbol;
        if (!sym || seen.has(sym)) return undefined;
        seen.add(sym);
        const d=sym.declarations?.find(ts.isTypeAliasDeclaration);
        if (!d || d.typeParameters?.length || !ts.isTypeReferenceNode(d.type)) return undefined;
        let target=checker.getSymbolAtLocation(d.type.typeName);
        if(target?.flags&ts.SymbolFlags.Alias)target=checker.getAliasedSymbol(target);
        if(builtinAlias(target,name))return d.type.typeArguments?.map(x=>checker.getTypeFromTypeNode(x));
        const next=checker.getTypeFromTypeNode(d.type);
        if(next!==t)return aliasArgs(next,name,seen);
        return undefined;
    }
    function recordArgs(t) {
        const direct=aliasArgs(t,'Record');
        if(direct?.length===2)return {args:direct,partial:false};
        const partial=aliasArgs(t,'Partial');
        const inner=partial?.length===1&&aliasArgs(partial[0],'Record');
        if(inner?.length===2)return {args:inner,partial:true};
        return undefined;
    }
    function mapArgs(t) {
        const s=t.getSymbol();
        if(!engine.isMap(s))return undefined;
        const args=generic(t);
        return args.length===2?args:undefined;
    }
    function keySchema(n,t,mode,depth) {
        const parts=t.isUnion()?t.types:[t];
        if(parts.some(x=>x.flags&(ts.TypeFlags.Null|ts.TypeFlags.Undefined)))fail(n,'Nullable collection key is unsupported');
        const values=parts.map(literal);
        if(values.every(v=>v!==undefined)){
            const keys=values.map(v=>mode==='record'?String(v):v);
            if(new Set(keys).size!==keys.length)fail(n,'Record key collision after normalization');
            if(mode==='record'&&keys.some(k=>['__proto__','constructor','prototype'].includes(k)))fail(n,'Unsafe record key');
            return {kind:'literal-keys',values:keys.sort((a,b)=>String(a)<String(b)?-1:String(a)>String(b)?1:0)};
        }
        if(t.flags&ts.TypeFlags.String)return {kind:'string'};
        if(t.flags&ts.TypeFlags.Number)return {kind:'number'};
        if(mode==='map'&&(t.flags&ts.TypeFlags.Boolean || parts.every(p=>p.flags&ts.TypeFlags.BooleanLiteral)))return {kind:'boolean'};
        if(mode==='map'){
            const schema=read(n,t,'key',depth+1);
            if(schema.kind==='managed-reference'||schema.kind==='external-reference')return schema;
        }
        fail(n,'Unsupported '+mode+' key type; explicit schema required');
    }
    function read(n,type,mode,depth=0) {
        if(depth>32)fail(n,'Serialization schema nesting exceeds 32');
        const parts=type.isUnion()?type.types:[type];
        if(parts.some(t=>t.flags&ts.TypeFlags.Undefined))fail(n,'Undefined serialization value is unsupported; use explicit null');
        const nonNull=parts.filter(t=>!(t.flags&ts.TypeFlags.Null));
        const nullable=parts.length!==nonNull.length;
        // Boolean is represented as a union of true/false by the checker.
        if(mode==='value'&&nonNull.length&&nonNull.every(t=>t.flags&(ts.TypeFlags.Boolean|ts.TypeFlags.BooleanLiteral)))return {kind:'boolean',nullable};
        if(nonNull.length!==1)fail(n,'Ambiguous '+(mode==='reference'?'SerializeReference':'serialization')+' type; explicit schema required');
        const t=nonNull[0];
        if(checker.isArrayType(t))return {kind:'array',nullable,element:read(n,generic(t)[0],mode,depth+1)};
        if(mode==='value'){
            if(engine.isEvent(t.getSymbol())){
                const tuple=generic(t)[0];
                if(!tuple||!checker.isTupleType(tuple))fail(n,'SerializeEvent requires a scalar tuple');
                const args=checker.getTypeArguments(tuple),flags=tuple.target.elementFlags||[];
                if(args.length>4||flags.some(f=>f&(ts.ElementFlags.Optional|ts.ElementFlags.Rest|ts.ElementFlags.Variadic)))fail(n,'Unsupported event tuple');
                const scalars=args.map(t=>t.flags&ts.TypeFlags.Number?'number':t.flags&ts.TypeFlags.String?'string':t.flags&ts.TypeFlags.Boolean?'boolean':undefined);
                if(scalars.some(s=>!s))fail(n,'EV3 persisted event parameters require exact nonnullable scalar');
                const owner=n.parent?.name&&registered.get(checker.getSymbolAtLocation(n.parent.name));
                if(!owner||!n.name?.text)fail(n,'Event field requires stable declared class identity');
                const eventId=stable('eve',owner.classId,n.name.text);
                const names=args.map((_,i)=>tuple.target.labeledElementDeclarations?.[i]?.name?.getText()||'arg'+i);
                return {kind:'event',nullable,declaration:{version:1,eventId,parameters:scalars.map((type,i)=>({id:stable('evp',eventId,names[i]),type}))}};
            }
            if(t.flags&(ts.TypeFlags.String|ts.TypeFlags.StringLiteral))return {kind:'string',nullable};
            if(t.flags&(ts.TypeFlags.Number|ts.TypeFlags.NumberLiteral))return {kind:'number',nullable};
            const record=recordArgs(t);
            if(record)return {kind:'record',nullable,partial:record.partial,key:keySchema(n,record.args[0],'record',depth),value:read(n,record.args[1],'value',depth+1)};
            const map=mapArgs(t);
            if(map)return {kind:'map',nullable,key:keySchema(n,map[0],'map',depth),value:read(n,map[1],'value',depth+1)};
        }
        if(generic(t).length)fail(n,'Generic reference types are not supported by this index');
        const iface=interfaces.get(t.getSymbol());
        if(iface)return {kind:'managed-reference',nullable,interfaceId:iface.id};
        const cls=registered.get(t.getSymbol());
        if(cls?.serializable)return {kind:mode!=='value'||cls.abstract?'managed-reference':'object',nullable,classId:cls.classId};
        const external=cls&&cls.category!=='plain'?cls:engine.builtinReference(t.getSymbol());
        if(external&&mode!=='reference')return {kind:'external-reference',nullable,classId:external.classId,referenceKind:external.category};
        fail(n,'Unsupported serialization type; expected registered plain class, project-local interface or supported collection/scalar');
    }
    return (n,decorator,host)=>{
        const schema=read(n,checker.getTypeAtLocation(n),decorator==='SerializeReference'?'reference':'value');
        const expected={SerializeRecord:'record',SerializeMap:'map',SerializeEvent:'event'}[decorator];
        if(expected&&schema.kind!==expected)fail(n,decorator+' requires '+expected+' type');
        function validateScope(s) {
            if(host==='scriptable'&&s.kind==='external-reference'&&['node','component'].includes(s.referenceKind))fail(n,'ScriptableObject cannot reference scene Node/Component');
            for(const child of [s.key,s.value,s.element])if(child)validateScope(child);
        }
        validateScope(schema);
        return schema;
    };
}
module.exports={createSchemaReader};
