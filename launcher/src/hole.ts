// The black hole of the Play page: the clouds, the stars that fall in, the ring of gas, and "Play", whose light falls in when the mouse is over it.
// It is one canvas in #scene, behind the pages. The real button (.hz) lies over it, without a picture of its own.
// Nothing is drawn while the window is minimized or hidden, nor while the game runs: the last picture stays, and the clouds' memory goes back to the card.
// A rectangle of the window, in its pixels.
const vsQuad=`attribute vec2 a;uniform vec2 res;uniform vec4 box;varying vec2 px;void main(){px=mix(box.xy,box.zw,a);vec2 c=px/res*2.-1.;gl_Position=vec4(c.x,-c.y,0.,1.);}`
// The clouds: they turn, drift into the hole and are bent around it.
const fsDust=`precision highp float;varying vec2 px;uniform vec2 res,C;uniform float S,flowT,R0,life,wind,W;uniform vec3 acc;uniform sampler2D img;
vec3 pic(vec2 q){vec3 c=texture2D(img,vec2(.66+q.x/W,1.-(.5247+q.y/W)/.82941)).rgb;return c*c;}
vec3 at(vec2 p,float age){float c=R0*R0/(2.*life),r=max(length(p),1.),r0=sqrt(r*r+2.*c*age),t=wind*log(r0/r);float s=sin(t),k=cos(t);return pic(mat2(k,s,-s,k)*p*(r0/r));}
void main(){vec2 p=px-C;float r=length(p),rs=abs(r-S*S*.8/max(r,1.));vec2 q=p*(rs/max(r,1.));
float T=26.,f=fract(flowT/T),g=fract(f+.5);
vec3 c=at(q,f*T)*(1.-abs(2.*f-1.))+at(q,g*T)*(1.-abs(2.*g-1.));
float l=dot(c,vec3(.33));l=pow(l,1.15)*1.15;
l*=mix(.22,1.,smoothstep(1.2*S,3.6*S,r));
vec2 u=px/res;l*=mix(.62,1.,smoothstep(.0,.6,u.x));
float dn=fract(sin(dot(px,vec2(12.9898,78.233)))*43758.5453)-.5;gl_FragColor=vec4(mix(acc,vec3(1.),l*.35)*l+dn/255.,1.);}`
// Draws the clouds once, as sharp as the window needs. gas.webp says where they are.
const fsNebula=`precision highp float;varying vec2 px;uniform sampler2D guide;
float h(vec2 p){vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
float n2(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
const mat2 R=mat2(1.6,1.2,-1.2,1.6);
float fbm(vec2 p){float v=0.,a=.5;for(int i=0;i<9;i++){v+=a*n2(p);p=R*p+7.3;a*=.6;}return v*.84;}
float low(vec2 p){float v=0.,a=.5;for(int i=0;i<5;i++){v+=a*n2(p);p=R*p+3.1;a*=.5;}return v;}
float ridge(vec2 p){float v=0.,a=.5,w=1.;for(int i=0;i<8;i++){float n=1.-abs(2.*n2(p)-1.);n*=n;v+=a*n*w;w=clamp(n*1.6,0.,1.);p=R*p+5.7;a*=.56;}return v;}
float lay(vec2 u){float v=0.;for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++)v+=texture2D(guide,u+vec2(x,y)*.0035).r;return v/9.;}
void main(){vec2 p=px*vec2(8.,6.64);vec2 a=vec2(low(p),low(p+5.2)),b=vec2(low(p+3.*a+1.7),low(p+3.*a+9.2));
float L=lay(px+(b-.5)*.035+(a-.5)*.02),f=fbm(p*2.3+1.1*b),k=ridge(p*1.5+.9*b),k2=ridge(p*4.3+.8*a+11.);
float lane=smoothstep(.3,.62,fbm(p*1.7+1.2*a+20.));L=pow(L,1.12)*1.1;
float v=L*(.1+1.5*smoothstep(.34,.74,f))*mix(.3,1.15,lane)+L*(k*k*1.5+k2*k2*1.3)*(.25+lane)*smoothstep(.02,.3,L+.1);
vec2 g=px*vec2(620.,514.),c=floor(g);float q=h(c+.5);vec2 o=fract(g)-.25-.5*vec2(h(c+31.7),h(c+77.1));
v+=step(.8,q)*exp(-dot(o,o)*55.)*(q-.8)*4.*(.03+1.7*L);
v=1.-exp(-v*1.05);v+=(h(px*4096.)-.5)*.004;gl_FragColor=vec4(vec3(sqrt(clamp(v,0.,1.))),1.);}`
// The stars that fall in.
const vsStar=`attribute vec4 s;attribute float b;uniform vec2 res,C;uniform float S,flowT,R0,life,wind,dpr,t;varying vec2 dir;varying float br,el;
vec2 pos(float age,out float r){r=R0*sqrt(max(1.-age,0.));float th=s.x-wind*log(R0/max(r,1.));float ra=.5*(r+sqrt(r*r+3.4*S*S));return C+ra*vec2(cos(th),sin(th));}
void main(){float r,q,age=fract(s.y+flowT/life);vec2 p=pos(age,r),n=pos(max(age-.0012,0.),q);vec2 v=p-n;
el=1.+min(length(v)*.55,9.)*smoothstep(3.*S,.9*S,r);dir=normalize(v+1e-4);
br=b*smoothstep(0.,.01,age)*smoothstep(.12*S,1.1*S,r)*(1.+1.1*smoothstep(4.*S,1.3*S,r))*(.86+.14*sin(t*s.w+s.x*9.));
vec2 c=p/res*2.-1.;gl_Position=vec4(c.x,-c.y,0.,1.);gl_PointSize=s.z*4.*el*dpr;}`
const fsStar=`precision mediump float;varying vec2 dir;varying float br,el;uniform vec3 acc;
void main(){vec2 q=(gl_PointCoord-.5)*2.;float a=dot(q,dir),c=dot(q,vec2(-dir.y,dir.x))*el;float d=a*a+c*c;float l=exp(-d*7.)*.45+exp(-d*38.);l*=smoothstep(1.,.6,abs(a))*br;gl_FragColor=vec4(mix(acc,vec3(1.),.55)*l,1.);}`
// The word and its sign, and the light they give off.
const fsWord=`precision highp float;varying vec2 px;uniform vec2 C;uniform float S,t,fall,show,lit;uniform vec3 acc;uniform sampler2D sharp,soft;
vec2 rot(vec2 p,float a){float s=sin(a),c=cos(a);return vec2(c*p.x-s*p.y,s*p.x+c*p.y);}
float h(vec3 p){p=fract(p*vec3(.1031,.1030,.0973));p+=dot(p,p.yxz+33.33);return fract((p.x+p.y)*p.z);}
float n3(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}
void main(){vec2 p=(px-C)/S;float r=length(p);
// The word. A click pulls it into the middle.
vec2 q=rot(p,-1.5*fall*fall/(r+.3))/max(1.-fall,.02);
float gone=1.-smoothstep(.75,1.,fall),m=texture2D(sharp,q*.5+.5).r*gone*show;
// The shape of its light: bent more the farther it got from the word, the way the stars turn.
float d=fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715)))),L=0.;
if(r<1.6&&lit>.002)for(int i=0;i<64;i++){float a=(float(i)+d)/64.*1.1,v=1.9-3.6*a,r0=r-1.9*a+1.8*a*a;if(r0<=0.)continue;
vec2 o=rot(p,-8.5*a*a/(.3+r))*(r0/max(r,.001));vec2 e=texture2D(soft,o*.5+.5).rg;
// (Where it turns back it would pile up to a ring: it counts by its speed.)
L+=mix(e.r,e.g,smoothstep(.1,.8,a)*.45)*exp(-1.8*a)*abs(v)*(r0/max(r,.12));}
// What moves: streaks along the bend, falling inward and faster the closer they are, and lost in the dark.
float u=atan(p.y,p.x)-1.6*log(max(r,.02)),s=pow(r,1.5)*2.6+t*2.3;vec2 c=vec2(cos(u),sin(u));
float w=n3(vec3(c*1.7,s))*.75+n3(vec3(c*3.6+9.,s*1.4+4.))*.25;w=smoothstep(.15,.85,w);
// It grows out of the word when the mouse comes, and falls back in from the outside when it goes.
L*=.094*(.2+1.75*w*w)*exp(-1.1*r*r)*1.15*show*gone*smoothstep(0.,.3,r)*smoothstep(0.,.45,lit)*(1.-smoothstep(1.7*lit-.45,1.7*lit,r));L*=L*.9+.42;
// Close to the letters it is a plain soft shine.
vec2 n=texture2D(soft,q*.5+.5).rg;float near=(n.r*.55+n.g*n.g*.5)*lit*show*gone;
vec3 light=mix(acc*acc,vec3(1.),clamp(L*.4,0.,.55))*(1.-exp(-L*1.3))*.85+mix(acc,vec3(1.),.3)*near*.36;
vec3 body=mix(acc*.86,mix(acc,vec3(1.),.75),lit);
gl_FragColor=vec4(body*m+light*(1.-m),m);}`
// The hole: light bent around it, the ring of gas, and a dark middle.
const fsHole=`precision highp float;varying vec2 px;uniform vec2 C;uniform float S,t,flowT,lit;uniform vec3 acc;
float h(vec3 p){p=fract(p*vec3(.1031,.1030,.0973));p+=dot(p,p.yxz+33.33);return fract((p.x+p.y)*p.z);}
float n3(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(h(i),h(i+vec3(1,0,0)),f.x),mix(h(i+vec3(0,1,0)),h(i+vec3(1,1,0)),f.x),f.y),mix(mix(h(i+vec3(0,0,1)),h(i+vec3(1,0,1)),f.x),mix(h(i+vec3(0,1,1)),h(i+vec3(1,1,1)),f.x),f.y),f.z);}
float streak(float a,float lr,float w){float x=a+w;vec3 q=vec3(cos(x)*2.4,sin(x)*2.4,lr*15.);return n3(q)*.5+n3(q*vec3(2.,2.,2.3)+7.)*.3+n3(q*vec3(4.,4.,4.7)+19.)*.2;}
float gas(float a,float r){float w=5.2/pow(r,1.5),lr=log(r),T=22.,f=fract(flowT*.6/T),g=fract(f+.5);
return streak(a,lr+f*.12,w*f*T)*(1.-abs(2.*f-1.))+streak(a,lr+g*.12+3.,w*g*T)*(1.-abs(2.*g-1.));}
vec2 rot(vec2 p,float a){float s=sin(a),c=cos(a);return vec2(c*p.x-s*p.y,s*p.x+c*p.y);}
void main(){vec2 p=(px-C)/S;vec2 e_=rot(p,.42);e_.y*=1.3;e_.x*=.97;vec2 po=rot(e_,-.42);float rr=length(po);vec2 b=po*2.6;
vec3 o=vec3(b,-13.),d=vec3(0,0,1),cr=cross(o,d);float h2=dot(cr,cr);
const float inc=1.33,roll=-.36;vec3 N=vec3(sin(roll)*sin(inc),-cos(roll)*sin(inc),-cos(inc));
vec3 X=normalize(cross(N,vec3(0,0,1))),Y=cross(N,X);
vec3 col=vec3(0);float nth=0.,tr=1.,hit=0.,side=dot(o,N);
for(int i=0;i<120;i++){float r=length(o);if(r<1.02){hit=1.;break;}if(o.z>13.||(r>16.&&dot(o,d)>0.))break;
float dt=clamp(.11*r,.05,1.1);float r2=r*r;d-=1.5*h2*o/(r2*r2*r)*dt;vec3 l=o;o+=d*dt;float s=dot(o,N);
if(s*side<0.){nth+=1.;if(nth>2.)break;vec3 x=mix(l,o,side/(side-s));float rd=length(x);
if(rd>2.1&&rd<10.5){float a=atan(dot(x,Y),dot(x,X));float g=gas(a,rd);
float e=smoothstep(2.1,3.4,rd)*pow(3.4/max(rd,3.),2.1)*smoothstep(10.5,6.,rd);if(nth>1.5)e*=smoothstep(.03,.34,rr-1.);
vec3 v=normalize(cross(N,x));float beta=.52*sqrt(3./rd);float dop=pow(1./(1.+dot(v,normalize(d))*beta),2.6);
float k=e*(nth>1.5?.75:1.)*(.22+2.3*g*g*g+.55*g)*dop*(1.+.45*lit);
col+=tr*mix(acc*acc,vec3(1.),clamp(k*.3-.12,0.,.6))*k*1.35;tr*=1.-clamp(e*(.35+g)*1.1,0.,.86);}}
side=s;}

// the middle: plain, deep darkness with a soft uneven edge; no lines in it
vec2 pe=rot(p,.42);pe.y*=1.12;float pr=length(pe);vec2 cs=p/max(length(p),.001);
float rag=n3(vec3(cs*1.25,t*.05))*.7+n3(vec3(cs*2.9,t*.08+5.))*.3;
float edge=.97+(rag-.5)*.95+.02*sin(t*.55)+.04*lit;
float open_=smoothstep(edge-.05,edge+.6,pr);col*=open_*open_;
col=1.-exp(-col*1.05);
float A=max(1.-tr*(1.-hit),0.);A=max(A,1.-smoothstep(edge+.05,edge+.5,pr));
A*=smoothstep(4.05,3.3,rr);col*=smoothstep(4.05,3.3,rr);
gl_FragColor=vec4(col,A);}`

/** What the launcher shows. `playing`: the game or a benchmark runs, so nothing may be drawn. `off`: Play can't be clicked yet. */
export type HoleState={play:boolean;running:boolean;playing:boolean;off:boolean}
export type Hole={
 set(s:HoleState):void
 /** Play or Stop was clicked: the word falls in and stays there until `release`. */
 swallow():void
 release():void
 minimized(on:boolean):void
}
type Values=Record<string,number|readonly number[]>
type Program={p:WebGLProgram;set(o:Values):void}
type Mask={sharp:ImageData;soft:ImageData}
type Scene={draw(o:Values,w:number,h:number,box:readonly number[],letters:boolean):void;clouds(size:number):void;free():void;word(m:Mask):void;guide(i:HTMLImageElement):void}

const STARS=6500
/** Everything on the graphics card. Made again when the driver has thrown it away. */
function build(gl:WebGLRenderingContext):Scene{
 const shader=(type:number,source:string)=>{const o=gl.createShader(type)!;gl.shaderSource(o,source);gl.compileShader(o);if(!gl.getShaderParameter(o,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(o)??'shader');return o}
 const program=(vs:string,fs:string):Program=>{
  const p=gl.createProgram()!;gl.attachShader(p,shader(gl.VERTEX_SHADER,vs));gl.attachShader(p,shader(gl.FRAGMENT_SHADER,fs));gl.linkProgram(p);if(!gl.getProgramParameter(p,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(p)??'program')
  const u:Record<string,[WebGLUniformLocation|null,number]>={};for(let i=0,n=gl.getProgramParameter(p,gl.ACTIVE_UNIFORMS) as number;i<n;i++){const a=gl.getActiveUniform(p,i)!;u[a.name]=[gl.getUniformLocation(p,a.name),a.type]}
  return{p,set(o){gl.useProgram(p);for(const k in o){if(!u[k])continue;const[at,type]=u[k],v=o[k];if(typeof v==='number'){if(type===gl.FLOAT)gl.uniform1f(at,v);else gl.uniform1i(at,v)}else if(type===gl.FLOAT_VEC2)gl.uniform2fv(at,v);else if(type===gl.FLOAT_VEC3)gl.uniform3fv(at,v);else gl.uniform4fv(at,v)}}}
 }
 const dust=program(vsQuad,fsDust),nebula=program(vsQuad,fsNebula),star=program(vsStar,fsStar),hole=program(vsQuad,fsHole),word=program(vsQuad,fsWord)
 const quad=gl.createBuffer(),stars=gl.createBuffer(),target=gl.createFramebuffer()
 gl.bindBuffer(gl.ARRAY_BUFFER,quad);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([0,0,1,0,0,1,1,1]),gl.STATIC_DRAW)
 const d=new Float32Array(STARS*5);for(let i=0;i<STARS;i++){const m=Math.random();d.set([Math.random()*6.2832,Math.random(),.62+Math.pow(m,14)*3.1,.5+Math.random()*1.4,m>.965?.7+.3*Math.random():.14+.7*Math.pow(Math.random(),2.6)],i*5)}
 gl.bindBuffer(gl.ARRAY_BUFFER,stars);gl.bufferData(gl.ARRAY_BUFFER,d,gl.STATIC_DRAW)
 const empty=()=>gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,1,1,0,gl.RGBA,gl.UNSIGNED_BYTE,new Uint8Array(4))
 const texture=(unit:number)=>{const t=gl.createTexture();gl.activeTexture(gl.TEXTURE0+unit);gl.bindTexture(gl.TEXTURE_2D,t);filter(gl.LINEAR,gl.CLAMP_TO_EDGE);empty();return t}
 const filter=(min:number,wrap:number)=>{gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,min);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,wrap);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,wrap)}
 texture(0);let cloud=texture(1);texture(2);texture(3)
 /** The only vertex arrays in use are the ones named here. */
 const arrays=(p:Program,buffer:WebGLBuffer|null,stride:number,...list:[string,number,number][])=>{for(let i=0;i<4;i++)gl.disableVertexAttribArray(i);gl.bindBuffer(gl.ARRAY_BUFFER,buffer);for(const[name,size,offset]of list){const at=gl.getAttribLocation(p.p,name);gl.enableVertexAttribArray(at);gl.vertexAttribPointer(at,size,gl.FLOAT,false,stride,offset)}}
 const rect=(p:Program,o:Values,box:readonly number[])=>{p.set({...o,box});arrays(p,quad,0,['a',2,0]);gl.drawArrays(gl.TRIANGLE_STRIP,0,4)}
 return{
  guide(i){gl.activeTexture(gl.TEXTURE0);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,i)},
  clouds(n){
   n=Math.min(n,gl.getParameter(gl.MAX_TEXTURE_SIZE) as number)
   gl.activeTexture(gl.TEXTURE1);gl.deleteTexture(cloud);cloud=texture(1);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,n,n,0,gl.RGBA,gl.UNSIGNED_BYTE,null)
   gl.bindFramebuffer(gl.FRAMEBUFFER,target);gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,cloud,0)
   gl.viewport(0,0,n,n);gl.disable(gl.BLEND)
   // In strips, so that a slow card is not held up by one long job.
   for(let i=0;i<16;i++){rect(nebula,{res:[1,1],guide:0},[0,i/16,1,(i+1)/16]);gl.flush()}
   gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.COLOR_ATTACHMENT0,gl.TEXTURE_2D,null,0);gl.bindFramebuffer(gl.FRAMEBUFFER,null)
   gl.generateMipmap(gl.TEXTURE_2D);filter(gl.LINEAR_MIPMAP_LINEAR,gl.MIRRORED_REPEAT)
   const x=gl.getExtension('EXT_texture_filter_anisotropic');if(x)gl.texParameteri(gl.TEXTURE_2D,x.TEXTURE_MAX_ANISOTROPY_EXT,8)
  },
  free(){gl.activeTexture(gl.TEXTURE1);gl.deleteTexture(cloud);cloud=texture(1);gl.flush()},
  word(m){gl.activeTexture(gl.TEXTURE2);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,m.sharp);gl.generateMipmap(gl.TEXTURE_2D);filter(gl.LINEAR_MIPMAP_LINEAR,gl.CLAMP_TO_EDGE);gl.activeTexture(gl.TEXTURE3);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,m.soft)},
  draw(o,w,h,box,letters){
   gl.viewport(0,0,gl.drawingBufferWidth,gl.drawingBufferHeight);gl.disable(gl.BLEND);rect(dust,{...o,img:1},[0,0,w,h])
   gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE);star.set(o);arrays(star,stars,20,['s',4,0],['b',1,16]);gl.drawArrays(gl.POINTS,0,Math.min(STARS,1300+w*h*.0016|0))
   gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA);rect(hole,o,box)
   if(letters)rect(word,{...o,sharp:2,soft:3},box)
  }
 }
}

/** "Play" under a triangle or "Stop" under a square: once sharp, and once small in two softer kinds that the light starts from. */
function letters(stop:boolean):Mask{
 const make=(n:number,blur:number)=>{
  const c=document.createElement('canvas');c.width=c.height=n;const x=c.getContext('2d',{willReadFrequently:true})!;x.fillRect(0,0,n,n);if(blur)x.filter=`blur(${blur}px)`;x.scale(n/768,n/768)
  x.fillStyle=x.strokeStyle='#fff';x.textAlign='center';x.textBaseline='middle';x.font='800 expanded 196px Archivo';x.fillText(stop?'Stop':'Play',384,452)
  x.translate(384,262);x.lineJoin='round';x.lineWidth=12;x.beginPath();if(stop)x.rect(-50,-50,100,100);else{x.moveTo(-42,-60);x.lineTo(62,0);x.lineTo(-42,60);x.closePath()}x.fill();x.stroke()
  return x.getImageData(0,0,n,n)
 }
 const soft=make(256,3),wide=make(256,10).data;for(let i=0;i<wide.length;i+=4)soft.data[i+1]=wide[i]
 return{sharp:make(1024,0),soft}
}

/** Starts the picture on `canvas`. Null when this PC can't draw it: the still picture and the round button stay. */
export function startHole(canvas:HTMLCanvasElement):Hole|null{
 const root=document.documentElement,still=matchMedia('(prefers-reduced-motion: reduce)')
 const gl=canvas.getContext('webgl',{alpha:false,antialias:false,failIfMajorPerformanceCaveat:true})
 if(!gl)return null
 let scene:Scene|null=null
 try{scene=build(gl)}catch(e){console.warn('black hole',e);return null}
 let state:HoleState={play:true,running:false,playing:false,off:false},minimized=false,shown=false
 let w=1,h=1,dpr=1,acc:number[]=[1,1,1],theme=''
 let t=20,flowT=400,last=0,pull=0,fall=0,surge=0,grow=1,show=1,fallen:{a:number;hold:boolean;swapped:boolean}|null=null
 let raf=0,cloudSize=0,dirty=true,resized:ReturnType<typeof setTimeout>|undefined,idle:ReturnType<typeof setTimeout>|undefined
 const guide=new Image();let have=false
 const radius=()=>Math.min(Math.max(160,h*.2286),300,w*.147)*.68
 const span=()=>Math.max(w*1.6346,h*2.4286)
 const goal=()=>!state.play?0:state.off?.35:1
 const size=()=>state.running?1.16:1
 function clouds(){if(!scene||!have)return;const n=span()*dpr>2300?4096:2048;if(n!==cloudSize){scene.clouds(n);cloudSize=n}}
 function draw(){
  if(!scene)return
  const S=radius()*grow,C=[w*.7,h*.4286],R0=Math.hypot(Math.max(C[0],w-C[0]),Math.max(C[1],h-C[1]))+30,e=4.1*S
  scene.draw({res:[w,h],C,S,t,flowT,R0,life:300,wind:2.1,W:span(),acc,dpr,pull:.45+.1*Math.sin(t*.7)+.5*pull,fall,show,lit:pull},w,h,[C[0]-e,C[1]-e,C[0]+e,C[1]+e],show>.01)
  dirty=false
 }
 function step(dt:number){
  // The page is drawn anew at every change, so the button is looked up each time.
  const b=document.querySelector<HTMLButtonElement>('.hz'),want=b&&!b.disabled&&!state.playing&&(b.matches(':hover')||b.matches(':focus-visible'))?1:0
  show+=(goal()-show)*(1-Math.exp(-dt*9));pull+=(want-pull)*(1-Math.exp(-dt*5));grow+=(size()-grow)*(1-Math.exp(-dt*2))
  if(!fallen&&shown!==state.running)fallen={a:0,hold:false,swapped:false}
  if(fallen){
   fallen.a+=dt
   if(fallen.a<.95){fall=Math.pow(fallen.a/.95,2.2);surge=fallen.a/.95}
   else if(fallen.hold){fallen.a=.95;fall=1;surge+=(.15-surge)*(1-Math.exp(-dt*2))}
   else{
    if(!fallen.swapped){fallen.swapped=true;word(state.running)}
    const k=Math.min((fallen.a-.95)/.9,1);fall=Math.pow(1-k,3);surge=Math.min(surge,1-k);if(k===1)fallen=null
   }
  }
  t+=dt;flowT+=dt*(1+surge*14+pull*.8);draw()
 }
 function word(stop:boolean){shown=stop;scene?.word(letters(stop));dirty=true}
 // (The light has gone back in too, or it would stand still in the last picture.)
 const settled=()=>!fallen&&pull<.004&&shown===state.running&&Math.abs(grow-size())<.002&&Math.abs(show-goal())<.01&&!dirty
 const resting=()=>state.playing&&settled()
 const unseen=()=>minimized||document.hidden||!scene
 function frame(now:number){
  raf=0;if(unseen()||still.matches)return
  const dt=Math.max(0,Math.min((now-last)/1000,.05));last=now;step(dt)
  if(resting())rest();else raf=requestAnimationFrame(frame)
 }
 /** The game gets the card: no more pictures, and a moment later the clouds' memory (up to 85 MB) goes back. */
 function rest(){clearTimeout(idle);idle=setTimeout(()=>{if(raf||!resting())return;scene?.free();cloudSize=0},1500)}
 /** Draws on, or stops, as things are now. */
 function go(){
  if(unseen()){cancelAnimationFrame(raf);raf=0;return}
  if(still.matches){cancelAnimationFrame(raf);raf=0;requestAnimationFrame(()=>{if(unseen())return;if(shown!==state.running)word(state.running);fallen=null;fall=0;show=goal();grow=size();clouds();draw();if(state.playing)rest()});return}
  if(raf||resting())return
  clearTimeout(idle);clouds();last=performance.now();raf=requestAnimationFrame(frame)
 }
 function measure(){
  w=Math.max(innerWidth,1);h=Math.max(innerHeight,1);dpr=Math.min(devicePixelRatio||1,2)
  canvas.width=Math.round(w*dpr);canvas.height=Math.round(h*dpr);dirty=true
  // The clouds are drawn anew only once the window has its size.
  clearTimeout(resized);resized=setTimeout(()=>{if(unseen()||resting())return;clouds();dirty=true;go()},150);go()
 }
 canvas.addEventListener('webglcontextlost',e=>{e.preventDefault();cancelAnimationFrame(raf);raf=0;scene=null;cloudSize=0;root.classList.remove('gl')})
 canvas.addEventListener('webglcontextrestored',()=>{try{scene=build(gl)}catch(e){console.warn('black hole',e);return}if(have)scene.guide(guide);word(state.running);root.classList.add('gl');measure()})
 guide.onload=()=>{have=true;scene?.guide(guide);dirty=true;if(!unseen())clouds();go()};guide.src='/gas.webp'
 word(false);void document.fonts.load('800 expanded 196px Archivo').then(()=>{word(shown);go()}).catch(()=>{})
 addEventListener('resize',()=>{if(!minimized)measure()});document.addEventListener('visibilitychange',go);still.addEventListener('change',go)
 root.classList.add('gl');measure()
 return{
  set(s){
   state=s
   if(theme!==(root.dataset.theme??'')){theme=root.dataset.theme??'';const c=getComputedStyle(root).getPropertyValue('--accent').trim();acc=[1,3,5].map(i=>parseInt(c.slice(i,i+2),16)/255);dirty=true}
   go()
  },
  swallow(){if(still.matches)return;if(!fallen)fallen={a:0,hold:true,swapped:false};go()},
  release(){if(fallen)fallen.hold=false;go()},
  minimized(on){if(on===minimized)return;minimized=on;if(!on)measure();go()}
 }
}
