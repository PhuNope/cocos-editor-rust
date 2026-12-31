'use strict';
const fs=require('node:fs'), crypto=require('node:crypto');
const sha=b=>crypto.createHash('sha256').update(b).digest('hex');
const DOMAIN='cocos.native-event-content.signature.v1';
function valid(s){return typeof s==='string'&&/^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/.test(s)&&!s.endsWith('.');}
function positive(n){return Number.isSafeInteger(n)&&n>0;}
function pin(key){const p=key.type==='public'?key:crypto.createPublicKey(key);if(p.asymmetricKeyType!=='ed25519')throw Error('Ed25519 key required');const der=p.export({format:'der',type:'spki'});return {keyId:sha(der),spki:der.toString('base64')};}
function sign(bytes,expected,key){if(sha(bytes)!==expected)throw Error('Manifest digest mismatch');const m=JSON.parse(bytes);if(m.version!==1||m.abi!=='cocos-native-event-content-v1'||!valid(m.publisher)||!valid(m.channel)||!positive(m.sequence))throw Error('Invalid EV6 manifest');const {keyId}=pin(key);
const e={version:1,algorithm:'Ed25519',publisher:m.publisher,channel:m.channel,sequence:m.sequence,keyId,manifestSha256:expected,manifestBytes:bytes.length};
const payload=Buffer.from(JSON.stringify([DOMAIN,1,e.algorithm,e.publisher,e.channel,e.sequence,keyId,expected,e.manifestBytes]));
return {...e,signature:crypto.sign(null,payload,key).toString('base64')};}
function policy(key,publisher,channel,minimumSequence){if(!valid(publisher)||!valid(channel)||!positive(minimumSequence))throw Error('Invalid trust policy');return {version:1,publisher,channel,minimumSequence,keys:[pin(key)]};}
function read(file,max){const m=fs.lstatSync(file);if(!m.isFile()||m.isSymbolicLink()||m.size>max)throw Error('Invalid bounded input file');const b=fs.readFileSync(file);if(b.length>max)throw Error('Input too large');return b;}
module.exports={sign,policy,sha};
if(require.main===module){try{const [cmd,...args]=process.argv.slice(2);let value;if(cmd==='sign'&&args.length===3)value=sign(read(args[0],8*1024*1024),args[1],crypto.createPrivateKey(read(args[2],16384)));else if(cmd==='policy'&&args.length===4)value=policy(crypto.createPublicKey(read(args[0],16384)),args[1],args[2],Number(args[3]));else throw Error('Use sign <manifest> <sha256> <private.pem> or policy <public.pem> <publisher> <channel> <minimumSequence>');process.stdout.write(JSON.stringify(value));}catch(e){console.error(e.message);process.exitCode=1;}}
