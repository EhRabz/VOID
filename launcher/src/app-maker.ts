import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import './app-maker.css'
import { trainerClasses } from './app-trainer-classes'
import { supportedNatives } from './app-native-supported'
import { commands, presets, trainerPresets, optionPresets, trainerCatalog, trainerGroups, searchCommands, fields, defaults, commandCode, vehicleModels } from './app-command-library'

type Row = {label:string,kind:'teleport'|'back'|'folder'|'lua'|'toggle'|'numeric',target?:string,code?:string,toggle?:boolean,value?:number,min?:number,max?:number,step?:number,confirm?:boolean}
type Page = {id:string,title:string,rows:Row[]}
// An app with `exe` opens a program of this PC on the phone instead of a menu.
// `sideways`: shown wide on the phone, which the character holds sideways.
type Exe = {path:string,args:string,zoom:number,close_on_leave:boolean,sideways?:boolean}
type App = {id:string,native_id:number,name:string,icon:string,pages:Page[],exe?:Exe}
const newAppId=()=>{try{return crypto.randomUUID()}catch{return 'app-'+Date.now().toString(36)+Math.random().toString(36).slice(2,10)}}
type Project = {apps:App[]}
type RowPicker = {query:string, choice:string, values:string[], error:string, pending:boolean, modelQuery?:string, modelClass?:string}
let pickers=new WeakMap<Row,RowPicker>()
const marker='-- void-app-command: '
function commandInfo(r:Row):{choice:string,values:string[],code:string}{
  const code=r.code??''
  if(r.kind!=='lua')return {choice:r.kind,values:[],code}
  if(code.startsWith(marker)){
    const end=code.indexOf('\n')
    if(end>0)try{
      const [name,label,category,values]=JSON.parse(decodeURIComponent(code.slice(marker.length,end))) as [string,string,string,string[]]
      const i=commands.findIndex(c=>c.name===name&&c.label===label&&c.category===category)
      if(i>=0&&Array.isArray(values)&&values.every(v=>typeof v==='string')&&commandCode(commands[i],values)===code.slice(end+1))return {choice:`cmd:${i}`,values,code:code.slice(end+1)}
    }catch{}
  }
  // Recognize existing 2.5.0 rows where the generated code matches the defaults.
  for(const {c,i} of commands.map((c,i)=>({c,i})).filter(({c})=>c.label.slice(0,36)===r.label))try{
    const values=defaults(c);if(commandCode(c,values)===code)return {choice:`cmd:${i}`,values,code}
  }catch{}
  return {choice:'lua',values:[],code}
}
function rowPicker(r:Row){let st=pickers.get(r);if(!st){const info=commandInfo(r);st={query:'',choice:info.choice,values:info.values,error:'',pending:false};pickers.set(r,st)}return st}
const builtins=[{value:'teleport',label:'Teleport to waypoint',search:'teleport to waypoint map'},{value:'back',label:'Return to Home',search:'return home back'},{value:'toggle',label:'Toggle option',search:'toggle switch on off option'},{value:'numeric',label:'Numeric option',search:'numeric number value slider option'},{value:'lua',label:'Custom Luau',search:'custom lua luau script code'}]
const commandLabel=(choice:string)=>choice.startsWith('cmd:')?commands[Number(choice.slice(4))]?.label??'Custom Luau':builtins.find(b=>b.value===choice)?.label??'Choose a command'
function option(value:string,label:string,selected:string){return `<option value="${esc(value)}" ${value===selected?'selected':''}>${esc(label)}</option>`}
// A native select cannot contain collapsible categories. Use an inline anchored
// dropdown with native disclosure controls, preserving the original command keys.
const categoryOrder=['Spawning & inventory','Player','Vehicle','NPC','Weapons','Police','World','Teleport','Money','Character','Objects','Camera & Graphics','Story','Audio','Phone actions','UI & HUD','Game & Systems','Advanced','Not implemented yet']
const categoryMap:Record<string,string>={PLAYER:'Player',ATTRIBUTE:'Player',VEHICLE:'Vehicle',AITRANSPORT:'Vehicle',PED:'NPC',TASK:'NPC',PERSCHAR:'NPC',POPULATION:'NPC',FLOCK:'NPC',AICOVERPOINT:'NPC',ANIMSCENE:'NPC',ANIMSCRIPT:'NPC',IK:'NPC',WEAPON:'Weapons',LAW:'Police',CLOCK:'World',MISC:'World',FIRE:'World',WATER:'World',INTERIOR:'World',PATH:'World',VOLUME:'World',MAP:'World',OBJECT:'Objects',ENTITY:'Objects',PROPSET:'Objects',PHYSICS:'Objects',SHAPETEST:'Objects',DECORATOR:'Objects',CAM:'Camera & Graphics',CAMERA:'Camera & Graphics',GRAPHICS:'Camera & Graphics',TXD:'Camera & Graphics',AUDIO:'Audio',MOBILE:'Phone actions',HUD:'UI & HUD',DATABINDING:'UI & HUD',UIAPPS:'UI & HUD',UIEVENTS:'UI & HUD',UILOG:'UI & HUD',LOCALIZATION:'UI & HUD',INVENTORY:'Game & Systems',ITEMDATABASE:'Game & Systems',ITEMSETS:'Game & Systems',COLLECTABLE:'Game & Systems',STATS:'Game & Systems',UNLOCK:'Game & Systems',SCRIPT:'Game & Systems',STREAMING:'Game & Systems',EVENT:'Game & Systems',DATAFILE:'Game & Systems',PAD:'Game & Systems',DLC:'Game & Systems',NETWORK:'Advanced',SOCIALCLUB:'Advanced',DEBUG:'Advanced',SYSTEM:'Advanced',BUILTIN:'Advanced',VISE:'Advanced'}
const rawOnly=(name:string)=>/^(?:_?[A-Z][A-Z0-9]*_)?(?:0x)?[0-9a-f]{8,}$/i.test(name.split('::').pop()??'')
const supportedNames=new Set([...supportedNatives,...trainerPresets.map(c=>c.name),'VOID::HEAL','VOID::REPAIR_VEHICLE','VOID::CLEAN_VEHICLE','VOID::CLEAR_WANTED','VOID::NOTIFY','CLOCK::SET_CLOCK_TIME','CLOCK::PAUSE_CLOCK','MISC::CLEAR_OVERRIDE_WEATHER','MISC::CLEAR_WEATHER_TYPE_PERSIST'])
const isAvailable=(c:typeof commands[number])=>supportedNames.has(c.name)&&!!c.sig
const visibleCount=commands.filter(c=>!rawOnly(c.name)&&isAvailable(c)).length+4
function choiceButton(value:string,label:string,i:number,st:RowPicker,available=true){return `<button type="button" class="am-command-option${st.choice===value?' am-chosen':''}" data-am="pick-command" data-i="${i}" data-choice="${esc(value)}" aria-pressed="${st.choice===value}" ${available?'':'disabled title="No standalone VOID executor yet"'}>${esc(label)}</button>`}
function allOptions(st:RowPicker,i:number){
 const words=st.query.trim().toLowerCase().replace(/_/g,' ').split(/\s+/).filter(Boolean)
 const searching=words.length>0, basic=builtins.filter(b=>words.every(w=>b.search.includes(w)))
 const results=searchCommands(st.query,'All',false).filter(({c})=>!rawOnly(c.name))
 const sections=new Map<string,string[]>()
 function add(category:string,html:string){let items=sections.get(category);if(!items){items=[];sections.set(category,items)}items.push(html)}
 for(const b of basic){const available=b.value!=='lua';add(available?(b.value==='teleport'?'World':'Phone actions'):'Not implemented yet',choiceButton(b.value,b.label,i,st,available))}
 for(const {c,i:ci} of results){const preset=ci<presets.length;const available=isAvailable(c);const group=!available?'Not implemented yet':isSpawnCommand(c.name)?'Spawning & inventory':preset?c.category:(categoryMap[c.category]??'Advanced');add(group,choiceButton(`cmd:${ci}`,c.label,i,st,available))}
 const html=categoryOrder.filter(k=>sections.has(k)).map(k=>{const items=sections.get(k)!;return `<details class="am-command-category" ${(searching&&k!=='Not implemented yet')||k==='Spawning & inventory'?'open':''}><summary>${esc(k)} <span>${items.length}</span></summary><div class="am-command-options">${items.join('')}</div></details>`}).join('')
 return {html:html||'<p class="am-no-results">No matching commands.</p>',count:basic.length+results.length}
}
function fillDropdown(root:HTMLElement,i:number){const r=page().rows[i];if(!r||r.kind==='folder')return;const st=rowPicker(r),menu=root.querySelector<HTMLElement>(`[data-am-menu="${i}"]`);if(!menu)return;const result=allOptions(st,i);menu.innerHTML=result.html;menu.dataset.loaded='1';const count=root.querySelector<HTMLElement>(`[data-am-count="${i}"]`);if(count)count.textContent=`${result.count.toLocaleString()} matching commands`}
function closeDropdowns(root:HTMLElement,except?:number){root.querySelectorAll<HTMLDetailsElement>('.am-command-picker[open]').forEach(d=>{if(Number(d.dataset.i)!==except)d.open=false})}
// A row set to one of a command's picks is named after it, such as Weather: Rain.
function pickRowLabel(c:typeof commands[number],value=''){const pick=value==='toggle'?undefined:c.picks?.find(([v])=>v===value);return (pick?c.label+': '+pick[1]:c.label).slice(0,36)}
function commitCommand(r:Row,st:RowPicker){
  if(!st.choice.startsWith('cmd:')){r.kind=st.choice as Row['kind'];r.label=commandLabel(st.choice);r.target='';r.code=r.kind==='lua'?(commandInfo(r).code||'vise.log("App action executed")'):'';if(r.kind==='toggle')r.toggle=r.toggle??false;if(r.kind==='numeric'){r.value=r.value??0;r.min=r.min??0;r.max=r.max??100;r.step=r.step??1}st.pending=false;return}
  const c=commands[Number(st.choice.slice(4))];if(!c)throw Error('Command not found')
  const generated=commandCode(c,st.values)
  const code=marker+encodeURIComponent(JSON.stringify([c.name,c.label,c.category,st.values]))+'\n'+generated
  if(new TextEncoder().encode(code).length>4096)throw Error('Command exceeds the 4096-byte Luau limit')
  r.kind='lua';r.target='';r.label=pickRowLabel(c,st.values[0]);r.code=code;st.pending=false
}
function applyParameter(r:Row,st:RowPicker,index:number,value:string){
  const picked=commands[Number(st.choice.slice(4))],auto=!!picked?.picks&&r.label===pickRowLabel(picked,st.values[index])
  st.values[index]=value;st.pending=true
  try{const c=commands[Number(st.choice.slice(4))];if(c&&modelOptions(c).length&&!st.values[0])throw Error('Choose a name from the list first');const label=r.label;commitCommand(r,st);if(!auto)r.label=label;st.error=''}catch(err){st.error=String(err)}
}
const isSpawnCommand=(name:string)=>/^VOID::TRAINER_(SPAWN_|GIVE_)/.test(name)
const modelOptions=(c:typeof commands[number])=>trainerCatalog(c.name)
const modelKey=(s:string)=>s.toLowerCase().replace(/^0x0+/,'0x')
function namedModel(c:typeof commands[number],value:string){
  const entries=modelOptions(c)
  const match=entries.find(m=>modelKey(m.hash)===modelKey(value))
  if(!match)return undefined
  const same=entries.filter(m=>m.name===match.name)
  return same.length>1?match.name+' (variant '+(same.indexOf(match)+1)+')':match.name
}
function modelRowLabel(c:typeof commands[number],value:string){
  const name=namedModel(c,value)
  if(!name)return c.label.slice(0,36)
  const verb=c.name.endsWith('GIVE_AMMO')?'Ammo for ':c.name.includes('::TRAINER_GIVE_')?'Give ':'Spawn '
  return (verb+name).slice(0,36)
}
// The class a name is in; those the trainer has in none come last.
const classOf=new Map(Object.entries(trainerClasses).map(([k,list])=>[k,new Map(list.flatMap(g=>g.hashes.map(h=>[modelKey(h),g.name] as const)))]))
function modelClass(c:typeof commands[number],hash:string){return classOf.get(c.name.endsWith('SPAWN_VEHICLE')?'vehicles':'weapons')!.get(modelKey(hash))??'Other'}
function modelList(c:typeof commands[number],value:string,query:string,only=''){
  const entries=modelOptions(c),words=query.toLowerCase().trim().split(/\s+/).filter(Boolean)
  const names=new Map<string,number>(),seen=new Map<string,number>()
  for(const m of entries)names.set(m.name,(names.get(m.name)??0)+1)
  const groups=trainerGroups(c.name),grouped=new Map([...groups.map(g=>g.name),'Other'].map(n=>[n,[] as string[]]))
  const matching=entries.flatMap(m=>{
    const variant=(seen.get(m.name)??0)+1;seen.set(m.name,variant)
    const label=names.get(m.name)!>1?m.name+' (variant '+variant+')':m.name
    const group=groups.length?modelClass(c,m.hash):''
    if((only&&group!==only)||!words.every(w=>(label+' '+group).toLowerCase().includes(w)))return []
    const html=option(m.hash,label,modelKey(m.hash)===modelKey(value)?m.hash:value)
    if(groups.length)grouped.get(group)!.push(html)
    return [html]
  })
  if(groups.length)return {html:[...grouped].filter(([,items])=>items.length).map(([name,items])=>`<optgroup label="${esc(name)}">${items.join('')}</optgroup>`).join(''),count:matching.length}
  return {html:matching.join(''),count:matching.length}
}
/** Lines the list shows: as many as it has, category names too, and it scrolls from the ninth. One line would be a dropdown. */
const listLines=(html:string)=>Math.min(8,Math.max(2,html.match(/<opt(ion|group)/g)?.length??0))
function modelPicker(c:typeof commands[number],st:RowPicker,i:number){
  const value=st.values[0]??'',current=namedModel(c,value),result=modelList(c,value,st.modelQuery??'',st.modelClass),groups=trainerGroups(c.name)
  const classes=groups.length?`<select data-am-model-class="${i}" data-i="${i}" aria-label="Category">${option('','All categories',st.modelClass??'')}${[...groups.map(g=>g.name),'Other'].map(n=>option(n,n,st.modelClass??'')).join('')}</select>`:''
  return `<div class="am-model-picker"><label for="am-model-search-${i}">${esc(c.labels?.[0]??'Model')}</label><input id="am-model-search-${i}" type="search" data-am-input="model-search" data-i="${i}" value="${esc(st.modelQuery??'')}" placeholder="Search by name…" autocomplete="off">${classes}<div class="am-model-selection"><span>Selected:</span> <strong data-am-model-name="${i}">${esc(current??(value?'Custom model (saved)':'Choose a model below'))}</strong></div><select size="${listLines(result.html)}" data-am-model-select="${i}" data-i="${i}" aria-label="${esc(c.labels?.[0]??'Model')}">${result.html}</select><small class="am-match-count" data-am-model-count="${i}">${result.count.toLocaleString()} results · Select a name</small></div>`
}
function selectModel(r:Row,st:RowPicker,c:typeof commands[number],hash:string){
  if(!namedModel(c,hash))return
  const previous=st.values[0]??'',oldLabel=r.label
  const auto=oldLabel===c.label.slice(0,36)||oldLabel===modelRowLabel(c,previous)||commandInfo(r).choice!==st.choice
  applyParameter(r,st,0,hash)
  if(auto)r.label=modelRowLabel(c,hash)
}
function rowControls(r:Row,i:number){
  if(r.kind==='folder')return `<button type="button" data-am="open-folder" data-i="${i}">Open folder →</button>`
  const st=rowPicker(r),c=st.choice.startsWith('cmd:')?commands[Number(st.choice.slice(4))]:undefined
  const fs=c?fields(c):[]
  const trainerOptions=c?modelOptions(c):[];
  const args=c?.sig&&fs.length?`<div class="am-inline-args">${fs.map((t,j)=>{
    if(j===0&&trainerOptions.length)return modelPicker(c,st,i)
    const label=c.labels?.[j]??`Argument ${j+1} (${t})`,value=st.values[j]??''
    if(t==='pick')return `<label>${esc(label)}<select data-am-arg="${j}" data-i="${i}">${c.picks!.map(([v,n])=>option(v,n,value)).join('')}</select></label>`
    return `<label>${esc(label)}${t==='b'||t==='h'?`<select data-am-arg="${j}" data-i="${i}">${(t==='b'?['true','false']:['player','vehicle']).map(v=>option(v,v==='player'?'Current player':v==='vehicle'?'Current vehicle':v,value)).join('')}</select>`:`<input data-am-arg="${j}" data-i="${i}" value="${esc(value)}" ${c.custom==='spawnVehicle'&&j===0?`list="am-vehicle-models-${i}"`:''} placeholder="${t==='u32'?'Number or joaat:NAME':t==='v3'?'X, Y, Z':t==='u64'||t==='i64'?'0x…':''}">`}</label>`
  }).join('')}${c.custom==='spawnVehicle'?`<datalist id="am-vehicle-models-${i}">${vehicleModels.map(m=>`<option value="${esc(m.hash)}">${esc(m.name)}</option>`).join('')}</datalist>`:''}${c.name==='VOID::TRAINER_SPAWN_PROP'?'<small class="am-command-note">Advanced: no named object catalog is available in the supplied source.</small>':''}</div>`:''

  return `<details class="am-command-picker" data-i="${i}"><summary data-am-picker="${i}" aria-label="Command for row ${i+1}"><span data-am-current="${i}">${esc(commandLabel(st.choice))}</span></summary><div class="am-command-menu" data-am-menu="${i}"></div></details><input type="search" data-am-input="search" data-i="${i}" placeholder="Search commands…" aria-label="Search commands for row ${i+1}" value="${esc(st.query)}"><small class="am-match-count" data-am-count="${i}">${st.query?'Open dropdown for matches':`${visibleCount.toLocaleString()} commands`}</small>${c&&!isAvailable(c)?'<small class="am-command-note">This saved command has no standalone VOID executor.</small>':c&&!c.sig?`<small class="am-command-note">Advanced Luau: configure the calling convention before publishing.</small>`:''}${args}${c?.hint?`<small class="am-command-note">${esc(c.hint)}</small>`:''}${c?.name==='VOID::TRAINER_NOCLIP_TOGGLE'?'<small class="am-command-note">Close the phone to fly: WASD, Space up, Ctrl down, Shift boost. Run again to turn off.</small>':''}${st.choice==='teleport'?'<small class="am-command-note">Set a map waypoint or add a marker before activating this action.</small>':''}${c?.name==='VOID::TRAINER_REMOVE_PLAYER_ALL_CLOTHING'?'<small class="am-command-note">Original local adult story protagonist only. Restore clothing through the in-game wardrobe. Experimental: body masking may need a wardrobe refresh.</small>':''}${c?.name==='VOID::TRAINER_REMOVE_NEARBY_ALL_CLOTHING'?'<small class="am-command-note">Applies to nearby NPCs; the player is unaffected. Experimental.</small>':''}${c?.name.includes('REMOVE_')&&c.name.endsWith('OUTERWEAR')?'<small class="am-command-note">Removes supported accessories and jackets over an existing shirt. Keeps base clothing intact.</small>':''}<p class="am-inline-error" data-am-error="${i}" role="status">${esc(st.error||(st.pending?'Correct the command parameters before publishing.':''))}</p>${r.kind==='lua'&&st.choice==='lua'?`<textarea data-am-input="code" data-i="${i}" rows="4" maxlength="4096" spellcheck="false" placeholder='vise.log("Hello from my app")'>${esc(commandInfo(r).code)}</textarea>`:''}`
}
const W=512,H=1024,MAX_FRAMES=2048
const blankRow=():Row=>({label:'Return to Home',kind:'back'})
let activeRoot:HTMLElement|null=null
// A ready-made app with everything the trainer has, sorted as it sorts them. The phone shows six rows a page, so longer lists go on under More.
function trainerApp():App{
  const pages:Page[]=[]
  const folder=(label:string,rows:Row[]):Row=>({label:label.slice(0,36),kind:'folder',target:add(label,rows)})
  function add(title:string,rows:Row[],id=`page_t${pages.length}`){
    const pg:Page={id,title:title.slice(0,32),rows:[]};pages.push(pg)
    pg.rows=rows.length>6?[...rows.slice(0,5),folder('More…',rows.slice(5))]:rows
    // The title above is this list's own on every page of it.
    if(rows.length>6)pages.find(x=>x.id===pg.rows[5].target)!.title=pg.title
    return id
  }
  const row=(c:typeof commands[number],values:string[],label:string,confirm=false):Row=>{const r:Row={label:'',kind:'lua'};commitCommand(r,{query:'',choice:`cmd:${commands.indexOf(c)}`,values,error:'',pending:true});r.label=label.slice(0,36);if(confirm)r.confirm=true;return r}
  const preset=(key:string)=>trainerPresets.find(c=>c.name==='VOID::TRAINER_'+key)!
  const byClass=(key:string,rest:string[])=>{const c=preset(key);return trainerGroups(c.name).map(g=>()=>folder(g.name,g.hashes.map(h=>row(c,[h,...rest],namedModel(c,h)??g.name))))}
  const options=(category:string)=>optionPresets.filter(c=>c.category===category).map(c=>()=>{
    const saves=/_PROFILE$/.test(c.name)
    return c.picks&&c.picks[0][0]!=='toggle'?folder(c.label,c.picks.map(([v,n])=>row(c,[v],n,saves))):row(c,defaults(c),c.label)
  })
  const make=(list:(()=>Row)[])=>list.map(f=>f())
  pages.push({id:'home',title:'Trainer',rows:[]})
  const loadout=preset('GIVE_LOADOUT')
  const sections:[string,(()=>Row)[]][]=[
    ['Spawn a vehicle',byClass('SPAWN_VEHICLE',[])],
    ['Give a weapon',[()=>folder('Sets of weapons',loadout.picks!.map(([v,n])=>row(loadout,[v],n))),...byClass('GIVE_WEAPON',['100','true'])]],
    ['Player',options('Player')],['Vehicle',options('Vehicle')],['Weapons',options('Weapons')],['Police',options('Police')],['World',options('World')],['Teleport',options('Teleport')],['Money',options('Money')],['Character',options('Character')],['Camera & HUD',options('Camera & Graphics')],['Story',options('Story')],
  ]
  const all=sections.map(([name,list])=>folder(name,make(list)))
  pages[0].rows=[...all.slice(0,5),folder('More…',all.slice(5))]
  return {id:newAppId(),native_id:0,name:'Trainer',icon:'',pages}
}
function addTrainer(){if(!draft||draft.apps.length>=12)return;draft.apps.push(trainerApp());appIndex=draft.apps.length-1;pageId='home';selected=0;status='Trainer app added. Press Live Push to put it on the phone now, or Save for the next start.'}
let draft:Project|null=null, appIndex=0, pageId='home', selected=0, ready=false, busy=false, status='', published=false
const esc=(s:string)=>s.replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!))
const count=()=>(draft?.apps.reduce((n,a)=>n+a.pages.reduce((m,p)=>m+p.rows.length,0),0)??0)
const image=(url:string)=>new Promise<HTMLImageElement>((resolve,reject)=>{const im=new Image();im.onload=()=>resolve(im);im.onerror=()=>reject(new Error('Could not decode icon'));im.src=url})

function rounded(c:CanvasRenderingContext2D,x:number,y:number,w:number,h:number,r:number,fill:string,stroke?:string){c.beginPath();c.roundRect(x,y,w,h,r);c.fillStyle=fill;c.fill();if(stroke){c.strokeStyle=stroke;c.lineWidth=2;c.stroke()}}
function text(c:CanvasRenderingContext2D,s:string,x:number,y:number,max:number,size:number,color='#fff',bold=false){c.font=`${bold?'700':'400'} ${size}px Segoe UI, Arial, sans-serif`;c.fillStyle=color;c.textBaseline='middle';let t=s;while(t.length>1&&c.measureText(t).width>max)t=t.slice(0,-1);if(t!==s){while(t.length>1&&c.measureText(t+'…').width>max)t=t.slice(0,-1);t+='…'}c.fillText(t,x,y)}
const exeFile=(p:string)=>p.split(/[\\/]/).pop()??p
const exeZooms=[75,90,100,110,125,150,175,200,250]
function exeControls(x:Exe){
  const zooms=exeZooms.includes(x.zoom)?exeZooms:[...exeZooms,x.zoom].sort((a,b)=>a-b)
  return `<h3>PC program</h3><div class="am-exe-file"><div><strong>${esc(exeFile(x.path))}</strong><small>${esc(x.path)}</small></div><button type="button" data-am="pick-exe">Change .exe…</button></div><label>Start options (optional)<input data-am-exe="args" value="${esc(x.args)}" maxlength="1024" spellcheck="false" placeholder="Extra command line options"></label><label>Size on the phone<select data-am-exe="zoom">${zooms.map(z=>option(String(z),`${z}%${z===125?' (normal)':''}`,String(x.zoom))).join('')}</select></label><label class="am-check"><input type="checkbox" data-am-exe="sideways" ${x.sideways?'checked':''}><span>Project sideways<small>Your character turns the phone sideways and the program fills its screen in widescreen.</small></span></label><label class="am-check"><input type="checkbox" data-am-exe="close" ${x.close_on_leave?'checked':''}>Close the program when I leave the app</label><ul class="am-exe-help"><li>The program opens behind the game, and its window shows on the phone.</li><li>Mouse and keyboard go to the program. Esc or F12 goes back to the phone.</li><li>Controller: left stick moves the pointer, A clicks, X right-clicks, Y is Enter, right stick scrolls, B goes back.</li><li>Most PC games, and programs that run as administrator, can't be used this way.</li></ul>`
}
// Reads the picked program's name and icon. Returns undefined when nothing was picked.
async function chooseExe():Promise<{path:string,name:string,icon:string}|undefined>{
  const path=await open({multiple:false,directory:false,title:'Choose a program for the phone',filters:[{name:'Programs',extensions:['exe']}]})
  if(typeof path!=='string')return undefined
  const info=await invoke<{name:string,icon:string}>('app_exe_info',{path})
  return {path,name:info.name||'Program',icon:info.icon}
}
async function addExe(){
  try{
    const got=await chooseExe()
    if(!got||!draft||draft.apps.length>=12)return
    draft.apps.push({id:newAppId(),native_id:0,name:got.name,icon:got.icon,pages:[{id:'home',title:'Main menu',rows:[blankRow()]}],exe:{path:got.path,args:'',zoom:125,close_on_leave:false,sideways:false}})
    appIndex=draft.apps.length-1;pageId='home';selected=0;status=`${got.name} added — save or Live Push to put it on the phone`
  }catch(err){status=String(err)}
  if(activeRoot?.isConnected)render(activeRoot)
}
async function changeExe(target:App){
  try{
    const got=await chooseExe()
    if(!got||!target.exe||!draft?.apps.includes(target))return
    target.exe.path=got.path;target.name=got.name;if(got.icon)target.icon=got.icon
    status='Program changed — save or Live Push to apply'
  }catch(err){status=String(err)}
  if(activeRoot?.isConnected)render(activeRoot)
}
function drawExe(c:CanvasRenderingContext2D,a:App,im:HTMLImageElement){
  c.fillStyle='#08080a';c.fillRect(0,0,W,H);rounded(c,0,44,W,956,0,'#14161e');drawIcon(c,im,186,330,140);c.textAlign='center';text(c,a.name,256,520,440,34,'#fff',true);text(c,exeFile(a.exe!.path),256,566,440,22,'#a0a9bd');text(c,"The program's window shows here",256,640,460,22,'#a8b2c3');text(c,'ESC / B   •   BACK',256,960,460,22,'#a8b2c3');c.textAlign='left'
}
function drawExeWide(c:CanvasRenderingContext2D,a:App,im:HTMLImageElement){
  c.fillStyle='#14161e';c.fillRect(0,0,H,W);drawIcon(c,im,452,76,120);c.textAlign='center';text(c,a.name,512,252,900,38,'#fff',true);text(c,exeFile(a.exe!.path),512,304,900,26,'#a0a9bd');text(c,"The program's window shows here",512,376,900,28,'#a8b2c3');text(c,'ESC / B   •   BACK',512,464,900,26,'#a8b2c3');c.textAlign='left'
}
async function appIcon(a:App,i:number){return image(a.icon || '/app-maker-default.png')}
function drawIcon(c:CanvasRenderingContext2D,im:HTMLImageElement,x:number,y:number,size:number){c.save();c.beginPath();c.roundRect(x,y,size,size,18);c.clip();c.fillStyle='#22192b';c.fillRect(x,y,size,size);c.drawImage(im,x,y,size,size);c.restore()}
function drawMenu(c:CanvasRenderingContext2D,a:App,p:Page,sel:number,im:HTMLImageElement){
  c.fillStyle='#0e1119';c.fillRect(0,0,W,H);rounded(c,26,38,460,122,28,'#191c2a');drawIcon(c,im,48,63,74);text(c,a.name,145,98,315,44,'#fff',true);text(c,'VOID APP',147,139,310,18,'#a0a9bd',true);text(c,p.title,30,226,452,33,'#fff',true)
  const gap=12, rowH=Math.min(120,Math.floor((570-gap*(p.rows.length-1))/p.rows.length));
  p.rows.forEach((r,i)=>{const y=265+i*(rowH+gap);rounded(c,30,y,452,rowH,20,i===sel?'#30203f':'#191d28',i===sel?'#d56df3':'#414858');text(c,r.label,50,y+rowH/2,402,r.label.length>26?23:27,'#fff',true);if(r.kind==='folder')text(c,'›',450,y+rowH/2,25,28,'#e0b5f8',true)})
  c.strokeStyle='#414858';c.lineWidth=2;c.beginPath();c.moveTo(30,854);c.lineTo(482,854);c.stroke();c.textAlign='center';text(c,'↑ / ↓  SELECT',256,892,450,25,'#d7dce6',true);text(c,'A / ENTER   •   B / BACK',256,938,460,22,'#a8b2c3');c.textAlign='left';rounded(c,169,977,174,8,4,'#f2f2f7')
}
function page(){return draft!.apps[appIndex].pages.find(p=>p.id===pageId)??draft!.apps[appIndex].pages[0]}
function setStatus(root:HTMLElement,s:string){status=s;const el=root.querySelector<HTMLElement>('.am-status');if(el)el.textContent=s}
function delTree(a:App,id:string){const p=a.pages.find(p=>p.id===id);if(p)for(const r of p.rows)if(r.kind==='folder'&&r.target)delTree(a,r.target);a.pages=a.pages.filter(p=>p.id!==id)}
async function preview(root:HTMLElement){if(!draft)return;const a=draft.apps[appIndex],pg=page(),sel=Math.min(selected,pg.rows.length-1);const c=root.querySelector<HTMLCanvasElement>('canvas');if(!c)return;try{const im=await appIcon(a,appIndex);if(!c.isConnected)return;if(a.exe){(a.exe.sideways?drawExeWide:drawExe)(c.getContext('2d')!,a,im);return}drawMenu(c.getContext('2d')!,a,pg,sel,im)}catch{}}
function render(root:HTMLElement){if(!draft){root.innerHTML=`<section class="am"><h1>Phone</h1><p class="am-status">${esc(status||'Loading…')}</p></section>`;return}
  if(!draft.apps.length){root.innerHTML=`<section class="am"><h1>Phone</h1><p>No custom apps yet. ${esc(status)}</p><button id="am-first">+ Add app</button> <button id="am-first-trainer">+ Add the Trainer app</button> <button id="am-first-exe">+ Add .exe from this PC…</button> <button id="am-empty-save">Save empty app list</button></section>`;root.querySelector<HTMLButtonElement>("#am-empty-save")!.onclick=async()=>{try{await invoke("app_save",{drafts:[]});status="Saved empty app list";render(root)}catch(e){status=String(e);render(root)}};root.querySelector<HTMLButtonElement>("#am-first-trainer")!.onclick=()=>{addTrainer();render(root)};root.querySelector<HTMLButtonElement>("#am-first-exe")!.onclick=()=>void addExe();root.querySelector<HTMLButtonElement>("#am-first")!.onclick=()=>{draft!.apps.push({id:newAppId(),native_id:0,name:"New App",icon:"",pages:[{id:"home",title:"Main menu",rows:[blankRow()]}]});appIndex=0;pageId="home";render(root)};return}const a=draft.apps[appIndex],pg=page();pageId=pg.id;selected=Math.min(selected,pg.rows.length-1);
  root.innerHTML=`<section class="am"><div class="am-heading"><div><h1>Phone</h1><p>Put menus or programs from this PC on the in-game phone. ${draft.apps.length} of 12 apps.</p></div><span>${count()} menu rows</span></div><div class="am-layout"><aside class="am-sidebar"><h3>Apps</h3>${draft.apps.map((ap,i)=>`<button type="button" class="am-app ${i===appIndex?'am-active':''}" data-am="app" data-i="${i}"><img src="${esc(ap.icon||'/app-maker-default.png')}" alt="">${esc(ap.name)}</button>`).join('')}<button type="button" data-am="new-app" ${draft.apps.length>=12?'disabled':''}>Add a menu app</button><button type="button" data-am="new-trainer" ${draft.apps.length>=12?'disabled':''}>Add the Trainer app</button><button type="button" data-am="new-exe" ${draft.apps.length>=12?'disabled':''}>Add a PC program</button><button type="button" data-am="delete-app" ${draft.apps.length===0?'disabled':''}>Remove app</button>${a.exe?'':`<h3>Pages</h3><div class="am-pages">${a.pages.map(p=>`<button type="button" class="${p.id===pageId?'am-active':''}" data-am="page" data-id="${esc(p.id)}">${esc(p.title)}</button>`).join('')}</div>`}</aside><div class="am-editor"><label>App name<input id="am-name" value="${esc(a.name)}" maxlength="24"></label><label>Icon (PNG/JPEG/WebP)<input id="am-icon" type="file" accept="image/png,image/jpeg,image/webp"></label>${a.exe?exeControls(a.exe):`<label>Page title<input id="am-title" value="${esc(pg.title)}" maxlength="32"></label><h3>Menu rows</h3>${pg.rows.map((r,i)=>`<div class="am-row ${selected===i?'am-active':''}" data-i="${i}"><div class="am-row-top"><button type="button" data-am="highlight" data-i="${i}">${i+1}</button><input data-am-input="label" data-i="${i}" maxlength="36" value="${esc(r.label)}" aria-label="Row label"><button type="button" data-am="up" data-i="${i}" ${i===0?'disabled':''}>↑</button><button type="button" data-am="down" data-i="${i}" ${i===pg.rows.length-1?'disabled':''}>↓</button><button type="button" data-am="delete-row" data-i="${i}" ${pg.rows.length===1?'disabled':''}>×</button></div>${rowControls(r,i)}</div>`).join('')}<div class="am-actions"><button type="button" data-am="add-row" ${pg.rows.length>=6||count()>=MAX_FRAMES?'disabled':''}>+ Action</button><button type="button" data-am="add-folder" ${pg.rows.length>=6||count()+2>MAX_FRAMES?'disabled':''}>+ Folder</button></div>`}</div><div class="am-preview">${a.exe?.sideways?'<h3>Sideways preview</h3><canvas class="am-wide" width="1024" height="512"></canvas>':'<h3>Phone preview</h3><canvas width="512" height="1024"></canvas>'}</div></div><div class="am-actions am-footer"><button type="button" class="am-publish" data-am="live-push" ${!ready||busy?'disabled':''}>${busy?'Pushing…':'Live Push'}</button><button type="button" data-am="publish" ${!ready||busy?'disabled':''}>Save</button><button type="button" data-am="restore" ${busy?'disabled':''}>Reload saved</button><span class="am-status" role="status">${esc(status)}</span></div><p class="am-note">Save keeps your apps for the next start. Live Push puts them in the running game and confirms when they are there.</p></section>`;
  const list=root.querySelector<HTMLElement>('.am-pages'),shown=root.querySelector<HTMLElement>('.am-pages .am-active');if(list&&shown)list.scrollTop=shown.offsetTop-list.offsetTop
  // Pressing a command must not take the focus from the search box: what that sets off could redraw the list before the click lands.
  root.onmousedown=e=>{if((e.target as HTMLElement).closest('.am-command-option'))e.preventDefault()}
  // Open only one dropdown at a time. Category nodes are built lazily.
  root.onpointerdown=e=>{const t=e.target as HTMLElement;const picker=t.closest<HTMLDetailsElement>('.am-command-picker');const search=t.closest<HTMLElement>('input[data-am-input="search"]');closeDropdowns(root,picker?Number(picker.dataset.i):search?Number(search.dataset.i):undefined)}
  root.onkeydown=e=>{if(e.key==='Escape'){closeDropdowns(root);return}}
  root.querySelectorAll<HTMLDetailsElement>('.am-command-picker').forEach(d=>{d.ontoggle=()=>{if(d.open){const i=Number(d.dataset.i);closeDropdowns(root,i);const menu=d.querySelector<HTMLElement>('.am-command-menu');if(!menu?.dataset.loaded)fillDropdown(root,i)}}})
  root.oninput=e=>{const t=e.target as HTMLInputElement|HTMLTextAreaElement;if(!draft||busy)return;const x=draft.apps[appIndex].exe;if(t.dataset.amExe){if(x){if(t.dataset.amExe==='args')x.args=t.value;if(t.dataset.amExe==='zoom')x.zoom=Number(t.value)||125;if(t.dataset.amExe==='close')x.close_on_leave=(t as HTMLInputElement).checked;if(t.dataset.amExe==='sideways'){x.sideways=(t as HTMLInputElement).checked;render(root);root.querySelector<HTMLInputElement>('[data-am-exe="sideways"]')?.focus()}}return}const p=page(),i=Number(t.dataset.i),r=p.rows[i];
    if(t.dataset.amInput==='search'&&r){rowPicker(r).query=t.value;closeDropdowns(root,i);const picker=root.querySelector<HTMLDetailsElement>(`.am-command-picker[data-i="${i}"]`);if(picker)picker.open=true;fillDropdown(root,i);return}
    if(t.dataset.amInput==='model-search'&&r){const st=rowPicker(r),c=commands[Number(st.choice.slice(4))];if(!c)return;st.modelQuery=t.value;const result=modelList(c,st.values[0]??'',st.modelQuery,st.modelClass),list=root.querySelector<HTMLSelectElement>(`[data-am-model-select="${i}"]`);if(list){list.innerHTML=result.html;list.size=listLines(result.html);list.selectedIndex=Array.from(list.options).findIndex(o=>modelKey(o.value)===modelKey(st.values[0]??''))}const count=root.querySelector(`[data-am-model-count="${i}"]`);if(count)count.textContent=`${result.count.toLocaleString()} results · Select a name`;return}
    if(t.dataset.amArg!==undefined&&r){const st=rowPicker(r);applyParameter(r,st,Number(t.dataset.amArg),t.value);const label=root.querySelector<HTMLInputElement>(`input[data-am-input="label"][data-i="${i}"]`);if(label)label.value=r.label;const err=root.querySelector(`[data-am-error="${i}"]`);if(err)err.textContent=st.error;void preview(root);return}
    if(t.id==='am-name')draft.apps[appIndex].name=t.value;if(t.id==='am-title')p.title=t.value;if(t.dataset.amInput==='label'&&r)r.label=t.value;if(t.dataset.amInput==='code'&&r){r.code=t.value;const st=rowPicker(r);st.choice='lua';st.values=[];st.pending=false;st.error='';const current=root.querySelector<HTMLElement>(`[data-am-current="${i}"]`);if(current)current.textContent='Custom Luau';const menu=root.querySelector<HTMLElement>(`[data-am-menu="${i}"]`);if(menu)delete menu.dataset.loaded;root.querySelector(`[data-am-error="${i}"]`)!.textContent='';t.closest('.am-row')?.querySelector('.am-inline-args')?.remove();t.closest('.am-row')?.querySelector('.am-command-note')?.remove()}void preview(root)};
  root.onchange=async e=>{const t=e.target as HTMLInputElement|HTMLSelectElement;if(!draft||busy)return;const i=Number(t.dataset.i),r=page().rows[i];if(t.dataset.amModelClass!==undefined&&r){rowPicker(r).modelClass=t.value;render(root);return}if(t.dataset.amModelSelect!==undefined&&r){const st=rowPicker(r),c=commands[Number(st.choice.slice(4))];if(!c||!t.value)return;selectModel(r,st,c,t.value);const label=root.querySelector<HTMLInputElement>(`input[data-am-input="label"][data-i="${i}"]`);if(label)label.value=r.label;const name=root.querySelector(`[data-am-model-name="${i}"]`);if(name)name.textContent=namedModel(c,t.value)??'Choose a model below';const error=root.querySelector(`[data-am-error="${i}"]`);if(error)error.textContent=st.error;void preview(root);return}if(t.dataset.amArg!==undefined&&r){const st=rowPicker(r);applyParameter(r,st,Number(t.dataset.amArg),t.value);const err=root.querySelector(`[data-am-error="${i}"]`);if(err)err.textContent=st.error;return}if(t.id==='am-icon'){const file=(t as HTMLInputElement).files?.[0];if(!file)return;if(file.size>20*1024*1024){setStatus(root,'Icon must be under 20 MB.');return}const targetApp=draft.apps[appIndex];const url=URL.createObjectURL(file);try{const im=await image(url);const cv=document.createElement('canvas');cv.width=cv.height=128;const ctx=cv.getContext('2d')!;const size=Math.min(im.naturalWidth,im.naturalHeight);ctx.drawImage(im,(im.naturalWidth-size)/2,(im.naturalHeight-size)/2,size,size,0,0,128,128);if(!draft?.apps.includes(targetApp))return;targetApp.icon=cv.toDataURL('image/png');status='Icon imported — save or Live Push to apply';if(activeRoot?.isConnected)render(activeRoot)}catch(err){setStatus(root,String(err))}finally{URL.revokeObjectURL(url)}}};
  root.onclick=async e=>{const btn=(e.target as HTMLElement).closest<HTMLButtonElement>('button[data-am]');if(!btn||btn.disabled||!draft||busy)return;const cmd=btn.dataset.am,i=Number(btn.dataset.i),p=page(),app=draft.apps[appIndex];switch(cmd){
    case'pick-command':{const r=p.rows[i];if(!r)return;const st=rowPicker(r),choice=btn.dataset.choice!;st.query='';if(choice===st.choice)break;st.choice=choice;const c=choice.startsWith('cmd:')?commands[Number(choice.slice(4))]:undefined;st.values=c?defaults(c):[];st.modelQuery='';st.modelClass='';st.error='';st.pending=true;if(c&&modelOptions(c).length){st.values[0]='';r.label=c.label.slice(0,36);st.error='Choose a name from the list to assign the action.';selected=i;break}try{commitCommand(r,st);status=c&&!c.sig?'Advanced template selected. Configure its ABI before publishing.':'Command assigned.'}catch(err){st.error=String(err)}selected=i;break}
    case'app':appIndex=i;pageId='home';selected=0;break;
    case'page':pageId=btn.dataset.id!;selected=0;break;
    case'new-app':if(draft.apps.length<12){draft.apps.push({id:newAppId(),native_id:0,name:'New App',icon:'',pages:[{id:'home',title:'Main menu',rows:[blankRow()]}]});appIndex=draft.apps.length-1;pageId='home';selected=0}break;
    case'new-trainer':addTrainer();break;
    case'new-exe':if(draft.apps.length<12)await addExe();return;
    case'pick-exe':await changeExe(app);return;
    case'delete-app':if(draft.apps.length>0){draft.apps.splice(appIndex,1);appIndex=0;pageId='home';selected=0}break;
    case'highlight':selected=i;break;
    case'up':case'down':{const j=i+(cmd==='up'?-1:1);if(j>=0&&j<p.rows.length){[p.rows[i],p.rows[j]]=[p.rows[j],p.rows[i]];selected=j}break}
    case'delete-row':if(p.rows.length>1){const r=p.rows.splice(i,1)[0];if(r.kind==='folder'&&r.target)delTree(app,r.target)}break;
    case'add-row':if(p.rows.length<6&&count()<MAX_FRAMES){const row:Row={label:'New action',kind:'lua',code:''};const choice=commands.findIndex(c=>c.name==='VOID::NOTIFY');const st:RowPicker={query:'',choice:`cmd:${choice}`,values:defaults(commands[choice]),error:'',pending:false};commitCommand(row,st);pickers.set(row,st);p.rows.push(row);selected=p.rows.length-1}break;
    case'add-folder':if(p.rows.length<6&&count()+2<=MAX_FRAMES){const id='page_'+Date.now().toString(36)+'_'+Math.random().toString(36).slice(2,7);p.rows.push({label:'New folder',kind:'folder',target:id});app.pages.push({id,title:'New folder',rows:[blankRow()]});selected=p.rows.length-1}break;
    case'open-folder':pageId=p.rows[i].target!;selected=0;break;
    case'publish':case'live-push':{if(!ready)return;if(draft.apps.some(a=>a.pages.some(p=>p.rows.some(r=>pickers.get(r)?.pending)))){setStatus(root,'Correct invalid command parameters before publishing.');return;}busy=true;status=cmd==='live-push'?'Pushing apps to the game…':'Saving apps…';render(root);try{const snapshot=JSON.parse(JSON.stringify(draft)) as Project;const drafts=snapshot.apps.map(a=>({id:a.id,native_id:a.native_id,name:a.name,icon:a.icon,menu:JSON.stringify(a.pages),...(a.exe?{exe:a.exe}:{})}));if(cmd==='live-push'){status=await invoke<string>('app_live_push',{drafts})}else{await invoke('app_save',{drafts});status='Saved apps and cached icons locally'}published=true}catch(err){status=String(err)}finally{busy=false;if(activeRoot?.isConnected)render(activeRoot)}return}
    case'restore':{busy=true;render(root);try{draft=await loadProject();appIndex=0;pageId='home';selected=0;status='Reloaded saved apps';published=false}catch(err){status=String(err)}finally{busy=false;if(activeRoot?.isConnected)render(activeRoot)}return}
  }render(root)};

  // Prevent edits while generating and saving an immutable snapshot.
  if(busy)root.querySelectorAll<HTMLInputElement|HTMLTextAreaElement|HTMLSelectElement|HTMLButtonElement>('input,textarea,select,button').forEach(x=>x.disabled=true)
  void preview(root)
}
async function loadProject():Promise<Project>{const rows=await invoke<{id:string,native_id:number,name:string,icon:string,menu:string,exe?:Exe}[]>('app_drafts');return {apps:rows.map(a=>{let pages:Page[];try{pages=JSON.parse(a.menu);if(!Array.isArray(pages)||!pages.length||!pages.some(p=>p.id==='home'))throw Error('legacy')}catch{pages=[{id:'home',title:'Main menu',rows:a.menu.split(/\r?\n/).filter(Boolean).map(label=>({label,kind:'lua',code:''}))}];if(!pages[0].rows.length)pages[0].rows.push(blankRow())}return {id:a.id||newAppId(),native_id:a.native_id||0,name:a.name,icon:a.icon,pages,...(a.exe?{exe:a.exe}:{})}})}}
export function appMakerMount(root:HTMLElement){activeRoot=root;if(draft){render(root);return}status='Loading apps…';render(root);void loadProject().then(x=>{draft=x;ready=true;status='Local editor ready';if(activeRoot?.isConnected)render(activeRoot)}).catch(e=>{status=String(e);if(activeRoot?.isConnected)render(activeRoot)})}
