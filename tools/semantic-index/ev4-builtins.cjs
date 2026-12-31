'use strict';
// Engine-owned schema: not user reflection. Only audited scalar notifications.
const builtin = require('../../cocos-shared/engine-features/ev4-builtins.json');
const callables = require('../../cocos-shared/engine-features/ev4-callables.json');
const SOURCE = 'engine/ev4-builtins.ts';
function builtinEventClasses() {
    return Object.entries(builtin).map(([classId, fields]) => ({
        classId, name: classId.slice(3), file: SOURCE, abstract: false, category:'component',
        serializable:false, managedEligible:false, baseClassIds:classId==="cc.Toggle"?["cc.Button"]:classId==="cc.PageView"?["cc.ScrollView"]:[], interfaces:[],
        fields:Object.entries(fields).map(([name, tuple]) => ({
            name, schema:{kind:'event',nullable:false,declaration:{version:1,
                eventId:'ev4:'+classId+'.'+name,parameters:tuple.map(([id,type])=>({id,type}))}}
        }))
    }));
}
function appendBuiltinEvents(index) {
    const added=builtinEventClasses();
    const known=new Set(index.classes.map(c=>c.classId));
    if (added.some(c=>known.has(c.classId))) throw Error('EV4 reserved native event class identity');
    index.classes.push(...added);
}
function nativeCallableRows() {
    const classes=[...new Set(callables.map(([classId])=>classId)),"cc.Toggle"];
    return {types:classes.map(id=>({id,kind:'component',file:SOURCE,name:id.slice(3),baseIds:id==='cc.Toggle'?['cc.Button']:[]})),
        methods:callables.map(([classId,name,type])=>({
            method:{id:'ev4:'+classId+'.'+name,declaringTypeId:classId,signatureId:'ev4:'+classId+'.'+name+':'+type,parameters:[{id:'value',type}]},
            kind:'component',aliases:[],file:SOURCE,className:classId.slice(3),name,member:'method',access:'public',exposure:'public',returnType:'void',parameterNames:['value']
        }))};
}
module.exports={builtinEventClasses,appendBuiltinEvents,nativeCallableRows,SOURCE};
