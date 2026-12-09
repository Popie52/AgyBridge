'use strict';
importScripts('providers.js');
const HOST='dev.agybridge.native';
const connections=new Map();
const tools=new Set(['system_version','synthetic_echo']);
function validRequest(r){return r&&r.version===1&&r.message_type==='tool_request'&&r.schema_version===1&&typeof r.request_id==='string'&&/^[A-Za-z0-9_.-]{1,128}$/.test(r.request_id)&&tools.has(r.tool)&&r.arguments&&typeof r.arguments==='object'&&!Array.isArray(r.arguments)}
function supported(url){try{const u=new URL(url);return u.protocol==='https:'&&Object.hasOwn(AgyProviders,u.hostname)}catch{return false}}
function disconnect(tabId){const c=connections.get(tabId);if(!c)return;connections.delete(tabId);if(c.pending){clearTimeout(c.pending.timer);c.pending.reject(new Error('Connection closed; delivery uncertain'))}c.port.disconnect()}
function execute(tabId,url,request){
 if(!validRequest(request))return Promise.reject(new Error('Unsupported tool request'));
 let c=connections.get(tabId);
 if(c&&c.url!==url){disconnect(tabId);c=null}
 if(!c){const port=chrome.runtime.connectNative(HOST);c={port,url,pending:null};connections.set(tabId,c);const current=c;
 port.onMessage.addListener(response=>{if(connections.get(tabId)!==current)return;const p=current.pending;if(!p||response?.request_id!==p.id||response?.version!==1||response?.message_type!=='tool_response'){disconnect(tabId);return}clearTimeout(p.timer);current.pending=null;p.resolve(response)});
 port.onDisconnect.addListener(()=>{const error=chrome.runtime.lastError?.message||'Native host disconnected';if(connections.get(tabId)!==current)return;connections.delete(tabId);if(current.pending){clearTimeout(current.pending.timer);current.pending.reject(new Error(error))}})}
 if(c.pending)return Promise.reject(new Error('A request is already running'));
 return new Promise((resolve,reject)=>{c.pending={id:request.request_id,resolve,reject,timer:setTimeout(()=>disconnect(tabId),10000)};try{c.port.postMessage(request)}catch{disconnect(tabId)}})
}
chrome.runtime.onMessage.addListener((msg,sender,reply)=>{
 if(sender.id!==chrome.runtime.id||sender.url!==chrome.runtime.getURL('popup.html'))return false;
 (async()=>{const tab=await chrome.tabs.get(msg.tabId);if(!tab.id||!supported(tab.url)||tab.url!==msg.url)throw new Error('Open the original supported conversation');
 const key='result:'+tab.id;
 if(msg.type==='restore'){const record=(await chrome.storage.session.get(key))[key];return record?.url===tab.url?record.response:null}
 if(msg.type==='execute'){
   const response=await execute(tab.id,tab.url,msg.request);
   const current=await chrome.tabs.get(tab.id);
   if(current.url!==tab.url)throw new Error('Conversation changed; result not delivered');
   await chrome.storage.session.set({[key]:{url:tab.url,response}});
   return response;
 }
 if(msg.type==='disconnect'){disconnect(tab.id);return {status:'disconnected'}}
 throw new Error('Unsupported message')})().then(result=>reply({ok:true,result}),error=>reply({ok:false,error:error.message}));return true
});
chrome.tabs.onRemoved.addListener(id=>{disconnect(id);chrome.storage.session.remove('result:'+id).catch(()=>{})});
chrome.tabs.onUpdated.addListener((id,change)=>{if(change.url||change.status==='loading'){disconnect(id);chrome.storage.session.remove('result:'+id).catch(()=>{})}});
