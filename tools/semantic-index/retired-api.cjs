'use strict';
// EV8 compilation boundary. Legacy source audit remains an offline tool;
// production rejects explicit imports/uses of removed Cocos API, not an
// unrelated application class named EventHandler.
const inventory=require('../../cocos-shared/engine-features/ev7-legacy-events.json');
const retired=new Set(['EventHandler','ClickEvent','SerializedSignalBinding','SerializedSignals','emitSerializedButtonSignals']);
const classes=new Map(Object.entries(inventory).map(([id,fields])=>[id.slice(3),new Set(Object.keys(fields))]));
classes.get('Button').add('serializedClickSignals');classes.get('Toggle').add('serializedClickSignals');
const fieldNames=new Set([...classes.values()].flatMap(s=>[...s]));
function assertNoRetiredEngineApi(ts,file,checker){
    const namespaces=new Set(),componentNames=new Set();
    const fail=(n,label)=>{const p=file.getLineAndCharacterOfPosition(n.getStart(file));throw Error('EV8 retired Cocos callback API '+label+' at '+file.fileName+':'+(p.line+1)+':'+(p.character+1)+'; run offline migration and use SerializableEvent');};
    const fromCc=n=>n&&ts.isStringLiteral(n)&&n.text==='cc';
    const requireCc=n=>n&&ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='require'&&fromCc(n.arguments[0]);
    for(const st of file.statements){
        if(ts.isImportDeclaration(st)&&fromCc(st.moduleSpecifier)){
            const b=st.importClause?.namedBindings;
            if(b&&ts.isNamespaceImport(b))namespaces.add(b.name.text);
            else if(b&&ts.isNamedImports(b))for(const e of b.elements){const name=e.propertyName?.text||e.name.text;if(retired.has(name))fail(e,name);if(name==='Component')componentNames.add(e.name.text);}
        }
        if(ts.isExportDeclaration(st)&&fromCc(st.moduleSpecifier)&&st.exportClause&&ts.isNamedExports(st.exportClause)){
            for(const e of st.exportClause.elements){const name=e.propertyName?.text||e.name.text;if(retired.has(name))fail(e,name);}
        }
        if(ts.isVariableStatement(st))for(const d of st.declarationList.declarations)if(requireCc(d.initializer)){
            if(ts.isIdentifier(d.name))namespaces.add(d.name.text);
            else if(ts.isObjectBindingPattern(d.name))for(const e of d.name.elements){const n=e.propertyName?.getText(file)||e.name.getText(file);if(retired.has(n))fail(e,n);if(n==='Component'&&ts.isIdentifier(e.name))componentNames.add(e.name.text);}
        }
    }
    const prop=n=>ts.isPropertyAccessExpression(n)?n.name.text:ts.isElementAccessExpression(n)&&ts.isStringLiteral(n.argumentExpression)?n.argumentExpression.text:null;
    const engineNamespace=n=>ts.isIdentifier(n)&&(namespaces.has(n.text)||['cc','cclegacy','legacyCC'].includes(n.text))||requireCc(n);
    const engineComponent=n=>ts.isIdentifier(n)&&componentNames.has(n.text)||prop(n)==='Component'&&engineNamespace(n.expression);
    const declaredCc=s=>s?.declarations?.some(d=>{for(let p=d;p;p=p.parent)if(ts.isModuleDeclaration(p)&&fromCc(p.name))return true;return false;});
    function retiredReceiver(t,key,seen=new Set()){
        if(!t||seen.has(t))return false;seen.add(t);
        if(t.isUnionOrIntersection?.())return t.types.some(x=>retiredReceiver(x,key,seen));
        const s=t.getSymbol?.()||t.aliasSymbol;
        if(s&&declaredCc(s)&&classes.get(s.name)?.has(key))return true;
        return t.getBaseTypes?.()?.some(x=>retiredReceiver(x,key,seen))||false;
    }
    function visit(n){
        if(ts.isCallExpression(n)&&(/(?:^|\.)ccclass$/.test(n.expression.getText(file)))&&n.arguments[0]&&ts.isStringLiteral(n.arguments[0])&&
            ['cc.ClickEvent','cc.EventHandler','Component.EventHandler','EventHandler','cc.SerializedSignalBinding','cocos.SerializedSignalBinding.v1'].includes(n.arguments[0].text))fail(n,n.arguments[0].text);

        if(ts.isPropertyAccessExpression(n)||ts.isElementAccessExpression(n)){
            const key=prop(n);
            if(key&&(retired.has(key)&&engineNamespace(n.expression)||key==='EventHandler'&&engineComponent(n.expression)))fail(n,key);
            if(key&&fieldNames.has(key)&&checker&&retiredReceiver(checker.getTypeAtLocation(n.expression),key))fail(n,key);
        }
        if(ts.isQualifiedName(n)&&ts.isIdentifier(n.right)&&retired.has(n.right.text)&&
            (ts.isIdentifier(n.left)&&namespaces.has(n.left.text)||ts.isIdentifier(n.left)&&componentNames.has(n.left.text)))fail(n,n.right.text);
        ts.forEachChild(n,visit);
    }visit(file);
}
module.exports={assertNoRetiredEngineApi};
