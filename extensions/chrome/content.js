'use strict';
(()=>{
 const adapter=AgyProviders[location.hostname];if(!adapter)return;
 const userSelector='[data-message-author-role="user"], [data-testid="user-message"], .font-user-message, user-query, .chat-turn-container.user';
 function visible(el){if(!el||!el.getClientRects().length)return false;const s=getComputedStyle(el);return s.display!=='none'&&s.visibility!=='hidden'&&!el.disabled}
 function streaming(){return [...document.querySelectorAll('button[data-testid="stop-button"], button[aria-label="Stop generating"], button[aria-label="Stop streaming"], button[aria-label="Stop response"], button[aria-label="Stop responding"], ms-run-button button.stop')].some(visible)}
 function capture(){if(streaming())throw new Error('Wait for the assistant to finish responding');const turns=[...document.querySelectorAll(adapter.assistant)].filter(el=>visible(el)&&!el.closest(userSelector)&&!el.closest('[contenteditable="true"]'));const last=turns.at(-1);if(!last)return null;const candidates=[];for(const code of last.querySelectorAll('pre code')){if(!visible(code)||code.closest(userSelector))continue;const raw=code.textContent.trim();if(raw.length>16384)continue;let value;try{value=JSON.parse(raw)}catch{continue}if(value?.version!==1||value.message_type!=='tool_request'||value.schema_version!==1||!['system_version','synthetic_echo'].includes(value.tool))continue;if(typeof value.request_id!=='string'||!/^agy-[A-Za-z0-9_.-]{1,124}$/.test(value.request_id))continue;candidates.push(value)}return candidates.length===1?candidates[0]:null}
 let lastEditor=null;
 document.addEventListener('focusin',event=>{lastEditor={element:event.target,url:location.href}},true);
 function editorCandidates(selector){
   const nodes=[...document.querySelectorAll(selector)].filter(el=>visible(el)&&!el.readOnly&&!el.disabled&&el.getAttribute('aria-disabled')!=='true'&&(el instanceof HTMLTextAreaElement||el.isContentEditable));
   const hosts=nodes.map(el=>{if(el instanceof HTMLTextAreaElement)return el;while(el.parentElement?.isContentEditable)el=el.parentElement;return el});
   return [...new Set(hosts)].filter(el=>visible(el)&&!el.closest(userSelector)&&!el.closest(adapter.assistant));
 }
 function findComposer(){
   const groups=location.hostname==='gemini.google.com'?[
     'rich-textarea .ql-editor[contenteditable="true"]',
     'rich-textarea [contenteditable="true"]',
     'rich-textarea [contenteditable=""][role="textbox"]',
     'rich-textarea textarea'
   ]:[adapter.composer];
   for(const selector of groups){
     const candidates=editorCandidates(selector);
     if(candidates.length===1)return candidates[0];
     if(candidates.length>1){
       const focused=candidates.filter(el=>lastEditor?.url===location.href&&(el===lastEditor.element||el.contains(lastEditor.element)));
       if(focused.length===1)return focused[0];
       throw new Error(adapter.name+': '+candidates.length+' visible editors. Click the intended chat input, reopen AgyBridge and retry.');
     }
   }
   throw new Error(adapter.name+': no supported visible chat editor. Use Copy initialization prompt or Copy result as a fallback.');
 }
 function insert(text){
   if(typeof text!=='string'||text.length>65536)throw new Error('Invalid insertion text');
   if(streaming())throw new Error('Wait for the assistant to finish');
   const el=findComposer();
   const existing=el instanceof HTMLTextAreaElement?el.value:el.innerText;
   if((existing||'').trim())throw new Error('Composer is not empty; preserve your draft first');
   el.focus();
   if(el instanceof HTMLTextAreaElement){
     const setter=Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value').set;
     setter.call(el,text);
     el.dispatchEvent(new Event('input',{bubbles:true}));
   }else if(el.isContentEditable){
     const range=document.createRange();range.selectNodeContents(el);range.collapse(false);
     const selection=window.getSelection();selection.removeAllRanges();selection.addRange(range);
     if(!document.execCommand('insertText',false,text))throw new Error('Composer rejected insertion; use the copy fallback');
   }else throw new Error('Unsupported composer');
   return true;
 }
 chrome.runtime.onMessage.addListener((msg,sender,reply)=>{if(sender.id!==chrome.runtime.id||sender.url!==chrome.runtime.getURL('popup.html'))return false;try{if(msg.url!==location.href)throw new Error('Conversation changed');if(msg.type==='capture')reply({ok:true,request:capture(),provider:adapter.name});else if(msg.type==='insert')reply({ok:true,inserted:insert(msg.text)});else return false}catch(error){reply({ok:false,error:error.message})}return false});
})();
