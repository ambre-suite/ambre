// The sounds of Murmure, as the owner chose them by ear on 2026-12-26: felted
// wood for all ten moments. The direction is in `research/ambre-identity.md`:
// elegant, discreet, natural, close to wood; nothing artificial or metallic.
//
// This file is the exact definition, not product code. `render(moment)` gives
// the mono samples at 44.1 kHz. A build that renders another way must match it.

const SR=44100,N={D4:293.66,E4:329.63,A4:440,B4:493.88};

// id, moment, notes [start in s, pitch, strength], length in s, level (RMS of
// the loudest 60 ms), loops, decay factor.
const MOMENTS=[
  ["msg","a direct message arrives",[[0,"A4",1]],.9,.085],
  ["men","a mention arrives",[[0,"A4",.75],[.17,"A4",1]],1.1,.09],
  ["ring","a call rings (loop)",[[0,"D4",.9],[.2,"A4",.9],[.4,"B4",.8],[.8,"A4",.7]],3.2,.12,1],
  ["wait","the caller waits (loop)",[[0,"E4",.9],[.34,"D4",.7]],3,.06,1],
  ["join","a member joins the call",[[0,"D4",.8],[.13,"A4",1]],1,.07],
  ["leave","a member leaves the call",[[0,"A4",.9],[.13,"D4",.8]],1,.06],
  ["on","the microphone opens",[[0,"A4",1]],.35,.04,0,.35],
  ["off","the microphone closes",[[0,"D4",1]],.35,.045,0,.35],
  ["end","the call ends",[[0,"A4",.9],[.17,"E4",.8],[.36,"D4",.7]],1.3,.07],
  ["lost","the connection is lost",[[0,"D4",1],[.22,"D4",.75]],.8,.075,0,.5],
];

// A seeded noise, so each render is the same.
const rng=s=>()=>((s=Math.imul(s^s>>>15,1|s)+0x6D2B79F5|0),((s^s>>>14)>>>0)/4294967296*2-1);

// One mode of the wood: a sine that decays by 60 dB in t60, with a soft start.
function tone(o,t0,f,a,t60,att){const s=t0*SR|0,k=6.908/t60,n=Math.min(o.length-s,t60*1.3*SR|0);for(let i=0;i<n;i++){const t=i/SR;o[s+i]+=a*Math.sin(6.28318*f*t)*Math.exp(-k*t)*(1-Math.exp(-t/att))}}

// The felt that touches the wood: a short, low-passed noise.
function thud(o,t0,fc,a,t60,r){const s=t0*SR|0,c=1-Math.exp(-6.28318*fc/SR),n=Math.min(o.length-s,t60*1.5*SR|0);let y=0,z=0;for(let i=0;i<n;i++){const t=i/SR;y+=c*(r()-y);z+=c*(y-z);o[s+i]+=a*z*Math.exp(-6.908*t/t60)*(1-Math.exp(-t/.0012))}}

// One note: the inharmonic modes of a wooden bar, its body, then the felt.
function note(o,t,f,a,d,r){
 for(const [m,g,l,k] of [[1,1,.46,.0025],[1.006,.16,.3,.004],[2.76,.16,.1,.0015],[3.93,.34,.12,.0012],[6.7,.09,.05,.0008],[9.4,.07,.035,.0006]])tone(o,t,f*m,a*g,l*(m<2?d:.5+.5*d),k);tone(o,t,182,a*.42,.085,.002);tone(o,t,327,a*.26,.06,.0015);thud(o,t,1500,a*2.6,.03,r)
}

// The notes, the first echoes of a small wooden room, a low-pass at 4.2 kHz,
// the level, and a fade of 40 ms.
function render(m){const [id,,ns,dur,lev,loop,d=1]=m,L=dur*SR|0,o=new Float32Array(L+SR*.1|0),r=rng(77);
 for(const [t,n,a] of ns)note(o,t+.005,N[n],a,d,r);
 const w=new Float32Array(L);let lp=0,y=0;const c=1-Math.exp(-6.28318*4200/SR),c2=1-Math.exp(-6.28318*1500/SR);
 for(let i=0;i<L;i++){let e=0;for(const [ms,g] of [[11,.13],[19,.1],[31,.075],[47,.05]]){const j=i-(ms*SR/1000|0);if(j>=0)e+=g*o[j]}lp+=c2*(e-lp);y+=c*(o[i]+lp-y);w[i]=y}
 const W=SR*.06|0;let s=0,mx=0,pk=0;for(let i=0;i<L;i++){s+=w[i]**2-(i>=W?w[i-W]**2:0);mx=Math.max(mx,s);pk=Math.max(pk,Math.abs(w[i]))}
 const g=Math.min(lev/Math.sqrt(mx/W),.6/pk),F=SR*.04|0;for(let i=0;i<L;i++)w[i]*=g*Math.min(1,(L-1-i)/F);return w}

if(typeof module!=="undefined")module.exports={MOMENTS,render,SR};
