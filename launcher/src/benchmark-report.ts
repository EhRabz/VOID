// A 16:9 picture of one to three runs: numbers on the left, bars on the right.
// The layout follows the report of VODKA's Benchmark page (GPL-3.0).
export type Entry={name:string;numbers:{fps:number;p95:number;p99:number};settings:string[];about:string[]}
const W=1440,H=810,M=52,SANS='Archivo, "Segoe UI", sans-serif'

export async function renderReport(runs:Entry[],track:string):Promise<Blob>{
 const icon=new Image();icon.src='/virage.png';await icon.decode();
 await Promise.all([400,600,700,900].map(w=>document.fonts.load(`${w} 20px Archivo`)));
 const style=getComputedStyle(document.documentElement),color=(name:string)=>style.getPropertyValue(name).trim();
 const bg=color('--bg'),raised=color('--bg-elevated'),border=color('--border'),fg=color('--fg'),muted=color('--fg-muted'),accent=color('--accent');
 const colors=[accent,'#60a5fa','#c084fc'],num=(v:number)=>v.toFixed(1);
 const canvas=document.createElement('canvas');canvas.width=W*2;canvas.height=H*2;
 const ctx=canvas.getContext('2d');if(!ctx)throw new Error('No canvas');
 ctx.scale(2,2);
 const text=(s:string,x:number,y:number,font:string,fill:string,align:CanvasTextAlign='left')=>{ctx.font=`${font} ${SANS}`;ctx.fillStyle=fill;ctx.textAlign=align;ctx.fillText(s,x,y)};
 // Lines that fit; a value is never cut.
 const wrap=(items:string[],font:string,width:number)=>{ctx.font=`${font} ${SANS}`;const lines:string[]=[];let line='';for(const item of items){const next=line?`${line}  ·  ${item}`:item;if(line&&ctx.measureText(next).width>width){lines.push(line);line=item}else line=next}if(line)lines.push(line);return lines};
 const panel=(x:number,y:number,w:number,h:number)=>{ctx.fillStyle=raised;ctx.strokeStyle=border;ctx.lineWidth=1;ctx.beginPath();ctx.roundRect(x+.5,y+.5,w-1,h-1,10);ctx.fill();ctx.stroke()};
 ctx.fillStyle=bg;ctx.fillRect(0,0,W,H);ctx.fillStyle=accent;ctx.fillRect(0,0,W,4);
 text('VOID',M,70,'italic 900 34px',fg);text(`Benchmark · ${track}`,M,100,'600 20px',muted);
 const top=132,bottom=H-92,left=700,gap=14,height=(bottom-top-gap*(runs.length-1))/runs.length;
 runs.forEach((run,i)=>{
  const y=top+i*(height+gap),x=M+26,inner=left-52;
  panel(M,y,left,height);ctx.fillStyle=colors[i];ctx.fillRect(M+1,y+16,4,height-32);
  text(run.name,x,y+34,'600 20px',fg);text(`${num(run.numbers.fps)} FPS`,x,y+74,'700 32px',colors[i]);
  text(`p95  ${num(run.numbers.p95)} ms`,x+260,y+72,'600 18px',fg);text(`p99  ${num(run.numbers.p99)} ms`,x+450,y+72,'600 18px',fg);
  let size=16,settings:string[]=[],about:string[]=[];
  for(;size>11;size--){settings=wrap(run.settings,`${size}px`,inner);about=wrap(run.about,`${size-1}px`,inner);if(100+(settings.length+about.length)*(size+6)<=height-8)break}
  let line=y+104;
  for(const s of settings){text(s,x,line,`${size}px`,fg);line+=size+6}
  for(const s of about){text(s,x,line,`${size-1}px`,muted);line+=size+6}
 });
 // Average FPS, and the frame rate that the p95 and p99 frame times stand for.
 const cx=M+left+40,cw=W-M-cx,at=(ms:number)=>ms>0?1000/ms:0;
 panel(cx,top,cw,bottom-top);
 const values=runs.map(r=>[r.numbers.fps,at(r.numbers.p95),at(r.numbers.p99)]),peak=Math.max(...values.flat(),1);
 const step=peak>500?Math.ceil(peak/10):peak>200?50:peak>80?20:10,scale=Math.ceil(peak*1.08/step)*step;
 const px=cx+58,pt=top+48,pb=bottom-56,pw=cw-82;
 for(let tick=0;tick<=scale;tick+=step){const y=pb-(pb-pt)*tick/scale;ctx.fillStyle=border;ctx.fillRect(px,y,pw,1);text(String(tick),px-10,y+5,'13px',muted,'right')}
 text('FPS',cx+20,top+28,'700 14px',muted);
 const group=pw/3,bar=Math.min(54,(group-36)/runs.length);
 ['Average','At p95','At p99'].forEach((name,g)=>{
  const gx=px+g*group+(group-bar*runs.length-6*(runs.length-1))/2;
  values.forEach((row,i)=>{const h=(pb-pt)*row[g]/scale,x=gx+i*(bar+6);ctx.fillStyle=colors[i];ctx.beginPath();ctx.roundRect(x,pb-h,bar,h,[4,4,0,0]);ctx.fill();text(num(row[g]),x+bar/2,pb-h-8,'700 13px',fg,'center')});
  text(name,px+g*group+group/2,pb+28,'600 14px',fg,'center')
 });
 ctx.drawImage(icon,M,H-72,44,44);
 text('Powered by VIrage  ·  The VIrage Team  ·  GPLv3+',M+58,H-52,'700 16px',fg);text('https://github.com/VIrage-bench/VIrage',M+58,H-30,'15px',accent);
 return new Promise((done,fail)=>canvas.toBlob(b=>b?done(b):fail(new Error('No picture')),'image/png'))
}
