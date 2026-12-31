const test=require('node:test'),assert=require('node:assert/strict'),{audit}=require('./legacy-event-audit.cjs');
test('EV7 AST inventory handles import aliases, custom field mapping, and never rewrites comments or unrelated methods',()=>{
 const source=`import {EventHandler as EH} from 'cc';
 @ccclass('Game.Owner') class Owner {
  public handlers: EH[]=[];
  private Run(n:number){EH.emitEvents(this.handlers,n); Component.EventHandler.emitEvents(this.handlers,n+1); something.emitEvents(this.handlers); }
  // EH.emitEvents(this.handlers,1)
 }`;
 const r=audit('assets/a.ts',source,[{host:'Game.Owner',legacyField:'handlers',eventField:'changed'}]);
 assert.equal(r.findings.filter(x=>x.kind==='legacy-call').length,2);
 assert.equal(r.findings.find(x=>x.kind==='legacy-call').suggestion,'this.changed.invoke(n)');
 assert.match(r.sha256,/^[a-f0-9]{64}$/);
});
