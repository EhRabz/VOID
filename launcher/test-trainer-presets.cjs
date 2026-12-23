const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm'),assert=require('node:assert/strict'),{stripTypeScriptTypes}=require('node:module');
const modules=new Map();
async function load(file){
 file=path.resolve(file);
 if(modules.has(file))return modules.get(file);
 let src=fs.readFileSync(file,'utf8');
 if(path.basename(file)==='app-maker.ts')src+='\nexport {allOptions,rowControls,applyParameter,commitCommand,rowPicker,commands,isAvailable,rawOnly,builtins,modelList,namedModel,selectModel};';
 const m=new vm.SourceTextModule(stripTypeScriptTypes(src),{identifier:file});
 modules.set(file,m);
 await m.link(async(name,ref)=>{
   if(name.endsWith('.css'))return new vm.SyntheticModule([],()=>{});
   if(name==='@tauri-apps/api/core')return new vm.SyntheticModule(['invoke'],function(){this.setExport('invoke',()=>Promise.reject(Error('not in test')))});
   if(name==='@tauri-apps/plugin-dialog')return new vm.SyntheticModule(['open'],function(){this.setExport('open',()=>Promise.reject(Error('not in test')))});
   return load(path.resolve(path.dirname(ref.identifier),name+'.ts'));
 });
 return m;
}
(async()=>{
 const lib=await load('src/app-command-library.ts');await lib.evaluate();
 const maker=await load('src/app-maker.ts');await maker.evaluate();
 const l=lib.namespace,m=maker.namespace;
 assert.equal(l.trainerPresets.length,21);
 for(const c of l.trainerPresets){
   assert(m.isAvailable(c),c.name);
   const values=l.defaults(c);if(c.name.endsWith('SPAWN_PROP'))values[0]='0x1234';
   assert(l.commandCode(c,values).includes('VOID built-in command'));
   const row={kind:'lua',label:'Test',code:''},st=m.rowPicker(row);
   st.choice='cmd:'+m.commands.indexOf(c);st.values=values;
   m.commitCommand(row,st);
   const marker=JSON.parse(decodeURIComponent(row.code.split('\n')[0].slice('-- void-app-command: '.length)));
   assert.equal(marker[0],c.name);assert.deepEqual(marker[3],values);
   assert.equal(st.pending,false);
   if(l.trainerCatalog(c.name).length){const html=m.rowControls(row,0);assert(html.includes('data-am-model-select'));assert(html.includes('Search by name'));assert(!html.includes('datalist'));assert(!html.includes('data-am-arg="0"'));assert(html.includes(l.trainerCatalog(c.name)[0].hash));}
 }
 const find=k=>l.trainerPresets.find(c=>c.name.endsWith(k));
 assert.throws(()=>l.commandCode(find('WORLD_GRAVITY'),['NaN']));
 assert.throws(()=>l.commandCode(find('NOCLIP_TOGGLE'),['31']));
 assert.throws(()=>l.commandCode(find('REMOVE_NEARBY_OUTERWEAR'),['26']));
 assert.deepEqual(l.defaults(find('REMOVE_NEARBY_OUTERWEAR')),['6.096']);
 const npcClothes=find('REMOVE_NEARBY_ALL_CLOTHING');
 assert.deepEqual(l.defaults(npcClothes),['6.096']);
 for(const bad of ['NaN','1.99','25.01','Infinity'])assert.throws(()=>l.commandCode(npcClothes,[bad]));
 assert.throws(()=>l.commandCode(npcClothes,[]));
 assert.throws(()=>l.commandCode(npcClothes,['6','7']));
 assert(m.allOptions({query:'NPC clothing',choice:'back',values:[],error:'',pending:false},0).html.includes('Remove all nearby NPC clothing'));
 assert(l.commandCode(find('REMOVE_PLAYER_ALL_CLOTHING'),[]).includes('VOID built-in'));
 assert.throws(()=>l.commandCode(find('REMOVE_PLAYER_ALL_CLOTHING'),['extra']));
 const waypoint=m.allOptions({query:'teleport to waypoint',choice:'back',values:[],error:'',pending:false},0).html;
 assert(waypoint.includes('data-choice="teleport" aria-pressed="false" >Teleport to waypoint'));
 assert.throws(()=>l.commandCode(find('PLAYER_ALPHA'),['256']));
 assert.throws(()=>l.commandCode(find('VEHICLE_ALPHA'),['5.5']));
 assert.throws(()=>l.commandCode(find('SET_WAYPOINT'),['1','2']));
 assert.throws(()=>l.commandCode(find('CLOCK_RATE'),['0']));
 assert.throws(()=>l.commandCode(find('VEHICLE_STOP'),['extra']));
 assert.throws(()=>l.commandCode(find('SPAWN_NPC'),['0x1','31']));
 assert.throws(()=>l.commandCode(find('GIVE_ITEM'),['0x100000000','1']));
 assert.throws(()=>l.commandCode(find('GIVE_WEAPON'),['0x1','1000','true']));
 assert(l.trainerCatalog('VOID::TRAINER_SPAWN_NPC').length>2000);
 const options=m.allOptions({query:'gravity',choice:'back',values:[],error:'',pending:false},0).html;
 assert(options.includes('World gravity scale'));assert(options.includes('Vehicle gravity strength'));
 const spawn=find('SPAWN_VEHICLE'),car=l.trainerCatalog(spawn.name).find(x=>x.name==='Bravado Banshee');
 assert(car);
 const hits=m.modelList(spawn,'','banshee');assert(hits.count>0);assert(hits.html.includes('Bravado Banshee'));assert(!hits.html.includes('Airgator'));
 assert.equal(m.modelList(spawn,'','no such vehicle zzz').count,0);
 const row={kind:'back',label:'Return to Home'},st=m.rowPicker(row);
 st.choice='cmd:'+m.commands.indexOf(spawn);st.values=[''];st.pending=true;
 m.selectModel(row,st,spawn,car.hash);
 assert.equal(row.label,'Spawn Bravado Banshee');assert.equal(row.kind,'lua');assert.equal(st.pending,false);
 const saved=JSON.parse(decodeURIComponent(row.code.split('\n')[0].slice('-- void-app-command: '.length)));
 assert.equal(saved[3][0],car.hash);
 row.label='My custom car';m.selectModel(row,st,spawn,l.trainerCatalog(spawn.name)[0].hash);assert.equal(row.label,'My custom car');
 const npc=find('SPAWN_NPC'),npcRow={kind:'lua',label:'Spawn NPC',code:''},npcState=m.rowPicker(npcRow);
 npcState.choice='cmd:'+m.commands.indexOf(npc);npcState.values=['','3'];npcState.pending=true;
 m.applyParameter(npcRow,npcState,1,'5');assert(npcState.pending);assert(npcState.error.includes('Choose a name'));
 m.selectModel(npcRow,npcState,npc,l.trainerCatalog(npc.name)[0].hash);assert.equal(npcRow.label,'Spawn Abe');assert(!npcState.pending);assert.equal(npcState.values[1],'5');
 assert(m.allOptions({query:'',choice:'back',values:[],error:'',pending:false},0).html.includes('Spawning &amp; inventory'));
 const dup=l.trainerCatalog(find('GIVE_WEAPON').name).find(x=>l.trainerCatalog(find('GIVE_WEAPON').name).filter(y=>y.name===x.name).length>1);assert(m.namedModel(find('GIVE_WEAPON'),dup.hash).includes('variant'));
 console.log('Trainer editor checks passed: 21 available typed commands, markers, invalid parameters and search.');
})().catch(e=>{console.error(e);process.exitCode=1});
