// How far the shaders are, from the lines the engines print: "… step=1 steps=2 done=5 total=10 …".
export type Warm={step:number;steps:number;done:number;total:number;samples:[number,number][]}
// The time left comes from the last minute and a half: shaders of a kind come together, and some take far longer than others.
const WINDOW=90_000,ENOUGH=5_000
export function readWarm(line:string,now:number,before:Warm|null):Warm|null{
 const n=(key:string)=>{const m=line.match(new RegExp(`(?:^|\\s)${key}=(\\d+)`));return m?Number(m[1]):NaN}
 const [step,steps,done,total]=['step','steps','done','total'].map(n);
 if(!(step>0&&steps>=step&&total>0&&done>=0))return null;
 const old=before&&before.step===step&&before.steps===steps&&before.total===total&&before.done<=done?before.samples:[];
 const all:[number,number][]=[...old,[now,Math.min(done,total)]];
 while(all.length>2&&all[1][0]<=now-WINDOW)all.shift();
 return {step,steps,done:Math.min(done,total),total,samples:all}
}
export function secondsLeft(w:Warm):number|null{
 const [from,first]=w.samples[0],[to,last]=w.samples[w.samples.length-1];
 if(w.done>=w.total)return 0;
 if(to-from<ENOUGH||last<=first)return null;
 return (w.total-last)*(to-from)/(last-first)/1000
}
export function timeText(seconds:number|null):string{
 if(seconds===null||!Number.isFinite(seconds))return 'Estimating time left…';
 if(seconds<60)return 'Less than a minute left';
 const minutes=Math.ceil(seconds/60);
 if(minutes<60)return `About ${minutes} min left`;
 return `About ${Math.floor(minutes/60)} h ${minutes%60} min left`
}
export function warmText(w:Warm|null):string{return timeText(w&&secondsLeft(w))+(w&&w.steps>1?` · step ${w.step} of ${w.steps}`:'')}
