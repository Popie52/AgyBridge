'use strict';
globalThis.AgyProviders = Object.freeze({
 'chatgpt.com': {name:'ChatGPT',assistant:'[data-message-author-role="assistant"]',composer:'#prompt-textarea'},
 'chat.openai.com': {name:'ChatGPT',assistant:'[data-message-author-role="assistant"]',composer:'#prompt-textarea'},
 'claude.ai': {name:'Claude',assistant:'.font-claude-response, [data-testid="assistant-message"]',composer:'div.ProseMirror[contenteditable="true"]'},
 'gemini.google.com': {name:'Gemini',assistant:'model-response',composer:'rich-textarea [contenteditable="true"]'},
 'aistudio.google.com': {name:'Google AI Studio',assistant:'.chat-turn-container.model',composer:'ms-autosize-textarea textarea'},
 'chat.deepseek.com': {name:'DeepSeek',assistant:'.ds-markdown',composer:'textarea#chat-input'},
 'grok.com': {name:'Grok',assistant:'[data-message-author-role="assistant"], [data-testid="assistant-message"]',composer:'textarea[placeholder], [contenteditable="true"][role="textbox"]'},
 'www.perplexity.ai': {name:'Perplexity',assistant:'[data-testid="assistant-message"], .response-content',composer:'textarea[placeholder], [contenteditable="true"][role="textbox"]'},
 'chat.qwen.ai': {name:'Qwen',assistant:'[data-message-author-role="assistant"], [data-testid="assistant-message"]',composer:'textarea#chat-input, [contenteditable="true"][role="textbox"]'}
});
