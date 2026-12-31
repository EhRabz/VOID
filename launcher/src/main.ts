import { appMakerMount } from './app-maker'
import { createBenchmark } from './benchmark'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { startHole, type Hole } from './hole'
import { open, ask, message as dialogMessage } from '@tauri-apps/plugin-dialog'
import { icons } from './icons'
import { readWarm, warmText, type Warm } from './warm'
import { version as VERSION } from '../package.json'
import engineOptions from './engine-options.json'
import './theme.css'
import './ui.css'

type Config = { game:string; profile:string; values:Record<string,string>; optional:Record<string,boolean>; theme:string; logging:boolean; discordPresence:boolean; setupDone:boolean; reports:''|'on'|'off' }
type Field = { key:string; label:string; hint:string; kind:'select'|'toggle'|'number'|'optional'|'seg'; options?:[string,string][] }
const options=(...vs:string[]):[string,string][]=>vs.map(v=>[v,v.charAt(0).toUpperCase()+v.slice(1)])
const graphics:Field[]=[
 {key:'VOID_ENGINE',label:'Engine',hint:'Native runs the game as a Windows program. Classic is the translation layer: use it for DittoSR.',kind:'seg',options:[['native','Native'],['classic','Classic']]},
 {key:'VOID_SHADER_MODEL',label:'Shader model',hint:'Automatic uses the highest model your card and driver run. On NVIDIA, 6.10 needs developer driver 635.05. 6.7 to 6.9 run the same shader code as 6.6.',kind:'select',options:[['auto','Automatic'],['6.6','6.6'],['6.7','6.7'],['6.8','6.8'],['6.9','6.9'],['6.10','6.10']]},
 {key:'profile',label:'Console profile',hint:'Which console the game thinks it runs on.',kind:'seg',options:[['series-s','Series S'],['series-x','Series X']]},
 {key:'LARP_RESOLUTION',label:'Resolution',hint:'The final size on screen.',kind:'select',options:[['1280x720','1280 × 720'],['1600x900','1600 × 900'],['1920x1080','1920 × 1080'],['1920x1200','1920 × 1200'],['2560x1080','2560 × 1080'],['2560x1440','2560 × 1440'],['2560x1600','2560 × 1600'],['3440x1440','3440 × 1440'],['3840x2160','3840 × 2160']]},
 {key:'LARP_DISPLAY_MODE',label:'Display mode',hint:'How the game window looks.',kind:'seg',options:options('borderless','windowed')},
 {key:'LARP_FRAME_RATE',label:'Frame rate cap',hint:'The highest frame rate the game asks for.',kind:'seg',options:[['30','30'],['60','60'],['unlimited','Unlimited']]},
 {key:'LARP_UPSCALER',label:'Upscaler',hint:'Can also be switched live in F10 where supported.',kind:'seg',options:[['dlss','DLSS'],['fsr','FSR'],['dittosr','DittoSR'],['off','Game\'s own']]},
 {key:'LARP_UPSCALER_SCALE',label:'Render scale',hint:'The size the game renders at before upscaling.',kind:'select',options:options('native','ultra quality','quality','balanced','performance','ultra performance')},
 {key:'LARP_DLSS_PRESET',label:'DLSS preset',hint:'The model DLSS uses. K suits Quality and Balanced, L suits Ultra performance, M suits Performance.',kind:'select',options:options('J','K','L','M')},
 {key:'LARP_FRAME_GENERATOR',label:'Frame generator',hint:'Off turns frame generation off.',kind:'select',options:[['off','Off'],['dlss','DLSS'],['fsr','FSR'],['mvfg','MVFG'],['ditto','DittoSR']]},
 {key:'LARP_FRAME_GENERATION',label:'Multiplier',hint:'FSR and DittoSR go up to 2×, MVFG up to 6×. DLSS needs an RTX 40 or newer, or the MFG Unlocker, which goes up to 6× on RTX 20 and newer.',kind:'select',options:[['off','Off'],['2x','2×'],['3x','3×'],['4x','4×'],['5x','5×'],['6x','6×']]},
 {key:'LARP_FG_BACKEND',label:'DLSS backend',hint:'How DLSS frame generation is connected.',kind:'select',options:[['streamline','Streamline']]},
 {key:'LARP_FG_CAMERA',label:'Projection camera fallback',hint:'Optional camera fallback for generated frames.',kind:'optional'},
 {key:'LARP_SKIP_INTRO',label:'Skip intro',hint:'Skips the opening movies.',kind:'toggle'},
 {key:'LARP_PERF_OVERLAY',label:'Performance panel at start',hint:'The F9 panel. Small is one line with the frame rate, medium adds a graph, GPU and memory use. F9 changes it in the game.',kind:'seg',options:[['off','Off'],['mini','Small'],['medium','Medium']]},
]
const performance:Field[]=[
 {key:'LARP_REFLEX',label:'NVIDIA Reflex',hint:'Lowers input delay. Boost also asks for higher clocks and can use more power. Can be changed live in F10.',kind:'select',options:[['off','Off'],['on','Low Latency'],['boost','Boost']]},
 {key:'LARP_REFLEX_SLEEP',label:'Reflex pre-tick sleep',hint:'Advanced. Boost always has this on while playing.',kind:'toggle'},
 {key:'LARP_SUBRENDER_WORKERS',label:'Subrender workers',hint:'CPU workers that record render commands. The default is 8.',kind:'select',options:options('5','6','7','8')},
 {key:'LARP_PRELOAD_THREADS',label:'Shader compile workers',hint:'Automatic adjusts to your CPU and RAM. A number is the most it may use.',kind:'select',options:[['auto','Automatic'],...options('2','4','6','8','12','16','24')]},
 {key:'VOID_NATIVE_MEMORY',label:'Card memory',hint:'Native only. Automatic writes straight into the card\'s memory if Resizable BAR is on, and copies if it isn\'t. Copies always works but is usually slower. Try it if Native runs at only a few FPS.',kind:'seg',options:[['auto','Automatic'],['copies','Copies']]},
 {key:'VOID_PIPELINE_STARTUP',label:'Shader startup',hint:'Full prepares known shaders before you play.',kind:'select',options:[['full','Full'],['progressive','Demand-first']]},
 {key:'LARP_RAM_PRIORITY',label:'RAM priority',hint:'Batch RAM priority override (0 only).',kind:'select',options:[['0','0']]},
 {key:'LARP_GPU_DETILE',label:'GPU detile',hint:'Converts tiled textures on the graphics card.',kind:'toggle'},
 {key:'LARP_INPLACE',label:'In-place copies',hint:'Fewer temporary copies.',kind:'toggle'},
 {key:'LARP_HEAP_AHEAD',label:'Heap Ahead',hint:'Prepares the view heap before rendering.',kind:'toggle'},
 {key:'LARP_RECOMP',label:'Recompilation',hint:'Batch recompilation override.',kind:'toggle'},
 {key:'LARP_DESCRIPTOR_STRIPES',label:'Descriptor stripes',hint:'Splits descriptor work into parts.',kind:'optional'},
 {key:'LARP_COPY_MEMO',label:'Copy memoization',hint:'Reuses copy calculations.',kind:'optional'},
 {key:'LARP_TEXTURE_AT_CACHE',label:'Texture AT cache',hint:'Caches texture address translation.',kind:'optional'},
 {key:'LARP_WAIT_SPIN_US',label:'Wait spin',hint:'Spins for 50 µs before sleeping.',kind:'optional'},
 {key:'LARP_TILE_QUEUE',label:'Separate tile mapping queue',hint:'NVIDIA only. Maps memory beside rendering, not between render commands. The image stays the same.',kind:'optional'},
]
const themes=[['black-hole','Black Hole'],['nebula','Purple Nebula'],['pulsar','Cyan Pulsar'],['supernova','Red Eclipse'],['event-horizon','Golden Quasar'],['aurora','Emerald Aurora']] as [string,string][]
const tabs=['Play','Settings','Controls','Mods','Phone','Files','Benchmark','Console'] as const
// Where each setting is shown. One that is missing here goes to Experimental.
const groups:Record<string,{note:string;keys:string[]}>={
 Display:{note:'What you see on screen.',keys:['VOID_ENGINE','LARP_RESOLUTION','LARP_DISPLAY_MODE','LARP_FRAME_RATE','profile','LARP_SKIP_INTRO','LARP_PERF_OVERLAY']},
 'Screen Effects':{note:'What the game puts over the picture, and its light and shadows.',keys:[]},
 'Upscaling & Frame Gen':{note:'Render smaller, show it sharp, and add frames between the real ones.',keys:['LARP_UPSCALER','LARP_UPSCALER_SCALE','LARP_DLSS_PRESET','LARP_FRAME_GENERATOR','LARP_FRAME_GENERATION','LARP_FG_BACKEND','LARP_FG_CAMERA']},
 Performance:{note:'Input delay, and what costs frame rate.',keys:['LARP_REFLEX','VOID_NATIVE_MEMORY','LARP_REFLEX_SLEEP']},
 'CPU and shaders':{note:'How VOID prepares and records work.',keys:['VOID_SHADER_MODEL','VOID_PIPELINE_STARTUP','LARP_PRELOAD_THREADS','LARP_SUBRENDER_WORKERS','LARP_GPU_DETILE']},
 Experimental:{note:'Untested. Change one at a time, and put it back if the game breaks.',keys:[]},
 Launcher:{note:'VOID itself.',keys:[]},
}
const allFields=[...graphics,...performance]
// The headings within a tab.
const partOf=(k:string)=>['LARP_UPSCALER','LARP_UPSCALER_SCALE','LARP_DLSS_PRESET'].includes(k)?'Upscaling':/^LARP_(FRAME_GENERAT|FG_)/.test(k)?'Frame generation':undefined
const placed=new Set(Object.values(groups).flatMap(g=>g.keys))
groups.Experimental.keys=allFields.map(f=>f.key).filter(k=>!placed.has(k))
const fieldOf=(k:string)=>allFields.find(f=>f.key===k)!
// What only the Classic engine has. It is shown for both, as in the game's F10 menu, and kept for Classic.
const classicKeys=new Set(['VOID_SHADER_MODEL','VOID_PIPELINE_STARTUP','LARP_FG_BACKEND','LARP_FG_CAMERA','LARP_REFLEX_SLEEP','LARP_RAM_PRIORITY','LARP_GPU_DETILE','LARP_INPLACE','LARP_HEAP_AHEAD','LARP_RECOMP','LARP_DESCRIPTOR_STRIPES','LARP_COPY_MEMO','LARP_TEXTURE_AT_CACHE','LARP_WAIT_SPIN_US','LARP_TILE_QUEUE'])
const classicChoices=new Set(['LARP_UPSCALER=dittosr','LARP_FRAME_GENERATOR=ditto','LARP_RESOLUTION=1600x900','LARP_RESOLUTION=2560x1080'])
// The game's own options (engine-options.json). Each engine keeps them in its own settings file, where its F10 menu writes them too.
type Option={key:string;classic:string;tab:string;section:string;label:string;hint:string;kind:string;values:string[];names:string[];default:string;rest:string;start:boolean}
const gameOptions=engineOptions as Option[]
// What is chosen and is not the default.
let optionValues:Record<string,string>={}
async function refreshOptions(){try{optionValues=await invoke<Record<string,string>>('options_list',{native:native()})??{}}catch(e){optionValues={};message=String(e)}}
const native=()=>config.values.VOID_ENGINE!=='classic'
const notHere=(f:Field,choice:string)=>native()&&classicChoices.has(`${f.key}=${choice}`)
const hintOf=(f:Field)=>native()&&classicKeys.has(f.key)?`${f.hint} Classic engine only.`:f.hint
const groupNames=()=>Object.keys(groups)
const quickKeys=['VOID_ENGINE','LARP_UPSCALER','LARP_UPSCALER_SCALE','LARP_RESOLUTION','LARP_FRAME_RATE','LARP_REFLEX','profile']
const quickIcons:Record<string,string>={VOID_ENGINE:icons.engine,LARP_UPSCALER:icons.upscaler,LARP_UPSCALER_SCALE:icons.pixels,LARP_RESOLUTION:icons.screen,LARP_FRAME_RATE:icons.gauge,LARP_REFLEX:icons.bolt,profile:icons.pad}
let openField='',settingsQuery='',padOpen:number|null=null
let config:Config, initial:Config, tab='Play', category='Display', running=false, valid=false, busy=false, message='', logs:string[]=[]
let consoleAutoScroll=true, consoleScrollTop=0
const CONSOLE_RENDER_LIMIT=8000
let mfgInstalled=false, mfgInstalling=false
type UpdateNotice={version:string;available:boolean}
type UpdateInfo=UpdateNotice & {commit:string}
let runtimeReady=false
let updateInfo:UpdateNotice|null=null, updateChecking=false, updateMessage='Not checked yet'
function updateChrome(){
 const disabled=busy||running||updateChecking,news=!!updateInfo?.available;
 const text=updateChecking?'Checking…':updateInfo?.available?(runtimeReady?'Update to ':'Install ')+updateInfo.version:'Check for updates';
 document.querySelectorAll<HTMLButtonElement>('button[data-action="update"]').forEach(b=>{b.disabled=disabled;b.textContent=text});
 document.querySelectorAll<HTMLButtonElement>('button[data-action="version-install"]').forEach(b=>{b.disabled=disabled});
 const pill=document.getElementById('version-pill');if(pill){pill.classList.toggle('news',news);pill.title=news?updateMessage:'Updates and releases'}
 document.querySelectorAll('.update-note').forEach(x=>x.textContent=updateChecking?'Checking GitHub…':updateMessage)
}
type PublishedRelease={version:string;installable:boolean;reason:string;current:boolean}
function closeVersions(){document.getElementById('versions')?.remove();document.getElementById('version-pill')?.setAttribute('aria-expanded','false')}
async function showVersions(){
 if(running||busy){message=running?'Stop the game first to change the version.':'Wait until the current job is done.';chrome();return}
 closeVersions();
 const box=document.createElement('section');box.id='versions';box.setAttribute('aria-label','Version');
 box.innerHTML=`<div class="split"><div><h2>VOID ${VERSION}</h2><p class="note update-note"></p></div><button class="bt pri" data-action="update"></button></div><div class="releases"><h3>Choose a release</h3><div id="release-rows"><p class="note">Getting the releases from GitHub…</p></div></div><p class="note">Saves and settings stay when you change version. Older releases may not have this menu.</p><div class="links"><button class="bt" data-action="github">GitHub</button><button class="bt" data-action="support">Buy me a joint</button><img src="/by-rabz.png" alt="by Rabz"></div>`;
 app.append(box);document.getElementById('version-pill')?.setAttribute('aria-expanded','true');updateChrome();
 const rows=box.querySelector('#release-rows')!;
 try{
  const list=await invoke<PublishedRelease[]>('release_list');if(!box.isConnected)return;
  const row=(name:string,note:string,button:string)=>`<div class="release"><b>${esc(name)}</b><span class="note">${esc(note)}</span>${button}</div>`;
  rows.innerHTML=(list.some(r=>r.current)?'':row(VERSION,'Installed, not on GitHub',''))+list.map(r=>row(r.version,r.current?'Installed':r.installable?'':r.reason||'Can’t be installed from here',r.installable?`<button class="bt" data-action="version-install" data-version="${esc(r.version)}">${r.current?'Reinstall':'Install'}</button>`:'')).join('');
 }catch(e){if(box.isConnected)rows.innerHTML=`<p class="note">The release list did not load. ${esc(e)}</p>`}
 updateChrome()
}
document.addEventListener('pointerdown',e=>{
 const t=e.target as Element;
 if(document.getElementById('versions')&&!t.closest('#versions,[data-action="versions"]'))closeVersions();
 if(tab==='Play'&&openField&&!t.closest('.pop,.quick')){openField='';pane()}
});
document.addEventListener('keydown',e=>{
 if(e.key!=='Escape'||captureKey)return;
 if(document.getElementById('versions'))closeVersions();else if(tab==='Benchmark'&&bench.escape())return;else if(openField||padOpen!==null){openField='';padOpen=null;pane()}
});
async function installVersion(version=''){
 if(running||busy||updateChecking)return;
 if(!version)return;
 if(!await ask('Replace this version with VOID '+version+' from GitHub? The launcher will restart. Older releases may lack the version picker or newer settings.',{title:'Switch VOID version',kind:'warning'}))return;
 busy=true;chrome();try{const p=await invoke<UpdateInfo>('release_plan',{version,latest:false});if(!runtimeReady||await persist())await invoke('update_install',{version:p.version,commit:p.commit})}finally{busy=false;chrome()}
}
// First start: this version again, with the files it needs.
async function installRuntime(){
 if(running||busy)return;
 const say=(text:string)=>{const x=document.getElementById('bootstrap-status');if(x)x.textContent=text};
 busy=true;chrome();document.querySelectorAll<HTMLButtonElement>('.first-run-card button').forEach(b=>b.disabled=true);say('Starting the download…');
 try{const p=await invoke<UpdateInfo>('release_plan',{version:VERSION,latest:false});await invoke('update_install',{version:p.version,commit:p.commit})}
 catch(e){say(/404|not found/i.test(String(e))?`VOID ${VERSION} is not on GitHub. Choose another version.`:`The download did not start. ${e}`);document.querySelectorAll<HTMLButtonElement>('.first-run-card button').forEach(b=>b.disabled=false)}
 finally{busy=false;chrome()}
}
async function checkUpdate(){
 if(updateChecking)return;
 updateChecking=true;updateChrome()
 try{
  updateInfo=await invoke<UpdateNotice>('update_check')
  updateMessage=updateInfo.available?'VOID '+updateInfo.version+' is available':'No newer version. The latest release is '+updateInfo.version
 }catch(e){
  updateInfo=null;updateMessage='Could not reach GitHub'
  addLog('[VOID] GitHub update check unavailable. Continuing with the local build. '+String(e))
 }finally{updateChecking=false;updateChrome()}
}
let autoRunning=false
let saveChain:Promise<unknown>=Promise.resolve()
const app=document.querySelector<HTMLDivElement>('#app')!
const el=(id:string)=>document.getElementById(id)!
const esc=(v:unknown)=>String(v??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!))
function value(f:Field){return f.key==='profile'?config.profile:config.values[f.key]??''}
const renderScales:Record<string,number>={quality:2/3,balanced:0.58,performance:0.5,'ultra performance':1/3,native:1,'ultra quality':0.77}
function renderSize(mode:string){const [w,h]=(config.values.LARP_RESOLUTION||'2560x1440').split('x').map(Number);const ratio=renderScales[mode];if(!ratio||!w||!h)return '';const side=(v:number)=>Math.max(1,Math.min(Math.floor(v/16),Math.floor(v*ratio/16+0.5)))*16;return `${side(w)} × ${side(h)}`}
// The game's own upscaler draws at two thirds of the resolution, unless its render scale is set.
function ownSize(){const res=config.values.LARP_RESOLUTION||'2560x1440',[w,h]=res.split('x').map(Number),[of,whole]=(optionValues.scaling_mode||'2/3').split('/').map(Number);return w&&h&&of&&whole?` (${Math.floor(w*of/whole)}x${Math.floor(h*of/whole)} > ${res})`:''}
function optionLabel(f:Field,a:string,b:string){return f.key==='LARP_UPSCALER'&&a==='off'?b+ownSize():f.key==='LARP_UPSCALER_SCALE'?`${b} · ${renderSize(a)}`:b}
function choices(f:Field):[string,string][]{const v=value(f);return [...f.options!,...(!f.options!.some(x=>x[0]===v)&&v?[[v,v] as [string,string]]:[])]}
function shown(f:Field,short=false){const v=value(f),c=choices(f).find(x=>x[0]===v);return c?short?c[1]:optionLabel(f,c[0],c[1]):'Not set'}
function fieldLocked(f:Field){return running||busy||(f.key==='LARP_FRAME_GENERATION'&&config.values.LARP_FRAME_GENERATOR==='off')}
function choiceButtons(f:Field,cls:string){const v=value(f),off=fieldLocked(f)?'disabled':'';return choices(f).map(([a,b])=>`<button class="${cls}" data-key="${esc(f.key)}" data-value="${esc(a)}" aria-pressed="${a===v}" ${notHere(f,a)?'disabled title="Classic engine only"':off}>${esc(optionLabel(f,a,b))}</button>`).join('')}
const inOneRow=(f:Field)=>choices(f).length<6&&choices(f).map(x=>x[1]).join('').length<30&&f.key!=='LARP_UPSCALER_SCALE'
function toggle(label:string,attributes:string,on:boolean,off=false){return `<label class="tg"><input type="checkbox" aria-label="${esc(label)}" ${attributes} ${on?'checked':''} ${off?'disabled':''}><span></span></label>`}
function rowHtml(label:string,hint:string,control:string,below=''){return `<div class="row"><div><div class="name">${esc(label)}</div><div class="hint">${hint}</div></div><div class="ctl">${control}</div>${below}</div>`}
function row(f:Field){
 if(f.kind==='toggle'||f.kind==='optional')return rowHtml(f.label,esc(hintOf(f)),toggle(f.label,`data-field="${esc(f.key)}"`,f.kind==='optional'?!!config.optional[f.key]:value(f)==='1',running||busy));
 if(inOneRow(f))return rowHtml(f.label,esc(hintOf(f)),`<div class="seg" role="group" aria-label="${esc(f.label)}">${choiceButtons(f,'op')}</div>`);
 const on=openField===f.key,text=f.key==='VOID_SHADER_MODEL'&&value(f)==='auto'&&smNow?`Automatic, ${smNow}`:shown(f);
 return rowHtml(f.label,esc(hintOf(f)),`<button class="bt" data-action="open-field" data-open="${esc(f.key)}" aria-expanded="${on}" ${fieldLocked(f)?'disabled':''}>${esc(text)}</button>`,on?`<div class="chips">${choiceButtons(f,'bt')}</div>`:'')
}
const optionName=(o:Option,v:string)=>v===''?'Default':o.names[o.values.indexOf(v)]??v
function optionRow(o:Option){
 const usual=o.default,chosen=optionValues[o.key]??'',v=chosen||usual,off=running||busy,dis=off?'disabled':'',hint=esc(!native()&&!o.classic?`${o.hint} Native engine only.`:o.hint);
 if(o.kind==='switch')return rowHtml(o.label,hint,toggle(o.label,`data-option-switch="${o.key}"`,v!==o.values[0],off));
 if(o.kind==='slider')return rowHtml(o.label,hint,`${chosen?`<button class="undo" data-option="${o.key}" data-value="" aria-label="Reset ${esc(o.label)}" title="Back to ${esc(optionName(o,usual))}" ${dis}>${icons.revert}</button>`:''}<span class="slide"><input type="range" data-option-slider="${o.key}" min="0" max="${o.values.length-1}" step="1" value="${Math.max(0,o.values.indexOf(v||o.rest))}" aria-label="${esc(o.label)}" aria-valuetext="${esc(optionName(o,v))}" ${dis}><output>${esc(optionName(o,v))}</output></span>`);
 const list:[string,string][]=[...(usual?[]:[['','Default'] as [string,string]]),...o.values.map((x,i)=>[x,o.names[i]] as [string,string]),...(v&&!o.values.includes(v)?[[v,v] as [string,string]]:[])];
 const buttons=(cls:string)=>list.map(([a,b])=>`<button class="${cls}" data-option="${o.key}" data-value="${esc(a)}" aria-pressed="${a===v}" ${dis}>${esc(b)}</button>`).join('');
 if(list.length<6&&list.map(x=>x[1]).join('').length<30)return rowHtml(o.label,hint,`<div class="seg" role="group" aria-label="${esc(o.label)}">${buttons('op')}</div>`);
 const on=openField===o.key;
 return rowHtml(o.label,hint,`<button class="bt" data-action="open-field" data-open="${o.key}" aria-expanded="${on}" ${dis}>${esc(optionName(o,v))}</button>`,on?`<div class="chips">${buttons('bt')}</div>`:'')
}
let optionChain:Promise<unknown>=Promise.resolve()
async function setOption(key:string,v:string){
 const o=gameOptions.find(x=>x.key===key);if(!o||running||busy){pane();return}
 if(v===''||v===o.default)delete optionValues[key];else optionValues[key]=v;
 message='';pane();
 const done=optionChain.then(()=>invoke('options_set',{key,value:v}));optionChain=done.catch(()=>{});
 try{await done}catch(e){await refreshOptions();message=String(e);pane()}
}
let smNow=localStorage.getItem('void.shader-model')||'';
function setSmNow(v:string){smNow=v;localStorage.setItem('void.shader-model',v)}
// Any choice but 6.10, which has its own driver steps. A model the card does not run goes back to Automatic.
async function selectModel(v:string){
 if(running||busy)return;
 config.values.VOID_SHADER_MODEL=v;await persist();
 if(!runtimeReady){pane();return}
 busy=true;message='Checking shader model…';pane();
 try{const [model,info]=await invoke<[string,string]>('shader_model_check',{model:v});setSmNow(model);message=info;addLog('[VOID] '+info);if(v==='auto'&&info.includes('developer driver')&&await ask(info+'\n\nOpen the official NVIDIA 635.05 developer driver download? Sign in to your developer account, install the driver, restart Windows and choose Automatic again.',{title:'SM 6.10 — Driver update required',kind:'info',okLabel:'Download driver',cancelLabel:`Use SM ${model}`}))await invoke('open_sm610_driver')}
 catch(e){message=String(e);addLog('[VOID] '+message);if(v!=='auto'){config.values.VOID_SHADER_MODEL='auto';await persist();await dialogMessage(message,{title:`Shader model ${v}`,kind:'warning'})}}
 finally{busy=false;pane()}
}
// The heap the NVIDIA driver has for both engines (the smaller one), in MB: 0 not set, null no NVIDIA driver or not read yet.
let heapMb:number|null=null;
async function refreshHeap(){try{heapMb=await invoke<number|null>('heap_status')}catch{heapMb=null}}
const heapSmall=()=>heapMb!==null&&heapMb<2048
const heapText=()=>`${heapMb?`Your NVIDIA driver keeps ${heapMb} MB for compiled shaders.`:'Your NVIDIA driver still uses its small default space for compiled shaders.'} VOID needs 2048 MB. With less, the game can crash.`
// Sets it for both engines. True: the driver has it now.
async function setHeap(){
 if(running||busy)return false;
 const say=(text:string)=>{const x=document.getElementById('heap-status');if(x)x.textContent=text};
 const cards=()=>document.querySelectorAll<HTMLButtonElement>('.first-run-card button');
 busy=true;chrome();cards().forEach(b=>b.disabled=true);say('Waiting for Windows to ask for permission…');
 try{message=await invoke<string>('heap2048');await refreshHeap();if(heapSmall())throw new Error('The driver did not keep the change.');return true}
 catch(e){say(`It was not set. Choose Yes when Windows asks for permission. ${e}`);return false}
 finally{busy=false;cards().forEach(b=>b.disabled=false);chrome()}
}
// At every start of the launcher until it is set.
function showHeap(){
 if(!heapSmall()||running||looking()||document.getElementById('first-run')||document.getElementById('heap-popup'))return;
 const wrap=document.createElement('div');wrap.id='heap-popup';wrap.className='first-run-shade';
 wrap.innerHTML=`<section class="first-run-card" role="alertdialog" aria-modal="true" aria-labelledby="heap-title"><div class="step">NVIDIA driver</div><h2 id="heap-title">Set the shader heap to 2048 MB</h2><p>${heapText()} Windows will ask for permission once.</p><p id="heap-status" class="setup-path" role="status"></p><button class="bt pri" data-action="heap-set">Set 2048 MB</button><button class="bt" data-action="heap-later">Not now</button></section>`;
 app.append(wrap);wrap.querySelector<HTMLButtonElement>('button')?.focus()
}
function heapControl(){
 const set=heapMb!==null&&heapMb>=2048;
 return `${set?`<span class="set" role="status"><svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22"><circle cx="11" cy="11" r="11" fill="#4fd08a"/><path d="M6 11.4l3.4 3.4L16 8" fill="none" stroke="#04130b" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>${heapMb} MB is set</span>`:''}${heapMb===2048?'':`<button class="bt" data-action="heap2048" ${running||busy?'disabled':''}>Set 2048 MB</button>`}`
}
async function selectSm610(){
 if(running||busy)return;
 busy=true;pane();
 try{
  const nvidia=await invoke<boolean>('sm610_nvidia');
  if(nvidia){
   const ready=await ask('SM 6.10 currently requires a compatible NVIDIA developer driver on NVIDIA GPUs.\n\n1. Create or sign in to a free NVIDIA Developer account.\n2. Download NVIDIA driver 635.05 using the official link.\n3. Install the driver, restart Windows, and select SM 6.10 again.\n\nHave you already signed in and installed the compatible driver?',{title:'SM 6.10 — NVIDIA driver requirements',kind:'warning',okLabel:'Yes, driver installed',cancelLabel:'Not yet'});
   if(!ready){
    if(await ask('Open the official NVIDIA 635.05 developer driver download? Sign in to your NVIDIA Developer account first if requested. Install the driver, restart Windows, then enable SM 6.10 again.',{title:'Download NVIDIA developer driver',kind:'info',okLabel:'Open download',cancelLabel:'Later'}))await invoke('open_sm610_driver');
    config.values.VOID_SHADER_MODEL='auto';await persist();return;
   }
  }
  config.values.VOID_SHADER_MODEL='6.10';await persist();
 }catch(e){message=String(e);config.values.VOID_SHADER_MODEL='auto';await persist();return}
 finally{busy=false;pane()}
 if(runtimeReady)await checkSm610()
}
async function checkSm610(){
 if(running||busy||!runtimeReady)return;
 busy=true;message='Checking SM 6.10…';pane();
 try{message=await invoke<string>('prepare_sm610');if(config.values.VOID_SHADER_MODEL!=='6.6')setSmNow('6.10');addLog('[VOID] '+message)}
 catch(e){message=String(e);addLog('[VOID] '+message);config.values.VOID_SHADER_MODEL='auto';await persist();if(message.includes('NVIDIA')&&message.includes('SM 6.10 is not exposed')){if(await ask(message+'\n\nOpen the official NVIDIA 635.05 developer driver download? Sign in to your developer account, install the driver, restart Windows and enable SM 6.10 again.',{title:'SM 6.10 — Driver update required',kind:'warning',okLabel:'Download driver',cancelLabel:'Use Automatic'}))await invoke('open_sm610_driver')}else await dialogMessage(message,{title:'SM 6.10 compatibility',kind:'warning'})}
 finally{busy=false;pane()}
}
function sm610Row(){return rowHtml('SM 6.10 files',`Gets the files from Microsoft, then checks your card and driver for 6.10. <a href="https://devblogs.microsoft.com/directx/agility-sdk-1-621-retail-and-shader-model-6-10/" target="_blank" rel="noopener">Supported drivers and cards</a>`,`<button class="bt" data-action="prepare-sm610" ${running||busy||!runtimeReady?'disabled':''}>Install and check</button>`)}
function mfgRows(){const on=config.values.LARP_MFG_UNLOCKER==='1';return rowHtml('MFG Unlocker',`Experimental extension for RTX cards, v1.7.3. It does not raise the real frame rate.`,`<button class="bt" data-action="install-mfg" ${running||busy||mfgInstalling||mfgInstalled?'disabled':''}>${mfgInstalling?'Installing…':mfgInstalled?'Installed':'Install'}</button>`)+rowHtml('Use MFG Unlocker','Loads when the game starts. On RTX 20 and 30 cards it may conflict with DLSS upscaling.',toggle('Use MFG Unlocker','data-field="LARP_MFG_UNLOCKER"',on,running||busy||(!mfgInstalled&&!on)))}
let hardware:{cpu?:string;cores?:number;threads?:number;ram?:number;gpu?:string[];nv?:string[]}={};
function hardwareText(){const nv=hardware.nv?.[0]?.match(/^(.*),\s*(\d+)$/);return [nv?`${nv[1]}, ${Math.round(Number(nv[2])/1024)} GB`:hardware.gpu?.join(' / '),hardware.cpu,hardware.ram?`${Math.round(hardware.ram/1073741824)} GB RAM`:''].filter(Boolean).join(' · ')||'Looking up your hardware…'}
let hole:Hole|null=null
function renderPlay(){
 const ready=valid&&runtimeReady,off=busy||(!running&&!ready);
 const head=warming?'Warming shaders':running?'Now playing':ready?'Ready to play':'Set up VOID';
 const sub=warming?warmOnly?'You can play when this is done. Stop keeps what is ready.':'The game starts when this is done. Stop keeps what is ready.':running?'Press F10 in the game to change settings live.':ready?'Game folder and runtime are set. Settings apply when the game starts.':runtimeReady?'Choose the folder with game_scarlett_master.exe.':'The VOID runtime is not installed yet.';
 const keys=quickKeys.filter(k=>k!=='LARP_UPSCALER_SCALE'||config.values.LARP_UPSCALER!=='off'),pop=keys.indexOf(openField);
 return `<div class="hero"><h1>${head}</h1><p>${sub}</p><div class="line">${runtimeReady?valid?'<button class="bt" data-tab="Files">Game folder</button>':'<button class="bt pri" data-action="browse">Choose game folder</button>':'<button class="bt pri" data-action="setup-again">Install runtime</button>'}<button class="bt" data-action="warm-cache" ${running||busy||!ready?'disabled':''}>Warm shader cache</button></div></div>
<button class="hz" data-action="launch" ${off?'disabled':''}><svg aria-hidden="true" viewBox="0 0 46 46" fill="currentColor"><path d="${running?'M9 9h28v28H9z':'M12 5.5 40 23 12 40.5z'}"/></svg>${running?'Stop':'Play'}</button>
<img class="by" src="/by-rabz.png" alt="by Rabz" draggable="false">
<div class="strip">${keys.map((k,i)=>{const f=fieldOf(k);return `<div class="cell">${i===pop?`<div class="pop${i>4?' end':''}">${choiceButtons(f,'op')}</div>`:''}<button class="quick" data-action="open-field" data-open="${k}" aria-expanded="${i===pop}">${quickIcons[k]??''}<span>${esc(f.label)}</span><b>${esc(shown(f,true))}</b></button></div>`}).join('')}</div>`
}
type ControlBinding={aim_sensitivity?:number;camera_recenter:boolean;camera_recenter_delay:number;keyboard_driving:boolean;profile:string;key:string;label:string;description:string;binding:string;default_binding:string}
let controlRows:ControlBinding[]=[],controlError='',captureKey:string|null=null,controlLoading=false
function cancelBinding(){captureKey=null}
async function refreshControls(){controlLoading=true;controlError='';if(tab==='Controls')pane();try{controlRows=await invoke<ControlBinding[]>('controls_list')}catch(e){controlError=String(e)}finally{controlLoading=false;if(tab==='Controls')pane()}}
let controlContext='foot';
function controlInContext(k:string){
 const vehicle=['handbrake','horn','radio_wheel','headlights'], puzzle=['left_stick_drag','right_stick_drag','right_stick_mouse'];
 if(k.startsWith('flight_'))return controlContext==='flight';
 if(vehicle.includes(k))return controlContext==='drive';
 if(puzzle.includes(k))return controlContext==='puzzle';
 if(['menu','pause','map','confirm','cancel','view','dpad_up','dpad_down','dpad_left','dpad_right'].includes(k))return true;
 if(controlContext==='foot')return true;
 if(controlContext==='drive')return ['move_up','move_down','move_left','move_right','enter_vehicle','look_behind','shoot_key','aim_key'].includes(k);
 return false;
}
function controlDiagram(){
 const named=controlRows.filter(r=>controlInContext(r.key)).map(r=>({label:r.label.replace(/ \([^)]*\)/g,''),binding:r.binding}));
 named.push({label:'VOID overlay',binding:'F9'},{label:'VOID settings',binding:'F10'});
 if(controlContext==='foot')named.push({label:'Shoot',binding:'Mouse1'},{label:'Aim',binding:'Mouse2'});
 else if(controlContext==='drive'){if(controlRows[0]?.keyboard_driving)named.push({label:'Vehicle fire',binding:'Mouse1'});else named.push({label:'Accelerate',binding:'Mouse1'},{label:'Brake',binding:'Mouse2'});}
 else if(controlContext==='flight')named.push({label:'Throttle up',binding:'Mouse1'},{label:'Throttle down',binding:'Mouse2'});
 const active=new Set(named.flatMap(r=>r.binding.split(',').map(k=>k.trim().toLowerCase())));
 const keyRows:[string,number][][]=[
 [['Esc',1],...Array.from({length:12},(_,i):[string,number]=>['F'+(i+1),1])],
 [...['Grave','1','2','3','4','5','6','7','8','9','0','Minus','Equals'].map((k):[string,number]=>[k,1]),['Backspace',2]],
 [['Tab',1.5],...Array.from('QWERTYUIOP',(k):[string,number]=>[k,1]),['LBracket',1],['RBracket',1],['Backslash',1.5]],
 [['CapsLock',1.8],...Array.from('ASDFGHJKL',(k):[string,number]=>[k,1]),['Semicolon',1],['Quote',1],['Enter',2.2]],
 [['Shift',2.3],...Array.from('ZXCVBNM',(k):[string,number]=>[k,1]),['Comma',1],['Period',1],['Slash',1],['Shift',2.7]],
 [['Ctrl',1.5],['Win',1.2],['Alt',1.3],['Space',7],['Alt',1.3],['Win',1.2],['Ctrl',1.5]]
 ];
 const labels:Record<string,string>={Mouse1:'L',Mouse2:'R',Mouse3:'',Mouse4:'4',Mouse5:'5',Backspace:'Back',CapsLock:'Caps',LBracket:'[',RBracket:']',Backslash:'\\',Semicolon:';',Quote:"'",Grave:'`',Minus:'-',Equals:'=',Comma:',',Period:'.',Slash:'/'};
 let shapes='';
 const rect=(k:string,x:number,y:number,w:number,h:number)=>{shapes+=`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="3" fill="${active.has(k.toLowerCase())?'#454a4e':'#202326'}" stroke="#53585d"/><text x="${x+w/2}" y="${y+h/2+3}" text-anchor="middle" font-size="10" fill="#e4e6e8">${esc(labels[k]??k)}</text>`};
 keyRows.forEach((row,i)=>{let x=30;for(const [k,w] of row){rect(k,x,12+i*31,w*35-3,28);x+=w*35}});
 [['Up',606,136],['Left',571,167],['Down',606,167],['Right',641,167]].forEach(([k,x,y])=>rect(String(k),Number(x),Number(y),32,28));
 shapes+='<rect x="712" y="24" width="74" height="142" rx="37" fill="#262a2e" stroke="#687078"/>';
 [['Mouse1',717,36,30,47],['Mouse2',751,36,30,47],['Mouse3',744,37,9,25],['Mouse4',704,87,12,20],['Mouse5',704,111,12,20]].forEach(([k,x,y,w,h])=>rect(String(k),Number(x),Number(y),Number(w),Number(h)));
 const badge=(binding:string)=>binding.split(',').map(k=>k.trim()).filter(Boolean).map(k=>`<span class="control-keycap ${/^(?:\(?unbound\)?|none)$/i.test(k)?'unbound':''}">${esc(k.replace(/^Mouse1$/i,'LMB').replace(/^Mouse2$/i,'RMB').replace(/^\(unbound\)$/i,'Unbound'))}</span>`).join('');
 const group=(rows:typeof named)=>`<div class="control-map-group">${rows.map(r=>`<div class="control-map-row"><span class="control-map-label">${esc(r.label)}</span><span class="control-map-keys">${badge(r.binding)}</span></div>`).join('')}</div>`;
 const split=Math.min(named.length,Math.ceil(named.length/4)*2);
 return `<div class="control-map">${group(named.slice(0,split))}<div class="control-map-device"><svg role="img" aria-label="Keyboard and mouse, bound keys highlighted" viewBox="0 0 810 205" style="width:100%;display:block">${shapes}</svg></div>${group(named.slice(split))}</div>`;
}
const padNames=['Menu','View','A','B','X','Y','D-pad Up','D-pad Down','D-pad Left','D-pad Right','LB','RB','L3','R3','LT','RT'];
let controlDevice="keyboard";
let padMap:number[]=Array.from({length:16},(_,i)=>i);
async function loadPadMap(){padMap=await invoke<number[]>('pad_map',{mapping:null});if(tab==='Controls')pane()}
const padActions=["Pause / Menu", "Camera / View", "Sprint / Handbrake", "Reload / Cancel", "Jump / Melee", "Enter / Exit vehicle", "Phone / Menu up", "Character switch", "Radio / Context", "Interact", "Weapon wheel", "Cover / Vehicle fire", "Crouch / Horn", "Look behind", "Aim / Brake", "Fire / Accelerate"];
const padCoordinates=[[0, 565, 52, "center"], [1, 407, 52, "center"], [2, 785, 315, "right"], [3, 785, 242, "right"], [4, 785, 279, "right"], [5, 785, 206, "right"], [6, 175, 335, "left"], [7, 175, 403, "left"], [8, 175, 369, "left"], [9, 175, 437, "left"], [10, 175, 147, "left"], [11, 785, 147, "right"], [12, 175, 283, "left"], [13, 785, 437, "right"], [14, 175, 118, "left"], [15, 785, 118, "right"]] as const;
function padEditor(){
 const labels=padCoordinates.map(([i,x,y,side])=>`<button class="pl ${side}" style="left:${x/960*100}%;top:${y/552*100}%" aria-label="${padNames[i]}: ${padActions[padMap[i]]}" title="${padNames[i]}: ${padActions[padMap[i]]}" data-action="pad-pick" data-index="${i}" aria-expanded="${padOpen===i}" ${running||busy?'disabled':''}>${padActions[padMap[i]]}</button>`).join('');
 const picker=padOpen===null?'':`<div class="pad-pop"><div class="split"><b>${padNames[padOpen]} does</b><button class="op" data-action="pad-pick">Close</button></div><div class="two">${padActions.map((v,j)=>`<button class="op" data-action="pad-set" data-index="${j}" aria-pressed="${padMap[padOpen!]===j}">${v}</button>`).join('')}</div></div>`;
 return `<div class="pad"><img src="/controller.png" alt="Xbox controller with a line from each button to its action" width="1920" height="1104">${labels}<span class="ax left" style="left:18.229%;top:43.84%">Move / Steer</span><span class="ax" style="left:81.77%;top:71.38%">Look / Camera</span>${picker}</div><p class="note pad-note">Menu shortcuts: View + Menu, or LB + RB + View. Focus: ${padNames[padMap.indexOf(12)]} + ${padNames[padMap.indexOf(13)]}.</p>`
}
async function setPad(i:number,target:number){
 const next=padMap.slice(),other=next.indexOf(target);if(other>=0)next[other]=next[i];next[i]=target;padOpen=null;
 try{padMap=await invoke<number[]>('pad_map',{mapping:next});message='Controller mapping saved'}catch(e){message=String(e)}pane()
}
function keyText(b:string){return /^(?:\(?unbound\)?|none)?$/i.test(b.trim())?'Not set':b}
function renderControls(){
 const pad=controlDevice==='controller',blocked=running||busy||controlLoading,first=controlRows[0],current=first?.profile??'modern';
 const pick=(list:[string,string][],now:string,action:string,cls:string,off=false)=>list.map(([k,l])=>`<button class="${cls}" data-action="${action}" data-control="${k}" aria-pressed="${k===now}" ${off?'disabled':''}>${l}</button>`).join('');
 const note=running?'Stop the game to change this here, or use F10 in the game.':pad?'Click an action beside a button to change it. Applies the next time the game starts.':'Click a key, then press the new one. Esc cancels, Delete clears. Shared with F10 in the game.';
 const head=`<div class="head"><div><h1>Controls</h1><p class="sub">${note}</p></div><div class="seg"><button class="op" data-action="device-controller" aria-pressed="${pad}">Controller</button><button class="op" data-action="device-keyboard" aria-pressed="${!pad}">Keyboard and mouse</button></div></div>`;
 if(pad)return `<div class="page controls">${head}${padEditor()}</div>`;
 const aim=Math.round((first?.aim_sensitivity??1)*100),aimRow=controlContext!=='foot'?'':rowHtml('Aim sensitivity','Mouse speed while you aim a gun on foot. 100% is your normal mouse speed.',`${aim!==100?`<button class="undo" data-action="aim-reset" aria-label="Reset aim sensitivity" title="Back to 100%" ${blocked?'disabled':''}>${icons.revert}</button>`:''}<span class="slide"><input id="aim-sensitivity" type="range" min="10" max="200" step="5" value="${aim}" aria-label="Aim sensitivity" aria-valuetext="${aim}%" ${blocked||!first?'disabled':''}><output>${aim}%</output></span>`);
 const drive=controlContext!=='drive'?'':rowHtml('Keyboard driving','Use the movement keys for gas, brake and reverse.',`<button class="bt" data-action="keyboard-driving" aria-pressed="${!!first?.keyboard_driving}" ${blocked?'disabled':''}>${first?.keyboard_driving?'On':'Off'}</button>`)+rowHtml('Recenter the camera','Moves the camera behind the vehicle when the mouse rests.',`<input id="camera-recenter-delay" type="range" min="0" max="10" step="0.5" value="${first?.camera_recenter_delay??1.5}" aria-label="Recenter delay" ${blocked||!first?.camera_recenter?'disabled':''}><span id="camera-recenter-value">${(first?.camera_recenter_delay??1.5).toFixed(1)} s</span><button class="bt" data-action="camera-recenter" aria-pressed="${!!first?.camera_recenter}" ${blocked?'disabled':''}>${first?.camera_recenter?'On':'Off'}</button>`);
 return `<div class="page controls">${head}<div class="split"><div class="line tight">${pick([['foot','On foot'],['drive','Driving'],['flight','Aircraft'],['puzzle','Puzzles']],controlContext,'control-context','gp')}</div><div class="line tight"><span class="sub">Preset</span>${pick([['classic','Classic PC'],['modern','Standard'],['custom','Custom']],current,'control-profile','gp',blocked)}<button class="gp" data-action="reset-bindings" title="Reset Custom to the Classic PC layout" ${blocked?'disabled':''}>Reset</button></div></div>
${controlError?`<p class="alert" role="alert">${esc(controlError)}</p>`:''}<div class="scroll" data-scroll="keys">${aimRow}${drive}${controlLoading&&!controlRows.length?'<p class="sub">Loading controls…</p>':''}<div class="binds">${controlRows.filter(r=>controlInContext(r.key)).map(r=>`<div class="bind" title="${esc(r.description)}. Default: ${esc(keyText(r.default_binding))}"><span>${esc(r.label)}</span><span class="line tight">${r.binding===r.default_binding?'':`<button class="undo" data-action="reset-binding" data-control="${esc(r.key)}" aria-label="Reset ${esc(r.label)}" title="Back to ${esc(keyText(r.default_binding))}" ${blocked?'disabled':''}>${icons.revert}</button>`}<button class="ky" data-action="bind-control" data-control="${esc(r.key)}" aria-pressed="${captureKey===r.key}" ${blocked?'disabled':''}>${captureKey===r.key?'Press a key':esc(keyText(r.binding))}</button></span></div>`).join('')}</div></div></div>`
}
async function editControl(key:string,action:string,vk:number|null=null){
 if(running||busy)return;cancelBinding();busy=true;controlError='';pane();
 try{controlRows=await invoke<ControlBinding[]>('controls_edit',{key,action,vk});message='Controls saved'}
 catch(e){controlError=String(e);message=controlError}
 finally{busy=false;pane()}
}
function eventVK(e:KeyboardEvent):number|null{
 const c=e.code;if(/^Key[A-Z]$/.test(c))return c.charCodeAt(3);if(/^Digit[0-9]$/.test(c))return c.charCodeAt(5);
 if(/^Numpad[0-9]$/.test(c))return 0x60+Number(c.slice(6));if(/^F(?:[1-6]|8|11|12)$/.test(c))return 0x6f+Number(c.slice(1));
 const map:Record<string,number>={Space:32,ShiftLeft:16,ShiftRight:16,ControlLeft:17,ControlRight:17,AltLeft:18,AltRight:18,Tab:9,Enter:13,NumpadEnter:13,Backspace:8,ArrowLeft:37,ArrowUp:38,ArrowRight:39,ArrowDown:40,CapsLock:20,Insert:45,Home:36,End:35,PageUp:33,PageDown:34,NumpadMultiply:106,NumpadAdd:107,NumpadSubtract:109,NumpadDecimal:110,NumpadDivide:111,Minus:189,Equal:187,Comma:188,Period:190,Slash:191,Semicolon:186,BracketLeft:219,BracketRight:221,Backslash:220,Backquote:192,Quote:222};
 return map[c]??null
}
document.addEventListener('keydown',e=>{
 if(!captureKey||tab!=='Controls'||running||busy)return;
 e.preventDefault();e.stopImmediatePropagation();if(e.repeat)return;
 const k=captureKey;if(e.code==='Escape'){cancelBinding();pane();return}if(e.code==='Delete'){void editControl(k,'clear');return}
 const vk=eventVK(e);if(vk!==null)void editControl(k,'bind',vk);
},true);
document.addEventListener('pointerdown',e=>{
 if(!captureKey||tab!=='Controls'||running||busy)return;
 const vk=({1:4,3:5,4:6} as Record<number,number>)[e.button];if(vk){e.preventDefault();e.stopImmediatePropagation();void editControl(captureKey,'bind',vk)}
},true);
type SettingRow={group:string;words:string;html:()=>string;part?:string}
function settingRows():SettingRow[]{
 const rows:SettingRow[]=[],add=(group:string,words:string,html:()=>string,part?:string)=>rows.push({group,words:words.toLowerCase(),html,part});
 for(const [group,g] of Object.entries(groups)){
  for(const k of g.keys){if(k==='VOID_NATIVE_MEMORY'&&!native()||k==='LARP_DLSS_PRESET'&&config.values.LARP_UPSCALER!=='dlss'||k==='LARP_UPSCALER_SCALE'&&config.values.LARP_UPSCALER==='off')continue;const f=fieldOf(k);add(group,`${f.label} ${f.hint} ${f.key}`,()=>row(f),partOf(k));if(k==='VOID_SHADER_MODEL')add(group,'SM 6.10 files driver check shader model',sm610Row)}
  if(group==='Upscaling & Frame Gen')add(group,'MFG Unlocker frame generation',mfgRows,'Frame generation');
  for(const o of gameOptions)if(o.tab===group)rows.push({group,part:o.section,words:`${o.label} ${o.hint} ${o.key} ${o.classic} ${o.section}`.toLowerCase(),html:()=>optionRow(o)});
 }
 const L='Launcher',button=(action:string,text:string,off=false)=>`<button class="bt" data-action="${action}" ${off?'disabled':''}>${text}</button>`;
 add(L,'theme color colour appearance',()=>{const on=openField==='theme',name=themes.find(x=>x[0]===config.theme)?.[1]??'Black Hole';return rowHtml('Theme','Recolors the whole launcher.',`<button class="bt" data-action="open-field" data-open="theme" aria-expanded="${on}">${esc(name)}</button>`,on?`<div class="chips">${themes.map(([k,n])=>`<button class="bt" data-key="theme" data-value="${k}" aria-pressed="${config.theme===k}">${n}</button>`).join('')}</div>`:'')});
 add(L,'version update release '+VERSION,()=>rowHtml('Version '+VERSION,'Check for updates or choose a different release.',button('versions','Open',running||busy)));
 add(L,'save session logs folder',()=>rowHtml('Save session logs','Keeps the latest 10 logs.',button('open-logs','Open folder')+toggle('Save session logs','id="logging"',config.logging,running)));
 add(L,'copy log send log discord report',()=>rowHtml('Last log',canReport?'Copy it to paste into Discord, or send it to the developer of VOID. Your Windows user name is taken out.':'Copy it to paste into Discord. Your Windows user name is taken out.',button('copy-log','Copy log')+(canReport?button('send-log','Send log'):'')));
 if(canReport)add(L,'automatic reports send crash privacy',()=>rowHtml('Send reports automatically','After each session, the log, a short summary and the details of any crash go to the developer of VOID. Your Windows user name is taken out.',toggle('Send reports automatically','id="reports"',config.reports==='on',running||busy)));
 add(L,'discord rich presence',()=>rowHtml('Discord Rich Presence','Shows that you are playing on Discord. Applies the next time the game starts.',toggle('Discord Rich Presence','id="discord-presence"',config.discordPresence,running||busy)));
 add(L,'setup wizard',()=>rowHtml('Setup','Go through first-time setup again.',button('setup-again','Run setup',running||busy)));
 add(L,'reset controls keyboard mouse',()=>rowHtml('Reset controls','Puts back the default keys and keeps a backup.',button('reset-controls','Reset',running||busy)));
 add(L,'this pc hardware gpu cpu ram',()=>rowHtml('This PC',esc(hardwareText()),''));
 return rows
}
function settingsBody(){
 const q=settingsQuery.trim().toLowerCase(),rows=settingRows(),hit=rows.filter(r=>q?r.words.includes(q):r.group===category);
 return `<div class="head"><div><h1>${q?'Results':esc(category)}</h1><p class="sub">${q?`${hit.length} of ${rows.length} settings`:esc(groups[category].note)}</p></div><button class="bt" data-action="reset" ${running||busy?'disabled':''}>Reset defaults</button></div><div class="scroll" data-scroll="${q?'search':esc(category)}">${running?'<p class="alert">Settings are locked while the game runs. Press F10 in the game to change them live.</p>':''}${hit.map((r,i)=>(!q&&r.part&&r.part!==hit[i-1]?.part?`<h2 class="part">${esc(r.part)}</h2>`:'')+r.html()).join('')||'<p class="sub empty">No setting matches that. Try a shorter word.</p>'}</div>`
}
function renderSettings(){return `<div class="page settings"><div class="col side"><input id="global-search" placeholder="Search settings" aria-label="Search settings" value="${esc(settingsQuery)}"><div class="list">${groupNames().map(g=>`<button class="gp" data-category="${g}" aria-pressed="${!settingsQuery&&category===g}">${g}</button>`).join('')}</div></div><div class="col body" id="settings-body">${settingsBody()}</div></div>`}
async function importSaves(){const p=await open({directory:true,multiple:false,title:'Select a previous installation or saves folder'});if(typeof p!=='string')return false;try{const n=await invoke<number>('import_saves',{folder:p});await dialogMessage(`Imported ${n} save files. Source files were not changed.`,{title:'VOID',kind:'info'});return true}catch(e){await dialogMessage(String(e),{title:'Save import',kind:'error'});return false}}
let setupStep=0;
// The player looks around without setting VOID up. Nothing asks until it is set up; the setup is on the Play page and in Settings.
const SKIPPED='void.setup.skipped';
const skipped=()=>localStorage.getItem(SKIPPED)==='1', looking=()=>skipped()&&(!valid||!runtimeReady);
const skipRow=()=>`<div class="setup-leave"><button class="bt" data-action="setup-leave">Skip setup</button><span>Look around first. ${valid&&runtimeReady?'':'You can\'t play until VOID is set up. '}Start setup again any time in Settings, under Launcher.</span></div>`;
// The step for the shader heap is only there when it is not set yet. (Decided once, so that the count stays the same.)
let setupHeap=false;
function showSetup(){document.getElementById('first-run')?.remove();const wrap=document.createElement('div');wrap.id='first-run';wrap.className='first-run-shade';if(!runtimeReady){wrap.innerHTML=`<section class="first-run-card" role="dialog" aria-modal="true"><div class="step">First start</div><h2>Install VOID</h2><p>VOID needs to download the rest of its files, about 300 MB. This happens once. The launcher closes, a window shows the progress, and VOID opens again when it is done. Your saves and game files are not touched.</p><p id="bootstrap-status" class="setup-path"></p><button class="bt pri" data-action="install-runtime">Install</button><button class="bt" data-action="versions">Choose another version</button>${skipRow()}</section>`;app.append(wrap);updateChrome();return}wrap.innerHTML=`<section class="first-run-card" role="dialog" aria-modal="true"><div class="step">Step ${setupStep===3?setupHeap?4:3:setupStep+1} of ${setupHeap?4:3}</div>${setupStep===0?`<h2>Locate your game</h2><p>Choose the folder containing game_scarlett_master.exe.</p><p class="setup-path">${esc(config.game||'No folder selected')}</p><button class="bt" data-action="setup-browse">Browse</button> <button class="bt pri" data-action="setup-next" ${valid?'':'disabled'}>Next</button>`:setupStep===1?`<h2>Cache location</h2><p>Choose a dedicated empty cache folder or reuse the current location.</p><p class="setup-path" id="cache-current">${esc(cacheLocation||'Default VOID cache')}</p><button class="bt" data-action="cache-choose">Choose folder</button> <button class="bt pri" data-action="cache-next">Next</button> <button class="bt" data-action="setup-back">Back</button>`:setupStep===2?`<h2>NVIDIA shader heap</h2><p>${heapText()} Windows will ask for permission once.</p><p id="heap-status" class="setup-path" role="status"></p><button class="bt pri" data-action="setup-heap">Set 2048 MB</button> <button class="bt" data-action="setup-heap-skip">Skip</button> <button class="bt" data-action="setup-back">Back</button>`:`<h2>Import saved games</h2><p>Choose a previous VOID installation or its saves folder. We copy the complete save set without replacing existing saves.</p><button class="bt pri" data-action="setup-import">Import saves</button> <button class="bt" data-action="setup-skip">Skip / Finish</button> <button class="bt" data-action="setup-back">Back</button>`}${setupStep===3?'':skipRow()}</section>`;app.append(wrap)}
async function finishSetup(){config.setupDone=true;if(!await persist())return;localStorage.setItem('void.setup.revision','2');localStorage.removeItem(SKIPPED);document.getElementById('first-run')?.remove();pane();showReports()}
function renderConsole(){return `<div class="page console"><div class="head"><h1>Console</h1><div class="line"><button class="bt" data-action="auto-scroll" aria-pressed="${consoleAutoScroll}">Auto-scroll ${consoleAutoScroll?'on':'off'}</button><button class="bt" data-action="copy-log">Copy log</button>${canReport?'<button class="bt" data-action="send-log">Send log</button>':''}<button class="bt" data-action="copy-console" ${logs.length?'':'disabled'}>Copy console</button><button class="bt" data-action="open-logs">Open logs folder</button><button class="bt" data-action="clear">Clear</button></div></div><div id="log-console" role="log" tabindex="0"></div></div>`}
function consoleLine(line:string){const d=document.createElement('div');d.textContent=line;d.style.whiteSpace='pre-wrap';d.style.overflowWrap='anywhere';d.style.color=/\bERROR\b/.test(line)?'var(--danger)':/\bWARN\b/.test(line)?'var(--warn)':'';return d}
let modStartup:string[]=[]
function addLog(line:string){
 line=line.replace(/\x1b\[[0-?]*[ -/]*[@-~]/g,'');
 const stage=line.split("VOID Mods | ")[1]
 if(stage){
  modStartup=[...modStartup.slice(-9),stage.trim()]
  const status=document.getElementById('mod-startup')
  if(status)status.textContent='Mod startup activity — see Console for details.'
 }
 logs.push(line);
 const out=document.getElementById('log-console');
 if(out){
  const oldTop=out.scrollTop;let removedHeight=0;
  out.append(consoleLine(line));
  while(out.childElementCount>CONSOLE_RENDER_LIMIT){
   const first=out.firstElementChild as HTMLElement|null;
   if(!first)break;
   removedHeight+=first.offsetHeight;first.remove();
  }
  if(consoleAutoScroll)out.scrollTop=out.scrollHeight;
  else out.scrollTop=Math.max(0,oldTop-removedHeight);
  consoleScrollTop=out.scrollTop;
 }
 const copy=document.querySelector<HTMLButtonElement>('[data-action="copy-console"]');if(copy)copy.disabled=false;
}
async function copyText(text:string){
 try{
  if(!navigator.clipboard?.writeText)throw new Error('Clipboard API unavailable');
  await navigator.clipboard.writeText(text);
 }catch{
  const field=document.createElement('textarea');
  field.value=text;field.style.position='fixed';field.style.left='-10000px';field.style.top='0';
  document.body.append(field);field.select();
  try{if(!document.execCommand('copy'))throw new Error('Clipboard access failed. Use Open Logs Folder to retrieve the saved log.')}
  finally{field.remove()}
 }
}
async function copyConsole(){
 if(!logs.length)return;
 await copyText(logs.join('\r\n'));message='Copied entire console history to clipboard';chrome();
}
// The log of the last session: on the clipboard, or to VOID's developer. Names of Windows users are left out of both.
let canReport=false,logBusy=false;
async function lastLog(send:boolean){
 if(logBusy)return;
 logBusy=true;message=send?'Sending the log…':'Reading the log…';chrome();
 try{
  if(send){await invoke('log_send');message='The log was sent. Thank you!'}
  else{await copyText(await invoke<string>('log_text'));message='Copied the last log. Paste it into Discord with Ctrl+V.'}
 }catch(e){message=String(e)}finally{logBusy=false;chrome()}
}
// Asked once, when nothing else is asked.
function showReports(){
 if(!canReport||config.reports||running||looking()||document.querySelector('.first-run-shade'))return;
 const wrap=document.createElement('div');wrap.id='reports-popup';wrap.className='first-run-shade';
 wrap.innerHTML=`<section class="first-run-card" role="alertdialog" aria-modal="true" aria-labelledby="reports-title"><div class="step">Reports</div><h2 id="reports-title">Help make VOID better?</h2><p>After each session, VOID can send its log to its developer, with a short summary: the VOID version, engine, graphics card and driver, how long you played, the frame rate, stutters and how the game ended. If it crashed, the details of the crash go along.</p><p>The log also shows your PC's parts, settings, mods, phone apps and folder paths. Your Windows user name is taken out first.</p><p>You can change this at any time in Settings, under Launcher.</p><button class="bt" data-action="reports-on">Send reports</button><button class="bt" data-action="reports-off">No thanks</button></section>`;
 app.append(wrap);wrap.querySelector<HTMLButtonElement>('[data-action="reports-off"]')?.focus()
}
// Warming shaders: one bar and the time left. Everything the engines say about it is in the Console.
let warm:Warm|null=null,warming=false,warmOnly=false,cannot=''
function drawWarm(){
 const box=el('warm');box.hidden=!warming;if(!warming)return;
 const part=warm?warm.done/warm.total:0,bar=box.querySelector<HTMLElement>('.bar')!;
 bar.classList.toggle('idle',!warm);(bar.firstElementChild as HTMLElement).style.width=warm?`${part*100}%`:'';
 if(warm)bar.setAttribute('aria-valuenow',String(Math.floor(part*100)));else bar.removeAttribute('aria-valuenow');
 box.querySelector('p')!.textContent=warmText(warm)
}
function setWarming(on:boolean){if(warming===on)return;warming=on;if(!on)warm=null;if(tab==='Play')pane();else chrome()}
function launchProgress(line:string){
 const next=readWarm(line,Date.now(),warm);
 if(next){warm=next;message='';setWarming(true);drawWarm()}
 else if(!warming&&!/^(shaders|pipelines|catalog|scanning|complete)\b/.test(line)){message=line;chrome()}
}
async function nativeEnded(only:boolean){
 const why=cannot;cannot='';message='';chrome();
 if(only){message=why;chrome();return}
 if(!await ask(`The native engine could not start the game.\n\n${why}\n\nSwitch to the Classic engine and play?`,{title:'Native engine',kind:'warning',okLabel:'Use Classic',cancelLabel:'Not now'}))return;
 config.values.VOID_ENGINE='classic';pane();if(!await persist())return;
 busy=true;try{await invoke('launch',{config});running=true;addLog('[VOID] Playing with the Classic engine')}catch(e){message=String(e)}finally{busy=false;pane()}
}
let noticeTimer:ReturnType<typeof setTimeout>|undefined;let lastNotice="";
function chrome(){
 if(message!==lastNotice){lastNotice=message;clearTimeout(noticeTimer);if(message)noticeTimer=setTimeout(()=>{message="";lastNotice="";chrome()},Math.min(12000,3000+40*message.length));}
 updateChrome();
 drawWarm();const notice=el('notice');notice.hidden=!message||warming;if(notice.textContent!==message)notice.textContent=message;
 const top=el('top-play') as HTMLButtonElement;top.hidden=tab==='Play';top.textContent=running?'Stop':'Play';
 document.querySelectorAll<HTMLButtonElement>('[data-action="launch"]').forEach(b=>b.disabled=busy||(!running&&(!valid||!runtimeReady)));
 el('scene').className=(tab==='Play'?'full':'')+(running?' run':'');
 hole?.set({play:tab==='Play',running,playing:(running&&!warming)||autoRunning,off:!running&&(!valid||!runtimeReady)});
 document.querySelectorAll<HTMLElement>('.nv').forEach(b=>b.setAttribute('aria-selected',String(b.dataset.tab===tab)))
}
type ManagedMod={id:string;name:string;enabled:boolean;files:string[];found?:string}
function sourceProject691(m:ManagedMod){
 const has=(name:string)=>m.files.some(f=>('/'+f.toLowerCase()).endsWith('/'+name))
 return has('core/src/core_dll.cpp')&&has('cmakelists.txt')&&!has('vise_core.dll')
}
function hasRunnableMod(m:ManagedMod){return !sourceProject691(m)&&m.files.some(f=>!f.split('/').some(part=>part.toLowerCase()==='.disabled')&&/\.(dll|asi|luau)$/i.test(f))}
let modItems:ManagedMod[]=[],modBusy=false,modError='',modFound:string[]=[],modScan:Promise<void>|null=null
async function refreshMods(){await modScan;try{modItems=await invoke<ManagedMod[]>('mods_list');modError=''}catch(e){modError=String(e)}if(tab==='Mods')pane()}
// Mods that lie in VOID's folders or the game's come into the list by themselves, switched off.
function scanMods(){
 if(modScan||running||autoRunning||busy||modBusy)return
 modScan=(async()=>{try{
  const r=await invoke<{mods:ManagedMod[];added:string[];problems:string[]}>('mods_scan')
  // Something else may have changed the list meanwhile.
  modItems=modBusy?modItems:r.mods;modFound.push(...r.added);if(r.problems.length)modError=r.problems.join(' · ')
  if((r.added.length||r.problems.length)&&tab==='Mods')pane()
 }catch(e){modError=String(e);if(tab==='Mods')pane()}finally{modScan=null}})()
}
function renderMods(){
 const lock=running||autoRunning||busy||modBusy
 return `<div class="page mods"><div class="head"><div><h1>Mods</h1><p class="sub">Changes apply the next time the game starts.</p></div><div class="line"><button class="bt" data-action="mod-open">Open folder</button><button class="bt pri" data-action="mod-import" ${lock?'disabled':''}>Add mods</button></div></div>${modError?`<p class="alert" role="alert">${esc(modError)}</p>`:''}${modFound.length?`<p class="note" role="status">Found ${modFound.length===1?'a mod':`${modFound.length} mods`} in your folders: ${modFound.map(esc).join(', ')}. Switch on what you trust.</p>`:''}<div class="scroll fit" data-scroll="mods">${modItems.map(m=>`<div class="row mod"><div><div class="name">${esc(m.name)}</div><div class="hint">${m.enabled?'On':hasRunnableMod(m)?'Off':'Source only. Import a compiled release.'} · ${m.files.length} ${m.files.length===1?'file':'files'}${m.found?` · Found in ${esc(m.found)}`:''}</div><details><summary>Show files</summary><p class="note">${m.files.map(esc).join('<br>')}</p></details></div><div class="ctl"><button class="bt" data-action="mod-remove" data-mod="${esc(m.id)}" ${lock?'disabled':''}>Remove</button><button class="sw" role="switch" aria-checked="${m.enabled}" aria-label="${esc(m.name)}" data-action="mod-toggle" data-mod="${esc(m.id)}" ${lock||(!m.enabled&&!hasRunnableMod(m))?'disabled':''}></button></div></div>`).join('')}</div><div class="drop"><h2>Drop mods here</h2><p class="sub">DLL, ASI, Luau or ZIP. Luau needs VISE. Only add mods you trust. VOID also finds mods in its own folders and the game’s.</p></div><p class="note" id="mod-startup" role="status">${modStartup.length?'Mod startup activity — see Console for details.':''}</p></div>`
}
void getCurrentWebview().onDragDropEvent(async e=>{
 if(e.payload.type!=='drop'||tab!=='Mods'||running||busy||autoRunning||modBusy)return;
 const paths=e.payload.paths;modBusy=true;pane();try{
 if(!await ask('Import these trusted mod packages?',{title:'Import mods',kind:'warning'}))return;
 const errors:string[]=[];for(const path of paths){try{modItems=await invoke<ManagedMod[]>('mods_import',{path})}catch(e){errors.push(String(e))}}modError=errors.join(' · ');
 }finally{modBusy=false;pane()}
});
async function modAction(action:string,id?:string){
 if(action==='mod-open'){await invoke('mods_open');return}
 if(running||autoRunning||busy||modBusy)return
 modError='';modBusy=true;pane()
 try{
  await modScan
  if(action==='mod-import'){
   const selected=await open({multiple:true,directory:false,filters:[{name:'Mod packages',extensions:['dll','asi','luau','zip']}]})
   if(!selected)return
   if(!await ask('Only import mods you trust. Native DLL and ASI mods execute code inside the game process. Continue?',{title:'Import mods',kind:'warning'}))return
   const errors:string[]=[]
   for(const path of Array.isArray(selected)?selected:[selected]){try{modItems=await invoke<ManagedMod[]>('mods_import',{path})}catch(e){errors.push(String(e))}}
   modError=errors.join(' · ')
  }else if(action==='mod-toggle'){
   const m=modItems.find(m=>m.id===id);if(m){modItems=await invoke<ManagedMod[]>('mods_toggle',{id,enabled:!m.enabled});modFound=modFound.filter(n=>n!==m.name)}
  }else if(action==='mod-remove'){
   if(await ask('Remove this mod from the active library? The original package files are archived.',{title:'Remove mod',kind:'warning'}))modItems=await invoke<ManagedMod[]>('mods_remove',{id})
  }
 }catch(e){modError=String(e)}finally{modBusy=false;if(tab==='Mods')pane()}
}
function renderPhone(){return `<div class="page phone"><div id="app-maker-root"></div></div>`}
function renderFiles(){
 const off=running||busy,line=(name:string,hint:string,buttons:string)=>rowHtml(name,hint,buttons),b=(action:string,text:string,disabled:boolean,pri=false)=>`<button class="bt${pri?' pri':''}" data-action="${action}" ${disabled?'disabled':''}>${text}</button>`;
 return `<div class="page files"><h1>Files</h1><div class="sections"><h2>Game</h2><div>${line(valid?'Game folder is set':'Choose the game folder',config.game?esc(config.game):'The folder with game_scarlett_master.exe.',b('browse',valid?'Change folder':'Choose folder',off,!valid))}</div>
<h2>Saves</h2><div>${line('Back up or restore','Keep a copy of your saves, or go back to one.',b('save-restore','Restore',off)+b('save-backup','Back up',off,true))}${line('Import saves','Adds a complete save set without overwriting yours.',b('open-saves','Open folder',false)+b('import-saves','Import',off))}</div>
<h2>Shader cache</h2><div>${line('Warm cache',`Prepares known shaders without opening the game.${cacheLocation?`<br>${esc(cacheLocation)}`:''}`,b('cache-move','Change location',off)+b('clear-cache','Clear',off||!runtimeReady)+b('warm-cache','Warm',off||!valid||!runtimeReady,true))}${line('NVIDIA shader heap','Memory the NVIDIA driver sets aside for compiled shaders.',heapControl())}</div></div></div>`
}
const bench=createBenchmark({
 config:()=>config,
 blocked:()=>!runtimeReady?'Install the VOID runtime first.':!valid?'Choose the game folder in Files first.':running?'Stop the game first.':busy?'Wait until the current job is done.':'',
 lock:on=>{busy=autoRunning=on;chrome()},
 persist,
 redraw:()=>{if(tab==='Benchmark')pane()},
 adapter:()=>hardware.nv?.[0]?.replace(/,\s*\d+$/,'')??hardware.gpu?.[0]??'',
 field:key=>{const f=fieldOf(key);return {label:f.label,options:f.options!}},
 has:(key,choice)=>!notHere(fieldOf(key),choice),
})
const screens:Record<string,()=>string>={Play:renderPlay,Settings:renderSettings,Controls:renderControls,Mods:renderMods,Phone:renderPhone,Files:renderFiles,Benchmark:bench.render,Console:renderConsole}
// What has the keyboard focus, to give it back after the screen is drawn again.
function focusPath(){const a=document.activeElement as HTMLElement|null;if(!a||!el('pane').contains(a)||tab==='Phone')return '';if(a.id)return '#'+CSS.escape(a.id);const d=Object.entries(a.dataset);return d.length?a.tagName.toLowerCase()+d.map(([k,v])=>`[data-${k.replace(/[A-Z]/g,c=>'-'+c.toLowerCase())}="${CSS.escape(v!)}"]`).join(''):''}
let drawnTab=''
function pane(){
 document.documentElement.dataset.page=tab;
 const previous=document.getElementById('log-console');if(previous)consoleScrollTop=previous.scrollTop;
 const place=el('pane'),focus=focusPath(),same=drawnTab===tab,top=same?place.scrollTop:0,inner=place.querySelector<HTMLElement>('[data-scroll]'),innerName=inner?.dataset.scroll,innerTop=inner?.scrollTop??0;
 place.innerHTML=screens[tab]();drawnTab=tab;place.scrollTop=top;
 const now=place.querySelector<HTMLElement>('[data-scroll]');if(same&&now&&now.dataset.scroll===innerName)now.scrollTop=innerTop;
 if(same&&focus)place.querySelector<HTMLElement>(focus)?.focus({preventScroll:true});
 if(tab==='Phone')appMakerMount(el('app-maker-root'));
 if(tab==='Console'){const out=el('log-console');const fragment=document.createDocumentFragment();for(const line of logs.slice(-CONSOLE_RENDER_LIMIT))fragment.append(consoleLine(line));out.append(fragment);out.scrollTop=consoleAutoScroll?out.scrollHeight:consoleScrollTop;out.addEventListener('scroll',()=>{consoleScrollTop=out.scrollTop},{passive:true})}
 if(running||autoRunning){document.querySelectorAll<HTMLInputElement|HTMLButtonElement>('[data-field],[data-key],[data-option],[data-option-switch],[data-option-slider],#logging,[data-action=reset],[data-action=browse]').forEach(x=>x.disabled=true)}
 chrome()
}
function mount(){
 app.innerHTML=`<div id="scene" class="full" aria-hidden="true"><img src="/scene.webp" alt="" draggable="false"><div></div><canvas id="sky"></canvas></div><header data-tauri-drag-region><span class="logo" data-tauri-drag-region>VOID</span><button id="version-pill" data-action="versions" aria-expanded="false">${VERSION}<svg aria-hidden="true" width="9" height="6" viewBox="0 0 9 6" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M1 1l3.5 3.5L8 1"/></svg></button><nav role="tablist" aria-label="Launcher">${tabs.map(name=>`<button class="nv" role="tab" data-tab="${name}" aria-selected="${name===tab}">${name}</button>`).join('')}</nav><span class="gap" data-tauri-drag-region></span><button class="bt pri" id="top-play" data-action="launch" hidden>Play</button><div class="win"><button data-action="win-min" aria-label="Minimize"><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><path d="M1 6h10"/></svg></button><button data-action="win-max" aria-label="Maximize"><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><path d="M1.5 1.5h9v9h-9z"/></svg></button><button class="close" data-action="win-close" aria-label="Close"><svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><path d="M1.5 1.5l9 9M10.5 1.5l-9 9"/></svg></button></div></header><main id="pane"></main><div id="warm" hidden><div class="bar" role="progressbar" aria-label="Warming shaders" aria-valuemin="0" aria-valuemax="100"><i></i></div><p></p></div><div id="notice" role="status" hidden></div>`;
 hole=startHole(el('sky') as HTMLCanvasElement);watchMinimized();
 pane()
}
// The web view isn't told that the window is minimized, so the window itself is asked.
function watchMinimized(){const w=getCurrentWindow(),ask=()=>{void w.isMinimized().then(m=>hole?.minimized(m)).catch(()=>{})};void w.onResized(ask).catch(()=>{});void w.onFocusChanged(ask).catch(()=>{})}
async function persist(){const snapshot=structuredClone(config);saveChain=saveChain.catch(()=>{}).then(()=>invoke('save',{config:snapshot}));try{await saveChain;return true}catch(e){message=String(e);chrome();return false}}
async function gameChanged(v:string){config.game=v;valid=await invoke<boolean>('check_game',{game:v});message='';await persist();pane()}
function change(k:string,v:string|boolean){if(running||busy){pane();return}if(k==='theme'){config.theme=v as string;document.documentElement.dataset.theme=config.theme;void persist();pane();return}if(k==='VOID_SHADER_MODEL'){void (v==='6.10'?selectSm610():selectModel(String(v)));return}if(k==='profile')config.profile=String(v);else if(k in config.optional)config.optional[k]=Boolean(v);else config.values[k]=typeof v==='boolean'?(v?'1':'0'):v;if(k==='LARP_FRAME_GENERATOR'&&v==='off')config.values.LARP_FRAME_GENERATION='off';if(k==='LARP_FRAME_GENERATION'&&config.values.LARP_FRAME_GENERATOR==='off')config.values.LARP_FRAME_GENERATION='off';message='';if(k==='VOID_ENGINE'){openField='';if(!groupNames().includes(category))category='Display';busy=true;pane();void persist().then(async ok=>{if(ok){config=await invoke<Config>('load');await optionChain;await refreshOptions()}}).catch(e=>{message=String(e)}).finally(()=>{busy=false;pane()});return}void persist();pane()}
app.addEventListener('input',e=>{const t=e.target as HTMLInputElement;if(t.id==='camera-recenter-delay'){const label=document.getElementById('camera-recenter-value');if(label)label.textContent=Number(t.value).toFixed(1)+' s'}if(t.id==='aim-sensitivity'&&t.nextElementSibling){t.nextElementSibling.textContent=t.value+'%';t.setAttribute('aria-valuetext',t.value+'%')}const o=t.dataset.optionSlider&&gameOptions.find(x=>x.key===t.dataset.optionSlider),out=t.nextElementSibling;if(o&&out){out.textContent=o.names[Number(t.value)];t.setAttribute('aria-valuetext',o.names[Number(t.value)])}});
// App Maker looks after its own fields. While the game runs, drawing the page anew here when its search box is left would take the list away under the click.
app.addEventListener('change',e=>{const t=e.target as HTMLInputElement;if(t.closest('#app-maker-root'))return;if(t.dataset.benchField){bench.change(t);return}if(t.dataset.optionSwitch){const o=gameOptions.find(x=>x.key===t.dataset.optionSwitch)!;void setOption(o.key,o.values[t.checked?1:0]);return}if(t.dataset.optionSlider){void setOption(t.dataset.optionSlider,gameOptions.find(x=>x.key===t.dataset.optionSlider)!.values[Number(t.value)]);return}if(t.id==='aim-sensitivity'){void editControl(String(Number(t.value)/100),'aim-sensitivity');return}if(t.id==='camera-recenter-delay'){void editControl(t.value,'camera-recenter-delay');return}if(running){pane();return}if(t.id==='discord-presence'){config.discordPresence=t.checked;void persist();return}if(t.id==='reports'){config.reports=t.checked?'on':'off';void persist();return}if(t.id==='logging'){config.logging=t.checked;void persist();return}if(t.id==='game-path'){config.game=t.value;void invoke<boolean>('check_game',{game:t.value}).then(v=>{valid=v;message='';chrome();void persist()});return}if(t.dataset.field)change(t.dataset.field,t.type==='checkbox'?t.checked:t.value)})
app.addEventListener('click',async e=>{const b=(e.target as Element).closest<HTMLElement>('button');if(!b)return;try{const d=b.dataset;if(d.bench){try{await bench.click(d)}catch(e){message=String(e);chrome()}return}if(autoRunning&&!d.tab&&!['win-min','win-max','win-close','copy-console','copy-log','send-log','auto-scroll'].includes(d.action||''))return;if(d.tab){cancelBinding();tab=d.tab;openField='';padOpen=null;closeVersions();pane();if(tab==='Controls'){await refreshControls();await loadPadMap();}if(tab==='Mods'){await refreshMods();scanMods()}if(tab==='Benchmark')await bench.refresh();return}if(d.category){category=d.category;settingsQuery='';openField='';pane();return}if(d.option){openField='';void setOption(d.option,d.value!);return}if(d.key){openField='';change(d.key,d.value!);return}switch(d.action){case 'open-field':openField=openField===d.open?'':d.open||'';pane();break;case 'pad-pick':padOpen=padOpen===Number(d.index)||d.index===undefined?null:Number(d.index);pane();break;case 'pad-set':if(padOpen!==null&&!running&&!busy)await setPad(padOpen,Number(d.index));break;case 'cache-move':{if(running||busy)break;await chooseCache();pane();break}case 'device-keyboard' :controlDevice='keyboard';padOpen=null;pane();break;case 'device-controller':controlDevice='controller';pane();await loadPadMap();break;case 'mod-open':case 'mod-import':case 'mod-toggle':case 'mod-remove':await modAction(d.action,d.mod);break;case 'prepare-sm610':await checkSm610();break;case 'warm-cache':{if(running||busy||!valid||!runtimeReady)break;busy=true;message='';pane();try{if(!await persist())break;await invoke('launch',{config,warmCache:true});running=true;warmOnly=true;setWarming(true);addLog('[VOID] Warming shaders');}finally{busy=false;pane()}break}case 'clear-cache':{if(running||busy||!runtimeReady)break;if(!await ask('Clear all VOID runtime shader, pipeline and decoded asset caches? The next launch will rebuild required shaders. Saves and settings will not be deleted.',{title:'Clear VOID cache',kind:'warning'}))break;busy=true;pane();try{message=await invoke<string>('clear_cache');addLog('[VOID] '+message)}finally{busy=false;pane()}break}case 'aim-reset':await editControl('1','aim-sensitivity');break;case 'camera-recenter':if(!running&&!busy)await editControl(controlRows[0]?.camera_recenter?'0':'1','camera-recenter');break;case 'keyboard-driving':if(!running&&!busy)await editControl(controlRows[0]?.keyboard_driving?'0':'1','keyboard-driving');break;case 'control-profile':if(d.control)await editControl(d.control,'profile');break;case 'control-context':if(d.control){controlContext=d.control;cancelBinding();pane()}break;case 'bind-control':if(!running&&!busy&&d.control){captureKey=d.control;pane()}break;case 'cancel-binding':cancelBinding();pane();break;case 'reset-binding':if(d.control)await editControl(d.control,'reset');break;case 'reset-bindings':if(!running&&!busy&&await ask('Reset Custom to the Classic PC layout? Other control options are kept.',{title:'Reset bindings',kind:'warning'}))await editControl('','reset-all');break;case 'versions':if(document.getElementById('versions'))closeVersions();else await showVersions();break;case 'install-runtime':await installRuntime();break;case 'version-install':await installVersion(d.version);break;case 'reset-controls':{if(running||busy)break;if(await ask('Restore the default game controls? A backup of controls.ini will be retained.',{title:'Reset controls',kind:'warning'})){message=await invoke<string>('reset_controls');pane()}break}case 'update':{if(running||busy||updateChecking)break;if(!updateInfo?.available){await checkUpdate();break}const u=updateInfo;if(!await ask('Replace this version with VOID '+u.version+' from GitHub? VOID will close and download only changed release files. Keep the updater window open. Game files and settings are preserved.',{title:'VOID update',kind:'info'}))break;busy=true;chrome();try{const plan=await invoke<UpdateInfo>('release_plan',{version:u.version,latest:true});if(!runtimeReady||await persist())await invoke('update_install',{version:plan.version,commit:plan.commit})}finally{busy=false;chrome()}break}case 'save-backup':case 'save-restore':{if(running||busy||autoRunning)break;const folder=await open({directory:true,multiple:false,title:d.action==='save-backup'?'Select backup destination':'Select backup folder'});if(typeof folder!=='string')break;const restore=d.action==='save-restore';if(restore&&!await ask('Restore this save set? Current saves will be retained in a recovery folder.',{title:'Restore saves',kind:'warning'}))break;message=await invoke<string>('save_set',{folder,restore});pane();break}case 'open-saves':await invoke('open_saves');break;case 'support':await invoke('open_support');break;case 'github':await invoke('open_github');break;case 'heap2048':message=await invoke<string>('heap2048');await refreshHeap();pane();break;case 'heap-set':if(await setHeap()){document.getElementById('heap-popup')?.remove();pane();showReports()}break;case 'heap-later':document.getElementById('heap-popup')?.remove();showReports();break;case 'setup-leave':localStorage.setItem(SKIPPED,'1');document.getElementById('first-run')?.remove();pane();break;case 'setup-again':localStorage.removeItem(SKIPPED);setupStep=0;setupHeap=heapSmall();showSetup();break;case 'setup-browse':{const p=await open({directory:true,multiple:false,title:'Select game folder'});if(typeof p==='string'){await gameChanged(p);showSetup()}break}case 'setup-next':if(valid){setupStep=1;showSetup()}break;case 'cache-next':if(heapMb===null)await refreshHeap();setupHeap=setupHeap||heapSmall();setupStep=heapSmall()?2:3;showSetup();break;case 'setup-heap':if(await setHeap()){setupStep=3;showSetup()}break;case 'setup-heap-skip':setupStep=3;showSetup();break;case 'cache-choose':if(await chooseCache())showSetup();break;case 'setup-back':setupStep=setupStep===3&&!heapSmall()?1:Math.max(0,setupStep-1);showSetup();break;case 'setup-import':if(await importSaves())await finishSetup();break;case 'setup-skip':await finishSetup();break;case 'import-saves':if(!running)await importSaves();break;case 'browse':{if(running)break;const p=await open({directory:true,multiple:false});if(typeof p==='string')await gameChanged(p);break}case 'reset':{if(running)break;const game=config.game,theme=config.theme,setupDone=config.setupDone,discordPresence=config.discordPresence,reports=config.reports;config=structuredClone(initial);config.reports=reports;config.game=game;config.theme=theme;config.setupDone=setupDone;config.discordPresence=discordPresence;message='VOID baseline restored';if(await persist())try{await optionChain;await invoke('options_reset')}catch(e){message=String(e)}await refreshOptions();pane();break}case 'install-mfg':{if(running||busy||mfgInstalling||mfgInstalled)break;mfgInstalling=true;busy=true;pane();try{message=await invoke<string>('install_mfg');mfgInstalled=await invoke<boolean>('mfg_status');}finally{mfgInstalling=false;busy=false;pane()}break}case 'open-logs':await invoke('open_logs');break;case 'auto-scroll':{consoleAutoScroll=!consoleAutoScroll;b.setAttribute('aria-pressed',String(consoleAutoScroll));b.textContent='Auto-scroll '+(consoleAutoScroll?'on':'off');const out=document.getElementById('log-console');if(consoleAutoScroll&&out){out.scrollTop=out.scrollHeight;consoleScrollTop=out.scrollTop}break}case 'copy-console':await copyConsole();break;case 'copy-log':await lastLog(false);break;case 'send-log':await lastLog(true);break;case 'reports-on':case 'reports-off':config.reports=d.action==='reports-on'?'on':'off';document.getElementById('reports-popup')?.remove();await persist();pane();break;case 'clear':logs=[];consoleScrollTop=0;pane();break;case 'win-min':await getCurrentWindow().minimize();break;case 'win-max':await getCurrentWindow().toggleMaximize();break;case 'win-close':await getCurrentWindow().close();break;case 'launch':{cancelBinding();if(busy)return;hole?.swallow();busy=true;message=running?'Stopping…':'Preparing game…';pane();try{if(running){await invoke('stop')}else{if(!await persist())break;modStartup=[];await invoke('launch',{config});running=true;warmOnly=false;message='';addLog('[VOID] Playing');}}finally{busy=false;hole?.release();pane()}break}}}catch(e){message=String(e);busy=false;pane()}})
let cacheLocation="";
async function chooseCache(){const folder=await open({directory:true,multiple:false});if(typeof folder!=='string')return false;const migrate=await ask('Copy existing cache into the selected empty folder? Original files will be retained.',{title:'Cache migration',kind:'info'});cacheLocation=await invoke<string>('choose_cache',{folder,migrate});return true}
async function boot(){initial=await invoke<Config>('defaults');config=await invoke<Config>('load');runtimeReady=await invoke<boolean>('runtime_ready');canReport=await invoke<boolean>('reports_can');cacheLocation=await invoke<string>('cache_location');mfgInstalled=await invoke<boolean>('mfg_status');document.documentElement.dataset.theme=config.theme;valid=await invoke<boolean>('check_game',{game:config.game});await refreshOptions();await listen<string>('void-log',e=>addLog(e.payload));await listen<string>('void-shader-model',e=>setSmNow(e.payload));await listen<string>('void-launch-progress',e=>launchProgress(e.payload));await listen<string>('void-native-cannot',e=>{cannot=e.payload});await listen('void-native-started',()=>setWarming(false));await listen<string>('void-virage-progress',e=>bench.progress(e.payload));mount();void invoke<typeof hardware>('hardware_info').then(h=>{hardware=h}).catch(()=>{});void checkUpdate();scanMods();void refreshHeap().then(()=>{if(tab==='Files')pane();const setup=document.getElementById('first-run');if(!setup)showHeap();else if(runtimeReady&&setupStep<2&&heapSmall()&&!setupHeap){setupHeap=true;showSetup()}showReports()});if(!skipped()&&(!runtimeReady||!config.setupDone||!valid||localStorage.getItem('void.setup.revision')!=='2'))showSetup();setInterval(async()=>{if(busy)return;try{const s=await invoke<{running:boolean;code:number|null}>('status');if(s.running!==running){running=s.running;if(!running)setWarming(false);if(!running&&s.code!==null){const only=warmOnly;warmOnly=false;message=only?s.code===0?'Shaders are ready':'Warming the shaders did not finish. The Console says why.':s.code===0?'Play ended':`Play ended (0x${(s.code>>>0).toString(16).toUpperCase()})`;addLog(`[VOID] ${message}`);config=await invoke<Config>('load');await refreshOptions();document.documentElement.dataset.theme=config.theme;pane();if(tab==='Controls')await refreshControls();if(cannot)void nativeEnded(only)}chrome()}}catch{}},750)}
boot().catch(e=>{app.textContent=String(e)})

app.addEventListener('input',e=>{const t=e.target as HTMLInputElement;if(t.id!=='global-search')return;settingsQuery=t.value;openField='';el('settings-body').innerHTML=settingsBody();document.querySelectorAll<HTMLElement>('[data-category]').forEach(b=>b.setAttribute('aria-pressed',String(!settingsQuery&&b.dataset.category===category)));chrome()});
document.addEventListener('keydown',e=>{if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'&&!captureKey&&tab!=='Phone'){e.preventDefault();if(tab!=='Settings'){tab='Settings';openField='';padOpen=null;pane()}document.getElementById('global-search')?.focus()}},true);
