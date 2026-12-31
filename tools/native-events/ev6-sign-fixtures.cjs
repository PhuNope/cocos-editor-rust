'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const {sign,policy,sha}=require('./content-signing.cjs');
const root=process.argv[2];if(!root)throw Error('fixture directory required');
const {privateKey,publicKey}=crypto.generateKeyPairSync('ed25519');
const write=(p,v)=>fs.writeFileSync(p,JSON.stringify(v));
function resign(dir){const bytes=fs.readFileSync(path.join(dir,'manifest.json'));write(path.join(dir,'signature.json'),sign(bytes,sha(bytes),privateKey));}
for(const name of ['ev6-one','ev6-two'])resign(path.join(root,name));
write(path.join(root,'ev6-policy.json'),policy(publicKey,'fixture','stable',1));
function copy(name){const dest=path.join(root,name);fs.cpSync(path.join(root,'ev6-two'),dest,{recursive:true});return dest;}
let d=copy('ev6-tampered');let m=JSON.parse(fs.readFileSync(path.join(d,'manifest.json')));let asset=path.join(d,m.assets[0].path);fs.appendFileSync(asset,' ');
d=copy('ev6-wrong-base');m=JSON.parse(fs.readFileSync(path.join(d,'manifest.json')));m.baseManifestSha256='0'.repeat(64);write(path.join(d,'manifest.json'),m);resign(d);
d=copy('ev6-stale-method');m=JSON.parse(fs.readFileSync(path.join(d,'manifest.json')));asset=path.join(d,m.assets[0].path);const table=JSON.parse(fs.readFileSync(asset));const row=table.find(r=>r.__type__==='EV3.Host');const env=JSON.parse(row._managedGraphDocument);env.document.props.hit.v.bindings[0].method.signatureId='stale';row._managedGraphDocument=JSON.stringify(env);write(asset,table);const b=fs.readFileSync(asset);m.assets[0].sha256=sha(b);m.assets[0].bytes=b.length;write(path.join(d,'manifest.json'),m);resign(d);
d=copy('ev6-unknown-class');m=JSON.parse(fs.readFileSync(path.join(d,'manifest.json')));asset=path.join(d,m.assets[0].path);const t=JSON.parse(fs.readFileSync(asset));t.push({__type__:'EV6.Uncompiled'});write(asset,t);const b2=fs.readFileSync(asset);m.assets[0].sha256=sha(b2);m.assets[0].bytes=b2.length;write(path.join(d,'manifest.json'),m);resign(d);
d=copy('ev6-wrong-key');const kp=crypto.generateKeyPairSync('ed25519');const kbytes=fs.readFileSync(path.join(d,'manifest.json'));write(path.join(d,'signature.json'),sign(kbytes,sha(kbytes),kp.privateKey));
d=copy('ev6-missing-callback');m=JSON.parse(fs.readFileSync(path.join(d,'manifest.json')));asset=path.join(d,m.assets[0].path);const missing=JSON.parse(fs.readFileSync(asset));const h=missing.find(r=>r.__type__==='EV3.Host');const doc=JSON.parse(h._managedGraphDocument);doc.document.props.hit.v.bindings[0].method.id='EV6.UncompiledCallback';h._managedGraphDocument=JSON.stringify(doc);write(asset,missing);const b3=fs.readFileSync(asset);m.assets[0].sha256=sha(b3);m.assets[0].bytes=b3.length;write(path.join(d,'manifest.json'),m);resign(d);
// Compatible signed bytes are still forbidden if they contain a retired
// field on an otherwise preserved native class; no partial mount.
d=copy('ev8-retired-content');m=JSON.parse(fs.readFileSync(path.join(d,'manifest.json')));asset=path.join(d,m.assets[0].path);
const retired=JSON.parse(fs.readFileSync(asset));retired.push({__type__:'cc.Button',clickEvents:[]});write(asset,retired);
const retiredBytes=fs.readFileSync(asset);m.assets[0].sha256=sha(retiredBytes);m.assets[0].bytes=retiredBytes.length;write(path.join(d,'manifest.json'),m);resign(d);
