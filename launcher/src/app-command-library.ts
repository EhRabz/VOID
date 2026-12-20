import { nativeCatalog } from './app-native-catalog'
import { vehicleModels } from './app-vehicle-models'
export type Command = {name:string,label:string,category:string,hash:string,sig:string,note:string,values?:string[],labels?:string[],custom?:'spawnPed'|'spawnVehicle'|'manual'}
const pretty=(s:string)=>s.replace(/^_+/,'').toLowerCase().split('_').map(w=>w? w[0].toUpperCase()+w.slice(1):'').join(' ')
const indexed=new Map(nativeCatalog.map(r=>[r[0],r]))
function preset(category:string,label:string,name:string,sig:string,values:string[],labels:string[],note='Trainer preset using the validated native calling convention.'):Command {
 return {category,label,name,sig,values,labels,note,hash:indexed.get(name)?.[1]??''}
}
const p=preset
export const presets:Command[]=[
 p('Phone actions','Show notification','VOID::NOTIFY','str->',['Hello from VOID'],['Message'],'VOID built-in command. Runs in VOID\'s validated dispatcher; no VISF/VISE needed.'),
 p('Player','Restore health','VOID::HEAL','->',[],[],'VOID built-in command. Experimental native bridge; restores player health.'),
 p('Vehicle','Repair current vehicle (VOID)','VOID::REPAIR_VEHICLE','->',[],[],'VOID built-in command. Experimental native bridge; repairs the current vehicle.'),
 p('Vehicle','Clean current vehicle (VOID)','VOID::CLEAN_VEHICLE','->',[],[],'VOID built-in command.'),
 p('Police','Clear wanted level (VOID)','VOID::CLEAR_WANTED','->',[],[],'VOID built-in command.'),
 p('Player','God mode on','ENTITY::SET_ENTITY_INVINCIBLE','h,b->',['player','true'],['Target','Invincible']),
 p('Player','God mode off','ENTITY::SET_ENTITY_INVINCIBLE','h,b->',['player','false'],['Target','Invincible']),
 p('Player','Freeze player','ENTITY::FREEZE_ENTITY_POSITION','h,b->',['player','true'],['Target','Freeze']),
 p('Player','Unfreeze player','ENTITY::FREEZE_ENTITY_POSITION','h,b->',['player','false'],['Target','Freeze']),
 p('Player','Invisible player','ENTITY::SET_ENTITY_VISIBLE','h,b->',['player','false'],['Target','Visible']),
 p('Player','Visible player','ENTITY::SET_ENTITY_VISIBLE','h,b->',['player','true'],['Target','Visible']),
 p('Player','Restore stamina','PED::CHANGE_PED_STAMINA','h,f32->b',['player','100'],['Target','Amount']),
 p('Player','Clean blood','PED::CLEAR_PED_BLOOD_DAMAGE','h->',['player'],['Target']),
 p('Player','Clean dirt','PED::CLEAR_PED_ENV_DIRT','h->',['player'],['Target']),
 p('Player','Dry clothing','PED::CLEAR_PED_WETNESS','h->',['player'],['Target']),
 p('Player','Disable ragdoll','PED::SET_PED_CAN_RAGDOLL','h,b->',['player','false'],['Target','Can ragdoll']),
 p('Player','Enable ragdoll','PED::SET_PED_CAN_RAGDOLL','h,b->',['player','true'],['Target','Can ragdoll']),
 p('Player','Set movement rate','PED::SET_PED_MOVE_RATE_OVERRIDE','h,f32->',['player','1.5'],['Target','Multiplier'],'Some movement overrides may require repeated ticks.'),
 p('Player','Set heading (radians)','ENTITY::SET_ENTITY_HEADING','h,f32->',['player','0'],['Target','Heading (rad)']),
 p('Police','Clear wanted level','PLAYER::CLEAR_PLAYER_WANTED_LEVEL','h->',['player'],['Player']),
 p('Police','Set wanted level','PLAYER::SET_PLAYER_WANTED_LEVEL','h,i32->',['player','3'],['Player','Level']),
 p('Police','Never wanted (max 0)','PLAYER::SET_MAX_WANTED_LEVEL','i32->',['0'],['Maximum level']),
 p('Police','Restore max wanted','PLAYER::SET_MAX_WANTED_LEVEL','i32->',['6'],['Maximum level']),
 p('Police','Police ignore player','PLAYER::SET_POLICE_IGNORE_PLAYER','h,b->',['player','true'],['Player','Ignore']),
 p('Police','Police react to player','PLAYER::SET_POLICE_IGNORE_PLAYER','h,b->',['player','false'],['Player','Ignore']),
 p('Police','Everyone ignores player','PLAYER::SET_EVERYONE_IGNORE_PLAYER','h,b->',['player','true'],['Player','Ignore']),
 p('Police','Restore NPC reactions','PLAYER::SET_EVERYONE_IGNORE_PLAYER','h,b->',['player','false'],['Player','Ignore']),
 p('Weapons','Infinite ammo','WEAPON::_SET_PED_INFINITE_AMMO_ALL','h,b->',['player','true'],['Target','Enabled']),
 p('Weapons','Restore normal ammo','WEAPON::_SET_PED_INFINITE_AMMO_ALL','h,b->',['player','false'],['Target','Enabled']),
 p('Weapons','Infinite clip','WEAPON::_SET_PED_INFINITE_AMMO_CLIP','h,b->',['player','true'],['Target','Enabled']),
 p('Weapons','Restore normal clip','WEAPON::_SET_PED_INFINITE_AMMO_CLIP','h,b->',['player','false'],['Target','Enabled']),
 p('Vehicle','Repair current vehicle','VEHICLE::SET_VEHICLE_FIXED','h->',['vehicle'],['Target']),
 p('Vehicle','Clean current vehicle','VEHICLE::_RESET_ALL_VEHICLE_DIRT','h->',['vehicle'],['Target']),
 p('Vehicle','Set vehicle dirt','VEHICLE::SET_VEHICLE_DIRT_LEVEL','h,f32->',['vehicle','0'],['Target','Dirt level']),
 p('Vehicle','Vehicle invincible','ENTITY::SET_ENTITY_INVINCIBLE','h,b->',['vehicle','true'],['Target','Invincible']),
 p('Vehicle','Vehicle vulnerable','ENTITY::SET_ENTITY_INVINCIBLE','h,b->',['vehicle','false'],['Target','Invincible']),
 p('Vehicle','Engine on','VEHICLE::SET_VEHICLE_ENGINE_ON','h,b,b,b->',['vehicle','true','true','false'],['Target','On','Immediately','Disable autostart']),
 p('Vehicle','Engine off','VEHICLE::SET_VEHICLE_ENGINE_ON','h,b,b,b->',['vehicle','false','true','false'],['Target','On','Immediately','Disable autostart']),
 p('Vehicle','Set engine health','VEHICLE::SET_VEHICLE_ENGINE_HEALTH','h,f32->',['vehicle','1'],['Target','Health (0–1)']),
 p('Vehicle','Set body health','VEHICLE::SET_VEHICLE_BODY_HEALTH','h,f32->',['vehicle','1'],['Target','Health (0–1)']),
 p('Vehicle','Bulletproof tyres','VEHICLE::SET_VEHICLE_TYRES_CAN_BURST','h,b->',['vehicle','false'],['Target','Can burst']),
 p('Vehicle','Normal tyres','VEHICLE::SET_VEHICLE_TYRES_CAN_BURST','h,b->',['vehicle','true'],['Target','Can burst']),
 p('Vehicle','Fix tyre','VEHICLE::SET_VEHICLE_TYRE_FIXED','h,i32->',['vehicle','0'],['Target','Tyre index']),
 p('Vehicle','Set forward speed','VEHICLE::SET_VEHICLE_FORWARD_SPEED','h,f32,b->',['vehicle','10','false'],['Target','Speed (m/s)','Extra flag']),
 p('Vehicle','Siren on','VEHICLE::SET_VEHICLE_SIREN','h,b->',['vehicle','true'],['Target','Enabled']),
 p('Vehicle','Siren off','VEHICLE::SET_VEHICLE_SIREN','h,b->',['vehicle','false'],['Target','Enabled']),
 p('Vehicle','High beams','VEHICLE::SET_VEHICLE_FULLBEAM','h,b->',['vehicle','true'],['Target','Enabled']),
 p('Vehicle','Nitrous level','VEHICLE::_SET_NITROUS_LEVEL','h,f32->',['vehicle','1'],['Target','Level']),
 p('World','Set time of day','CLOCK::SET_CLOCK_TIME','i32,i32,i32,b->',['12','0','0','false'],['Hour (0–23)','Minute (0–59)','Second (0–59)','Extra flag']),
 p('World','Freeze time','CLOCK::PAUSE_CLOCK','b->',['true'],['Paused']),
 p('World','Unfreeze time','CLOCK::PAUSE_CLOCK','b->',['false'],['Paused']),
 p('World','Slow motion','MISC::SET_TIME_SCALE','f32->',['0.5'],['Scale']),
 p('World','Normal time scale','MISC::SET_TIME_SCALE','f32->',['1'],['Scale']),
 p('World','Set weather','MISC::SET_WEATHER_TYPE','u32,b,b,b,f32,b,b->',['joaat:CLEAR','true','true','false','0','false','false'],['Weather hash or joaat:NAME','Persist','Immediate','Transition','Seconds','Flag 5','Flag 6']),
 p('World','Clear weather override','MISC::CLEAR_OVERRIDE_WEATHER','->',[],[]),
 p('World','Clear persistent weather','MISC::CLEAR_WEATHER_TYPE_PERSIST','->',[],[]),
 p('World','Freeze weather','MISC::_SET_WEATHER_TYPE_FROZEN','b->',['true'],['Frozen']),
 p('World','Unfreeze weather','MISC::_SET_WEATHER_TYPE_FROZEN','b->',['false'],['Frozen']),
 p('World','Force lightning','MISC::FORCE_LIGHTNING_FLASH','->',[],[]),
 p('World','Set wind speed','MISC::SET_WIND_SPEED','f32->',['5'],['Speed']),
 p('World','Set puddle level','MISC::_SET_PUDDLE_LEVEL_OVERRIDE','f32->',['0.5'],['Level']),
 p('World','Reset puddle level','MISC::_CLEAR_PUDDLE_LEVEL_OVERRIDE','->',[],[]),
 p('World','Disable random cops','PED::SET_CREATE_RANDOM_COPS','b->',['false'],['Enabled']),
 p('World','Enable random cops','PED::SET_CREATE_RANDOM_COPS','b->',['true'],['Enabled']),
 {...p('NPC','Spawn NPC by model hash','VISE::_CREATE_PED','u64,v3,f32->i32',['0x','3'],['64-bit ped model hash','Distance ahead (m)'],'Queues one ambient NPC in front of the player. Use a valid GTA VI model hash.'),custom:'spawnPed'},
 {...p('Vehicle','Spawn vehicle by model','VISE::_CREATE_VEHICLE','u64,v3,f32->i32',[vehicleModels[0]?.hash??'0xBF0A70C52349C98F','6'],['64-bit vehicle model hash','Distance ahead (m)'],'Loads the model and queues a vehicle on later script ticks; only use clear ground.'),custom:'spawnVehicle'},
]
export const commands:Command[]=[...presets,...nativeCatalog.map(([name,hash,sig,note])=>({name,hash,sig,note,label:pretty(name.split('::')[1]??name),category:name.split('::')[0]}))]
export const groups=['All','Trainer presets',...Array.from(new Set(commands.map(c=>c.category))).sort()]
const searchable=commands.map(c=>`${c.label} ${c.name} ${c.category} ${c.hash} ${c.note}`.toLowerCase().replace(/_/g,' '))
export function searchCommands(query:string,group:string,onlyTyped:boolean){const words=query.trim().toLowerCase().replace(/_/g,' ').split(/\s+/).filter(Boolean);return commands.map((c,i)=>({c,i})).filter(({c,i})=>(group==='All'||(group==='Trainer presets'?i<presets.length:c.category===group))&&(!onlyTyped||!!c.sig)&&words.every(w=>searchable[i].includes(w)))}
export function fields(c:Command){return c.custom==='spawnVehicle'||c.custom==='spawnPed'?['u64','f32']:c.sig.split('->')[0].split(',').filter(Boolean)}
export function defaults(c:Command){return c.values?.slice()??fields(c).map(t=>t==='h'?(c.category==='VEHICLE'?'vehicle':'player'):t==='b'?'false':t==='v3'?'0, 0, 0':t==='str'?'':t==='u64'||t==='i64'?'0x0000000000000000':'0')}
// Encode all text as Luau UTF-8 byte literals, avoiding interpolation into code.
function quote(s:string){return '"'+Array.from(new TextEncoder().encode(s),b=>b>=32&&b<=126&&b!==34&&b!==92?String.fromCharCode(b):'\\'+String(b).padStart(3,'0')).join('')+'"'}
function num(s:string){if(!s.trim()||!Number.isFinite(Number(s)))throw Error('Enter a finite number');return Number(s)}
function hash64(s:string){if(!/^0x[0-9a-fA-F]{1,16}$/.test(s))throw Error('Use a 64-bit hexadecimal hash, e.g. 0xBF0A70C52349C98F');return quote('0x'+s.slice(2).padStart(16,'0'))}
function arg(t:string,value:string){switch(t){case'h':if(value!=='player'&&value!=='vehicle')throw Error('Select a valid entity');return value==='player'?'am_player':'am_vehicle';case'b':if(!['true','false'].includes(value))throw Error('Choose true or false');return value;case'str':return quote(value);case'v3':{const a=value.split(',');if(a.length!==3)throw Error('Enter X, Y, Z separated by commas');return a.map(s=>String(num(s))).join(', ')}case'u64':case'i64':return hash64(value);case'u32':if(value.startsWith('joaat:')&&value.slice(6).trim())return `vise.joaat(${quote(value.slice(6).trim())})`; // fall through
case'i32':{const n=num(value);if(!Number.isInteger(n)||n<(t==='i32'?-2147483648:0)||n>(t==='i32'?2147483647:4294967295))throw Error('Integer is outside the 32-bit range');return String(n)}case'f32':{const n=num(value);if(Math.abs(n)>3.4028234e38)throw Error('Float is out of range');return String(n)}default:throw Error('Use custom Luau for this argument type')}}
export function commandCode(c:Command,values:string[]){
 if(c.name.startsWith('VOID::'))return '-- VOID built-in command; executed by VOID validated dispatcher (marker above)'
 if(!c.sig)return `-- ${c.name} (${c.hash})\n-- ABI not verified. Supply the correct VISE signature and arguments.\n-- vise.native.call(${quote(c.name)}, "SIGNATURE", ...)\nerror("Configure this command in Custom Luau first")`;
 if(c.custom==='spawnVehicle'||c.custom==='spawnPed'){const model=hash64(values[0]),dist=num(values[1]);if(dist<2||dist>30)throw Error('Spawn distance must be 2–30 metres');return `am_queue_spawn(${quote(c.custom==='spawnVehicle'?'vehicle':'ped')}, ${model}, ${dist}) -- vise-validate: model-hash`}
 const fs=fields(c);if(values.length!==fs.length)throw Error('Incorrect number of parameters');const args=fs.map((t,i)=>arg(t,values[i]));let code='';if(args.includes('am_player')||args.includes('am_vehicle'))code+='local am_player = vise.native.call("PLAYER::PLAYER_PED_ID", "->h")\nif not vise.native.handle_valid(am_player) or not vise.native.call("ENTITY::DOES_ENTITY_EXIST", "h->b", am_player) then error("Player unavailable") end\n';if(args.includes('am_vehicle'))code+='local am_vehicle = vise.native.call("PED::GET_VEHICLE_PED_IS_USING", "h,b->h", am_player, false)\nif not vise.native.handle_valid(am_vehicle) or not vise.native.call("ENTITY::DOES_ENTITY_EXIST", "h->b", am_vehicle) then error("Enter a vehicle first") end\n';
 const call=`vise.native.call(${quote(c.name)}, ${quote(c.sig)}${args.length?', '+args.join(', '):''})`;
 return code+(c.sig.endsWith('->')?call:`local r1, r2, r3 = ${call}\nvise.log(${quote(c.label+': ')} .. tostring(r1) .. " " .. tostring(r2) .. " " .. tostring(r3))`)
}
export {vehicleModels}
