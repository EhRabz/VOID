// The Benchmark tab, powered by VIrage (GPL-3.0-or-later, https://github.com/VIrage-bench/VIrage).
// Its features follow VODKA's Benchmark page (GPL-3.0).
import { invoke } from '@tauri-apps/api/core'
import { ask, save } from '@tauri-apps/plugin-dialog'
import { renderReport } from './benchmark-report'

export type Numbers={fps:number;p95:number;p99:number}
export type Run={id:string;batch:string;variant:number;repeat:number;warmup:boolean;started:number;duration:number|null;track:string;trackHash:string|null;status:string;message:string|null;settings:Record<string,string>;version:string;virage:string;adapter:string;numbers:Numbers|null;passes:{name:string;numbers:Numbers|null}[]}
type Overview={active:boolean;installed:boolean;version:string;runs:Run[]}
export type Host={
 config():{profile:string;values:Record<string,string>}
 /** Why nothing can start now, or ''. */
 blocked():string
 lock(on:boolean):void
 persist():Promise<boolean>
 redraw():void
 adapter():string
 /** The name and the choices of a setting. */
 field(key:string):{label:string;options:[string,string][]}
 /** Whether the chosen engine has this choice of a setting. */
 has(key:string,choice:string):boolean
}
const TRACKS:[string,string][]=[['virage-reference','VIrage Reference'],['atlantic','Atlantic, night'],['atlantic-day-night','Atlantic, day and night'],['abismo-key-road','Abismo Key Road'],['vice-city-downtown-1','Vice City Downtown'],['atlantic-coast','Atlantic Coast'],['port-gellhorn-road','Port Gellhorn Road'],['jason-house','Jason’s House'],['fast-drive','Fast Drive'],['emerald-spring','Emerald Spring']]
const KEYS=['LARP_RESOLUTION','profile','LARP_UPSCALER','LARP_UPSCALER_SCALE','LARP_DLSS_PRESET']
const SAVED=['VOID_ENGINE',...KEYS,'LARP_FRAME_RATE','LARP_REFLEX','LARP_DISPLAY_MODE']
// VIrage 0.7.3 needs a place in the game's code that the Classic engine uses at these sizes.
const NO_SIZE=['3440x1440','5120x1440']
const STATUS:Record<string,string>={running:'Running',complete:'Complete',contaminated:'Disturbed',failed:'Failed',cancelled:'Stopped',interrupted:'Interrupted'}
const esc=(v:unknown)=>String(v??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!))
const num=(v:number)=>v.toLocaleString('en',{minimumFractionDigits:1,maximumFractionDigits:1})
const when=(s:number)=>new Date(s*1000).toLocaleString([],{dateStyle:'short',timeStyle:'short'})
const trackName=(t:string)=>TRACKS.find(x=>x[0]===t)?.[1]??t
export const configName=(i:number)=>i===0?'Your settings':`Variant ${i}`

/** One to three finished runs of the same track can be compared. */
export const comparable=(r:Run)=>['complete','contaminated'].includes(r.status)&&!r.warmup&&!!r.trackHash&&!!r.numbers
export function selectable(r:Run,chosen:Run[]){return chosen.some(c=>c.id===r.id)||(comparable(r)&&chosen.length<3&&(!chosen.length||chosen[0].trackHash===r.trackHash))}
/** Averages of the last series, by configuration. Disturbed runs are left out. */
export function averages(runs:Run[]){
 const batch=runs.find(r=>!r.warmup)?.batch,good=runs.filter(r=>r.batch===batch&&comparable(r)&&r.status==='complete');
 const mean=(list:Run[],k:keyof Numbers)=>list.reduce((s,r)=>s+r.numbers![k],0)/list.length;
 return [...new Set(good.map(r=>r.variant))].sort((a,b)=>a-b).map(variant=>{const list=good.filter(r=>r.variant===variant);return {variant,runs:list.length,fps:mean(list,'fps'),p95:mean(list,'p95'),p99:mean(list,'p99')}})
}

export function createBenchmark(host:Host){
 let track='virage-reference',repeats=1,warmup=true,uncapped=true,variants:Record<string,string>[]=[],showWarmup=false
 let running=false,stopping=false,status='',error='',detail='',selected:string[]=[],loaded=false
 let report:{blob:Blob;url:string}|null=null,reportNote=''
 let view:Overview={active:false,installed:true,version:'0.7.3',runs:[]}

 const label=(key:string,v:string)=>host.field(key).options.find(o=>o[0]===v)?.[1]??v
 const own=(key:string)=>key==='profile'?host.config().profile:host.config().values[key]??''
 const chosen=()=>selected.flatMap(id=>view.runs.find(r=>r.id===id)??[])
 const scaled=(v:string)=>v!=='off'
 const native=()=>own('VOID_ENGINE')!=='classic'
 const runs=(key:string,v:string)=>host.has(key,v)&&(native()||key!=='LARP_RESOLUTION'||!NO_SIZE.includes(v))
 function summary(v:Record<string,string>={}){
  const at=(k:string)=>v[k]??own(k),up=at('LARP_UPSCALER');
  return KEYS.filter(k=>(k!=='LARP_UPSCALER_SCALE'||scaled(up))&&(k!=='LARP_DLSS_PRESET'||up==='dlss')).map(k=>k==='LARP_DLSS_PRESET'?`Preset ${label(k,at(k))}`:label(k,at(k))).join(' · ')
 }
 function why(){
  const reason=host.blocked();if(reason)return reason;
  const bad=[{},...variants].flatMap(v=>['LARP_RESOLUTION','LARP_UPSCALER'].map(k=>[k,(v as Record<string,string>)[k]??own(k)])).find(([k,v])=>!runs(k,v));
  if(!bad)return '';
  return native()?`The Native engine doesn’t have ${label(bad[0],bad[1])}. Choose something else in Settings.`:'With the Classic engine, VIrage can’t run at 3440 × 1440 or 5120 × 1440. Choose another resolution in Settings.'
 }
 const sw=(name:string,text:string,hint:string,on:boolean)=>`<div class="row"><div><div class="name">${text}</div><div class="hint">${hint}</div></div><div class="ctl"><label class="tg"><input type="checkbox" aria-label="${text}" data-bench-field="${name}" ${on?'checked':''} ${running?'disabled':''}><span></span></label></div></div>`
 function select(key:string,v:Record<string,string>,i:number){
  const f=host.field(key),options=f.options.filter(o=>runs(key,o[0]));
  return `<label>${esc(f.label)}<select class="pick" data-bench-field="variant" data-index="${i}" data-setting="${key}" ${running?'disabled':''}><option value="">Same as yours</option>${options.map(([a,b])=>`<option value="${esc(a)}" ${v[key]===a?'selected':''}>${esc(b)}</option>`).join('')}</select></label>`
 }
 function setup(){
  const off=running?'disabled':'',total=(1+variants.length)*(repeats+Number(warmup));
  return `<div class="row"><div><div class="name">Track</div><div class="hint">${track==='virage-reference'?'Six places in one flight, about 11 minutes. Use this one to compare with other people.':'The same camera flight every time.'}</div></div><div class="ctl"><select class="pick" aria-label="Track" data-bench-field="track" ${off}>${TRACKS.map(([a,b])=>`<option value="${a}" ${a===track?'selected':''}>${b}</option>`).join('')}</select></div></div>
<div class="row"><div><div class="name">Repeats</div><div class="hint">More repeats give a steadier average.</div></div><div class="ctl"><div class="seg" role="group" aria-label="Repeats">${[1,3,5].map(n=>`<button class="op" data-bench="repeats" data-index="${n}" aria-pressed="${n===repeats}" ${off}>${n}</button>`).join('')}</div></div></div>
${sw('warmup','Warm-up run','One extra run first that isn’t counted, so shaders are ready.',warmup)}
${sw('uncapped','No frame rate cap','Ignores your frame rate cap during the benchmark.',uncapped)}
<div class="row"><div><div class="name">Compare settings</div><div class="hint">Up to 3 variants run after your own settings. Your saved settings don’t change.</div></div><div class="ctl"><button class="bt" data-bench="add" ${running||variants.length>2?'disabled':''}>Add variant</button></div></div>
<div class="card"><b>Your settings</b><p class="note">${esc(`${label('VOID_ENGINE',native()?'native':'classic')} engine · ${summary()}`)}</p></div>
${variants.map((v,i)=>`<div class="card variant"><div class="split"><div><b>Variant ${i+1}</b><p class="note">${esc(summary(v))}</p></div><button class="bt" data-bench="remove" data-index="${i}" aria-label="Remove variant ${i+1}" ${off}>Remove</button></div><div class="fields">${KEYS.map(k=>select(k,v,i)).join('')}</div></div>`).join('')}
<p class="note">${total} ${total===1?'run':'runs'} in total. The game starts and closes for each one. Frame generation, mods and phone apps are off, and your saves aren’t used.${native()?' If shaders are missing, they are prepared first.':''}</p>`
 }
 const table=(head:string[],rows:string)=>`<table class="nums"><thead><tr>${head.map(h=>`<th>${h}</th>`).join('')}</tr></thead><tbody>${rows}</tbody></table>`
 const cells=(n:Numbers|null)=>n?`<td>${num(n.fps)}</td><td>${num(n.p95)}</td><td>${num(n.p99)}</td>`:'<td>–</td><td>–</td><td>–</td>'
 function latest(){
  const list=averages(view.runs);if(!list.length)return '';
  const base=list.find(a=>a.variant===0)?.fps;
  return `<h2>Latest result</h2>${table(['Settings','Runs','FPS','p95 ms','p99 ms'],list.map(a=>`<tr><th scope="row">${configName(a.variant)}${a.variant&&base?` <span class="note">${a.fps>=base?'+':'−'}${num(Math.abs(a.fps/base-1)*100)}%</span>`:''}</th><td>${a.runs}</td>${cells(a)}</tr>`).join(''))}`
 }
 function more(r:Run){
  return `<div class="more-run">${r.message?`<p class="alert">${esc(r.message)}</p>`:''}<p class="note">${esc(SAVED.filter(k=>r.settings[k]).map(k=>`${host.field(k).label}: ${label(k,r.settings[k])}`).join(' · '))}</p>${r.passes.length?table(['Part','FPS','p95 ms','p99 ms'],r.passes.map(p=>`<tr><th scope="row">${esc(trackName(p.name))}</th>${cells(p.numbers)}</tr>`).join('')):''}<p class="note">${esc([r.adapter,`VOID ${r.version}`,`VIrage ${r.virage}`,r.duration===null?'':`${Math.max(1,Math.round(r.duration/60))} min`].filter(Boolean).join(' · '))}</p><div class="line"><button class="bt" data-bench="folder" data-run="${esc(r.id)}">Open folder</button><button class="bt" data-bench="delete" data-run="${esc(r.id)}" ${running?'disabled':''}>Delete</button></div></div>`
 }
 function history(){
  const picks=chosen(),list=view.runs.filter(r=>showWarmup||!r.warmup);
  const head=`<div class="split"><h2>Runs</h2>${view.runs.some(r=>r.warmup)?`<button class="gp" data-bench="warmups" aria-pressed="${showWarmup}">Show warm-ups</button>`:''}</div>`;
  if(!list.length)return `${head}<p class="sub">${loaded?'No runs yet.':'Loading…'}</p>`;
  return `${head}<div class="split"><p class="note">Select 1 to 3 finished runs of the same track to make a picture.</p><button class="bt" data-bench="report" ${picks.length?'':'disabled'}>Make picture</button></div><div class="runs-list">${list.map(r=>{const can=selectable(r,picks),on=selected.includes(r.id),open=detail===r.id;return `<div class="run-row"><input type="checkbox" class="tick" data-bench-field="pick" data-run="${esc(r.id)}" aria-label="Compare the run of ${esc(when(r.started))}" ${on?'checked':''} ${can?'':'disabled'}><button class="gp" data-bench="detail" data-run="${esc(r.id)}" aria-expanded="${open}"><span><b>${esc(trackName(r.track))}</b><small>${esc(when(r.started))} · ${configName(r.variant)} · ${r.warmup?'warm-up':`run ${r.repeat}`}</small></span><span class="end"><b>${r.numbers?`${num(r.numbers.fps)} FPS`:STATUS[r.status]??r.status}</b>${r.numbers&&r.status!=='complete'?`<small>${STATUS[r.status]??r.status}</small>`:''}</span></button>${open?more(r):''}</div>`}).join('')}</div>`
 }
 function picture(){return report?`<div class="bench-report" role="dialog" aria-modal="true" aria-label="Benchmark picture"><div class="card"><img src="${report.url}" alt="Comparison of the selected runs"><div class="split"><span class="note" role="status">${esc(reportNote)}</span><div class="line"><button class="bt" data-bench="close">Close</button><button class="bt" data-bench="copy">Copy</button><button class="bt pri" data-bench="save">Save</button></div></div></div></div>`:''}
 function render(){
  const reason=running?'':why();
  return `<div class="page bench"><div class="head"><div class="line brand"><img src="/virage.png" alt="" width="52" height="52"><div><h1>Benchmark</h1><p class="sub">Powered by <button class="link" data-bench="link">VIrage ${esc(view.version)}</button> by The VIrage Team, GPLv3+</p></div></div>${running?`<button class="bt" data-bench="stop" ${stopping?'disabled':''}>${stopping?'Stopping…':'Stop'}</button>`:`<button class="bt pri" data-bench="start" ${reason?'disabled':''}>Start benchmark</button>`}</div>
${error?`<p class="alert" role="alert">${esc(error)}</p>`:''}${reason?`<p class="alert">${esc(reason)}</p>`:''}<p class="sub" id="bench-status" role="status" ${status?'':'hidden'}>${esc(status)}</p>
<div class="bench-cols"><div class="col">${view.installed||running?'':'<p class="note">The first run downloads VIrage from its GitHub page, about 6.4 MB.</p>'}${setup()}</div><div class="col results">${latest()}${history()}</div></div>${picture()}</div>`
 }
 async function refresh(){
  try{view=await invoke<Overview>('virage_history');loaded=true;selected=selected.filter(id=>view.runs.some(r=>r.id===id))}catch(e){error=String(e)}
  host.redraw()
 }
 let step='';
 function progress(text:string){
  if(!running)return;
  status=text;const line=document.getElementById('bench-status');if(line){line.hidden=false;line.textContent=text}
  // Another run has started: show the one before it.
  const now=/^Run \d+ of \d+/.exec(text)?.[0]??'';if(now&&now!==step){step=now;void refresh()}
 }
 async function start(){
  if(running||why())return;
  running=true;stopping=false;error='';status='Preparing…';step='';host.lock(true);host.redraw();
  try{if(await host.persist())status=await invoke<string>('virage_start',{config:host.config(),request:{track,repeats,warmup,uncapped,variants,adapter:host.adapter()}});else status=''}
  catch(e){error=String(e);status=''}
  finally{running=stopping=false;host.lock(false);await refresh()}
 }
 function closeReport(){if(report)URL.revokeObjectURL(report.url);report=null;reportNote=''}
 async function makeReport(){
  const runs=chosen();if(!runs.length)return;
  error='';closeReport();
  try{
   const blob=await renderReport(runs.map(r=>({name:`${configName(r.variant)}, run ${r.repeat}${r.status==='contaminated'?' (disturbed)':''}`,numbers:r.numbers!,settings:SAVED.filter(k=>r.settings[k]).map(k=>`${host.field(k).label}: ${label(k,r.settings[k])}`),about:[`VOID ${r.version}`,`VIrage ${r.virage}`,...(r.adapter?[r.adapter]:[])]})),trackName(runs[0].track));
   report={blob,url:URL.createObjectURL(blob)}
  }catch(e){error=`The picture could not be made. ${e}`}
  host.redraw()
 }
 async function saveReport(){
  const path=await save({title:'Save picture',defaultPath:`VOID-${chosen()[0]?.track??'benchmark'}.png`,filters:[{name:'PNG picture',extensions:['png']}]});
  if(!path||!report)return;
  const bytes=new Uint8Array(await report.blob.arrayBuffer());let text='';
  for(let i=0;i<bytes.length;i+=0x8000)text+=String.fromCharCode(...bytes.subarray(i,i+0x8000));
  await invoke('virage_save',{path,png:btoa(text)});reportNote='Saved'
 }
 async function click(d:DOMStringMap){
  const i=Number(d.index),id=d.run??'';
  switch(d.bench){
   case 'start':await start();return
   case 'stop':if(running&&!stopping){stopping=true;host.redraw();try{await invoke('benchmark_stop')}catch(e){stopping=false;error=String(e)}}break
   case 'link':await invoke('virage_link');return
   case 'folder':await invoke('virage_open',{id});return
   case 'delete':{const r=view.runs.find(r=>r.id===id);if(!r||running||!await ask(`Delete the run of ${when(r.started)} and its files?`,{title:'Delete run',kind:'warning'}))return;await invoke('virage_delete',{id});await refresh();return}
   case 'repeats':if(!running)repeats=i;break
   case 'add':if(!running&&variants.length<3)variants.push({});break
   case 'remove':if(!running)variants.splice(i,1);break
   case 'warmups':showWarmup=!showWarmup;break
   case 'detail':detail=detail===id?'':id;break
   case 'report':await makeReport();return
   case 'close':closeReport();break
   case 'copy':if(report)try{await navigator.clipboard.write([new ClipboardItem({'image/png':report.blob})]);reportNote='Copied'}catch(e){reportNote=`Not copied. ${e}`}break
   case 'save':try{await saveReport()}catch(e){reportNote=String(e)}break
  }
  host.redraw()
 }
 function change(t:HTMLInputElement|HTMLSelectElement){
  const d=t.dataset,on=(t as HTMLInputElement).checked;
  if(d.benchField==='pick'){const r=view.runs.find(r=>r.id===d.run);if(r)selected=on&&selectable(r,chosen())?[...selected,r.id]:selected.filter(x=>x!==r.id)}
  else if(!running)switch(d.benchField){
   case 'track':track=t.value;break
   case 'warmup':warmup=on;break
   case 'uncapped':uncapped=on;break
   case 'variant':{const v=variants[Number(d.index)];if(v&&d.setting){if(t.value)v[d.setting]=t.value;else delete v[d.setting]}break}
  }
  host.redraw()
 }
 /** Escape closes the picture. */
 function escape(){if(!report)return false;closeReport();host.redraw();return true}
 return {render,refresh,click,change,progress,escape}
}
