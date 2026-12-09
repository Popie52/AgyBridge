import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
for(const folder of ['agybridge-extension','agybridge-extension-firefox']){
 test(folder+' rejects missing and stale delivery targets',async()=>{
  const src=fs.readFileSync(new URL('../../'+folder+'/background.js',import.meta.url),'utf8');
  const begin=src.indexOf('async function deliverResultToTab(');
  const end=src.indexOf('async function resolveBatchContribution(',begin);
  assert.ok(begin>=0&&end>begin);
  const sent=[];let url='https://chatgpt.com/c/original';let nonce='document-a';
  const ctx=vm.createContext({getSettings:async()=>({autoSubmit:false}),chrome:{tabs:{get:async()=>({url}),sendMessage:async(id,msg)=>{sent.push({id,msg});return {ok:msg.binding.url===url&&msg.binding.documentNonce===nonce}}}}});
  vm.runInContext(src.slice(begin,end),ctx);
  const target={tabId:7,url,documentNonce:nonce};
  assert.equal(await ctx.deliverResultToTab(null,'test','system_version'),false);
  assert.equal(await ctx.deliverResultToTab(7,'test','system_version'),false);
  assert.equal(sent.length,0);
  assert.equal(await ctx.deliverResultToTab(target,'test','system_version'),true);
  assert.equal(sent[0].id,7);
  assert.equal(sent[0].msg.autoSubmit,false);
  url='https://chatgpt.com/c/different';
  assert.equal(await ctx.deliverResultToTab(target,'test','system_version'),false);
  assert.equal(sent.length,1);
  url=target.url;nonce='document-b';
  assert.equal(await ctx.deliverResultToTab(target,'test','system_version'),false);
 });
}
