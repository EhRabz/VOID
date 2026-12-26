const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm'),assert=require('node:assert/strict'),ts=require('typescript');
const calls=[];let history,startResult=async()=>'Benchmark finished: 1 good run';
const js=ts.transpileModule(fs.readFileSync(path.join(__dirname,'src/benchmark.ts'),'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
const module_={exports:{}};
global.document={getElementById:()=>null};
vm.runInThisContext('(function(require,module,exports){'+js+'\n})')(name=>{
  if(name==='@tauri-apps/api/core')return {invoke:async(command,args)=>{calls.push([command,args]);return command==='virage_history'?structuredClone(history):command==='virage_start'?startResult():undefined}};
  if(name==='@tauri-apps/plugin-dialog')return {ask:async()=>true,save:async()=>null};
  return {renderReport:async()=>{throw Error('not in test')}};
},module_,module_.exports);
const {averages,comparable,selectable,createBenchmark}=module_.exports;
const run=(id,more={})=>({id,batch:'2',variant:0,repeat:1,warmup:false,started:1,duration:60,track:'atlantic',trackHash:'a',status:'complete',message:null,settings:{LARP_RESOLUTION:'2560x1440'},version:'1',virage:'0.7.3',adapter:'GPU',numbers:{fps:40,p95:28,p99:30},passes:[],...more});

const runs=[run('w',{warmup:true}),run('a'),run('b',{numbers:{fps:50,p95:20,p99:24}}),run('c',{variant:1,numbers:{fps:60,p95:18,p99:20}}),run('d',{status:'contaminated',numbers:{fps:1,p95:1,p99:1}}),run('old',{batch:'1',numbers:{fps:9,p95:9,p99:9}})];
assert.deepEqual(averages(runs),[{variant:0,runs:2,fps:45,p95:24,p99:27},{variant:1,runs:1,fps:60,p95:18,p99:20}]);
assert.deepEqual(averages([]),[]);
assert(!comparable(runs[0]));assert(!comparable(run('x',{status:'failed'})));assert(comparable(runs[4]));
assert(selectable(runs[1],[]));assert(!selectable(run('y',{trackHash:'b'}),[runs[1]]));
assert(!selectable(runs[5],runs.slice(1,4)));assert(selectable(runs[2],runs.slice(1,4)));

(async()=>{
  history={active:false,installed:false,version:'0.7.3',runs};
  const values={VOID_ENGINE:'classic',LARP_RESOLUTION:'2560x1440',LARP_UPSCALER:'dlss',LARP_UPSCALER_SCALE:'quality',LARP_DLSS_PRESET:'L'};let blocked='';const locks=[];
  const choices={LARP_RESOLUTION:[['2560x1440','2560 × 1440'],['3440x1440','3440 × 1440']],LARP_UPSCALER:[['dlss','DLSS'],['off','Off']]};
  const b=createBenchmark({config:()=>({profile:'series-x',values}),blocked:()=>blocked,lock:on=>locks.push(on),persist:async()=>true,redraw(){},adapter:()=>'GPU',field:key=>({label:key,options:choices[key]??[]}),has:(key,v)=>values.VOID_ENGINE==='classic'||v!=='dittosr'});
  await b.refresh();
  assert.match(b.render(),/first run downloads VIrage/);assert.match(b.render(),/2560 × 1440 · series-x · DLSS · quality · Preset L/);
  // An ultrawide size can't be chosen for a variant, and blocks a start when it is yours.
  await b.click({bench:'add'});assert(!/value="3440x1440"/.test(b.render()));
  values.LARP_RESOLUTION='3440x1440';assert.match(b.render(),/data-bench="start" disabled/);await b.click({bench:'start'});assert(!calls.some(c=>c[0]==='virage_start'));
  // Native has ultrawide, and doesn't have DittoSR.
  values.VOID_ENGINE='native';assert(!/data-bench="start" disabled/.test(b.render()));assert.match(b.render(),/value="3440x1440"/);assert.match(b.render(),/native engine · 3440 × 1440/);
  values.LARP_UPSCALER='dittosr';assert.match(b.render(),/Native engine doesn’t have dittosr/);
  values.LARP_UPSCALER='dlss';values.VOID_ENGINE='classic';values.LARP_RESOLUTION='2560x1440';
  b.change({value:'off',dataset:{benchField:'variant',index:'0',setting:'LARP_UPSCALER'}});
  await b.click({bench:'start'});
  const request=calls.find(c=>c[0]==='virage_start')[1].request;
  assert.deepEqual(request,{track:'virage-reference',repeats:1,warmup:true,uncapped:true,variants:[{LARP_UPSCALER:'off'}],adapter:'GPU'});
  assert.deepEqual(locks,[true,false]);assert.match(b.render(),/1 good run/);
  // A failure is shown and gives the launcher back.
  startResult=async()=>{throw 'Run 1 of 1 failed. <b>'};await b.click({bench:'start'});
  assert.match(b.render(),/failed\. &lt;b&gt;/);assert.deepEqual(locks,[true,false,true,false]);
  blocked='Stop the game first.';assert.match(b.render(),/Stop the game first/);
  console.log('Benchmark tab OK');
})().catch(e=>{console.error(e);process.exitCode=1});
