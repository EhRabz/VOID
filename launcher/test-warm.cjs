// The loading bar of the shaders: what it reads and what it says.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),ts=require('typescript');
const code=ts.transpileModule(fs.readFileSync(path.join(__dirname,'src/warm.ts'),'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
const m={exports:{}};new Function('module','exports',code)(m,m.exports);
const {readWarm,secondsLeft,timeText,warmText}=m.exports;
const line=(step,steps,done,total)=>`pipelines step=${step} steps=${steps} done=${done} total=${total} processed=1 queued=2 remaining=3 workers=8 missing=0`;
// Lines without an end are not for the bar.
assert.equal(readWarm('pipelines processed=51049 queued=51560 remaining=511 workers=8 missing=0',0,null),null);
assert.equal(readWarm('step=1 steps=1 done=0 total=0',0,null),null);
let w=readWarm(line(1,2,0,1000),0,null);
assert.equal(warmText(w),'Estimating time left… · step 1 of 2');
for(let t=1;t<=60;t++)w=readWarm(line(1,2,t*2,1000),t*1000,w);
assert.equal(Math.round(secondsLeft(w)),440);assert.equal(warmText(w),'About 8 min left · step 1 of 2');
// It follows a change of pace within a minute and a half, and stays small.
for(let t=61;t<=200;t++)w=readWarm(line(1,2,120+(t-60)*4,1000),t*1000,w);
assert.equal(Math.round(secondsLeft(w)),80);assert.ok(w.samples.length<=92);
// The next step begins anew.
w=readWarm(line(2,2,0,50),201000,w);assert.equal(w.samples.length,1);assert.equal(secondsLeft(w),null);
w=readWarm('step=1 steps=1 done=9 total=5',0,null);assert.equal(w.done,5);assert.equal(warmText(w),'Less than a minute left');
assert.deepEqual([null,30,60,61,3599,3660,Infinity].map(timeText),['Estimating time left…','Less than a minute left','About 1 min left','About 2 min left','About 1 h 0 min left','About 1 h 1 min left','Estimating time left…']);
console.log('warm tests passed');
