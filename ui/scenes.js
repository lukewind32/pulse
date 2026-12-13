// Procedural animated scenes. Each is a fragment shader body that defines
// vec3 scene(vec2 uv, vec2 p, float t)
//   uv: 0..1, origin bottom-left.   p: centred, y in -0.5..0.5, x scaled by aspect.

const SCENE_COMMON = `#version 300 es
precision highp float;
uniform vec2 uRes;
uniform float uTime;
out vec4 outColor;

float hash(vec2 p){ vec3 q = fract(vec3(p.xyx) * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
float noise(vec2 p){
  vec2 i = floor(p), f = fract(p); f = f*f*(3.-2.*f);
  return mix(mix(hash(i), hash(i+vec2(1,0)), f.x), mix(hash(i+vec2(0,1)), hash(i+vec2(1,1)), f.x), f.y);
}
float fbm(vec2 p){ float a = .5, s = 0.; for(int i=0;i<5;i++){ s += a*noise(p); p = mat2(1.6,1.2,-1.2,1.6)*p; a *= .5; } return s; }
float aspect(){ return uRes.x/uRes.y; }
float px(){ return 1.5/uRes.y; }

// One layer of twinkling stars. density: fraction of cells that hold a star.
vec3 stars(vec2 p, float cell, float density, float t){
  vec2 g = p*cell, i = floor(g), f = fract(g)-.5;
  float h = hash(i);
  if(h > density) return vec3(0);
  vec2 o = vec2(hash(i+7.1), hash(i+3.7)) - .5;
  float d = length(f - o*.6) / cell * uRes.y;          // distance in pixels
  float size = .7 + 1.5*pow(hash(i+9.2), 4.);
  float tw = .65 + .35*sin(t*(.6+2.*hash(i+1.3)) + h*90.);
  vec3 tint = mix(vec3(.7,.8,1.), vec3(1.,.88,.72), hash(i+5.5));
  return tint * tw * (smoothstep(size, 0., d) + .12*exp(-d*.45/size));
}

// ---- real sun and moon (only used when uLive is 1)
uniform float uLive;
uniform vec3 uSun, uMoon;       // x: -1 rise .. 1 set, y: height 0..1, z: altitude in degrees
uniform vec2 uPhase;            // x: lit fraction, y: +1 waxing, -1 waning

float dayAmt(){ return smoothstep(-4.,14.,uSun.z); }
float twiAmt(){ return smoothstep(-14.,-2.,uSun.z); }
float goldAmt(){ return exp(-pow((uSun.z-1.)/7.,2.)); }
vec2 bodyPos(vec3 b, float hor){ return vec2(b.x*.43*aspect(), hor + (.42-hor)*b.y); }

// Tints a daytime land colour for the current light.
vec3 lit(vec3 c){
  if(uLive < .5) return c;
  vec3 g = mix(mix(c*vec3(.17,.24,.44), c*vec3(.52,.46,.62), twiAmt()), c*1.03, dayAmt());
  return mix(g, g*vec3(1.22,.86,.66), goldAmt()*.7);
}

vec3 liveSky(vec2 p, float hor, float t, float discs){
  float h = clamp((p.y-hor)/.56, 0., 1.), day = dayAmt(), twi = twiAmt(), gold = goldAmt();
  vec2 s = bodyPos(uSun, hor), m = bodyPos(uMoon, hor);
  vec3 low  = mix(mix(vec3(.065,.115,.22), vec3(.45,.36,.55), twi), vec3(.72,.85,.98), day);
  vec3 high = mix(mix(vec3(.008,.014,.05), vec3(.07,.10,.30), twi), vec3(.13,.37,.76), day);
  low = mix(low, vec3(1.,.52,.26), gold*(.45+.55*exp(-abs(p.x-s.x)*1.6)));
  vec3 c = mix(low, high, smoothstep(0.,.8,pow(h,.75)));
  if(twi < 1.) c += (stars(p, 55., .18, t)*.8 + stars(p+4., 17., .08, t)) * (1.-twi) * smoothstep(0.,.25,h);

  float up = smoothstep(-4.,1.,uSun.z), ds = length(p-s);
  vec3 sunC = mix(vec3(1.,.55,.24), vec3(1.,.95,.82), smoothstep(0.,22.,uSun.z));
  c += sunC * (exp(-ds*5.)*.42 + exp(-ds*18.)*.35) * up;
  c = mix(c, sunC*1.08, smoothstep(.05+px(),.05-px(),ds)*up*discs);

  float mu = smoothstep(-2.,2.,uMoon.z), dm = length(p-m), R = .046;
  c += vec3(.55,.68,.95)*exp(-dm*7.)*.3*uPhase.x*mu*(1.-day);
  if(discs > 0. && dm < R+px()){
    vec2 q = (p-m)/R;
    vec3 n = vec3(q, sqrt(max(0.,1.-dot(q,q))));
    float k = 2.*uPhase.x - 1.;
    float shine = smoothstep(-.08,.12, dot(n, vec3(uPhase.y*sqrt(max(0.,1.-k*k)), 0, k)));
    float tex = .88 + .18*fbm(q*2.6) - .2*smoothstep(.52,.72,fbm(q*1.7+4.));
    vec3 face = mix(c + vec3(.025,.03,.045)*(1.-day), vec3(.96,.96,.91)*tex, shine*mix(1.,.65,day));
    c = mix(c, face, smoothstep(R+px(),R-px(),dm)*mu);
  }
  vec2 cq = vec2(p.x*1.4 + t*.009, p.y*5.5);
  float cl = smoothstep(.5,.85,fbm(cq + fbm(cq*1.8 + t*.004)));
  vec3 cloud = mix(mix(vec3(.08,.11,.21), vec3(.42,.34,.50), twi), vec3(1.,.97,.96), day);
  cloud = mix(cloud, vec3(1.,.62,.45), gold*.75);
  return mix(c, cloud, cl*.7*smoothstep(hor,hor+.16,p.y));
}
`;

const SCENE_MAIN = `
uniform vec3 uWeather;          // cloud cover, rain, snow, each 0..1
uniform float uCalm;            // 1 during a focus session: quieter and dimmer
vec3 weathered(vec3 c, vec2 uv, vec2 p, float t){
  float cloud = uWeather.x;
  if(cloud > 0.){
    float lum = dot(c, vec3(.3,.6,.1));
    c = mix(c, vec3(lum)*vec3(.86,.9,.98), cloud*.45);             // flatter, greyer light
    float k = smoothstep(.38, .78, fbm(vec2(p.x*1.3 + t*.012, p.y*3.2) + 3.1)) * smoothstep(.42, .85, uv.y);
    c = mix(c, vec3(.09 + .62*lum) * vec3(.94,.97,1.05), k*cloud*.8);
  }
  for(int i=0;i<3;i++){
    float d = float(i);
    if(uWeather.y > 0.){
      vec2 q = vec2((p.x + p.y*.12) * (38. + 26.*d), p.y * (5. + 2.*d) + t*(9. + 2.5*d));
      vec2 cell = floor(q), f = fract(q);
      float h = hash(cell + d*17.);
      float drop = step(h, .22*uWeather.y) * smoothstep(.14, 0., abs(f.x - .5)) * smoothstep(0., .5, f.y) * smoothstep(1., .5, f.y);
      c += vec3(.55,.65,.8) * drop * (.32 - .07*d);
    }
    if(uWeather.z > 0.){
      vec2 q = p * (11. + 8.*d);
      q.y += t*(.8 + .25*d);
      q.x += sin(t*.5 + q.y*.7 + d*2.)*.35;
      vec2 cell = floor(q), f = fract(q) - .5;
      float h = hash(cell + d*31.);
      vec2 o = vec2(hash(cell + 4.2), hash(cell + 8.9)) - .5;
      float flake = step(h, .45*uWeather.z) * smoothstep(.13 - .02*d, .02, length(f - o*.6));
      c = mix(c, vec3(.93,.96,1), flake*(.85 - .2*d));
    }
  }
  return c;
}
void main(){
  vec2 uv = gl_FragCoord.xy/uRes;
  vec2 p = (gl_FragCoord.xy - .5*uRes)/uRes.y;
  vec3 c = weathered(scene(uv, p, uTime), uv, p, uTime);
  c = mix(c, vec3(dot(c, vec3(.3,.6,.1)))*vec3(.8,.86,1.), uCalm*.4) * (1. - .42*uCalm);
  c += (hash(gl_FragCoord.xy + fract(uTime)) - .5)/255.;   // dither to avoid banding
  outColor = vec4(c, 1);
}`;

const SCENES = {
  space: `
vec3 scene(vec2 uv, vec2 p, float t){
  vec3 c = mix(vec3(.008,.01,.035), vec3(.02,.012,.06), uv.y);
  vec2 q = p*1.6 + vec2(t*.004, 0);
  vec2 w = vec2(fbm(q+vec2(0,t*.006)), fbm(q+vec2(5.2,1.3)));
  float n = fbm(q + 1.8*w);
  float band = exp(-pow((p.y - .45*p.x + .05)*2.0, 2.));
  c += vec3(.36,.10,.55) * pow(n,2.2) * 1.5 * (.35+band);
  c += vec3(.02,.32,.55) * pow(fbm(q*1.7 - w + 3.),3.) * 2.2 * band;
  c += vec3(.95,.35,.35) * pow(fbm(q*2.3 + 2.*w + 9.),5.) * 3.5 * band;
  c *= 1. - .55*smoothstep(.45,.8,fbm(q*3.1+w*2.)) * band;   // dust lanes
  c += stars(p + vec2(t*.0012,0), 70., .22, t)*.55;
  c += stars(p + vec2(t*.0025,0) + 11., 28., .16, t)*.85;
  c += stars(p + vec2(t*.0045,0) + 23., 9., .12, t)*1.2;

  // ringed planet, lower right
  vec2 pc = vec2(aspect()*.40, -.31);
  float R = min(.17, aspect()*.22);
  vec2 d = p - pc;
  vec2 rd = mat2(.94,.34,-.34,.94)*d;
  float ring = length(vec2(rd.x, rd.y*3.4))/R;
  float ringA = smoothstep(1.35,1.42,ring)*(1.-smoothstep(2.05,2.12,ring)) * (.35+.55*noise(vec2(ring*26.,0)));
  vec3 ringC = mix(vec3(.55,.45,.40), vec3(.9,.8,.68), noise(vec2(ring*11.,3)));
  if(rd.y > 0.) c = mix(c, ringC*.75, ringA);
  float r = length(d)/R;
  if(r < 1.02){
    vec3 n3 = vec3(d/R, sqrt(max(0.,1.-r*r)));
    float light = clamp(dot(n3, normalize(vec3(-.6,.55,.55))),0.,1.);
    float bands = fbm(vec2(rd.y/R*5. + fbm(vec2(rd.x/R*2.+t*.015, rd.y/R*3.))*1.2, 2.));
    vec3 body = mix(vec3(.42,.22,.30), vec3(.95,.68,.48), bands);
    vec3 pl = body*(light*1.15+.03) + vec3(.35,.45,.9)*pow(1.-n3.z,3.)*light;
    c = mix(c, pl, smoothstep(1., 1.-px()/R*2., r));
  }
  c += vec3(.25,.2,.55)*exp(-max(0.,r-1.)*9.)*step(1.,r)*.45;
  if(rd.y <= 0.) c = mix(c, ringC*(r<1.25 && d.x>0. ? .45 : 1.), ringA);

  // occasional shooting star
  float k = floor(t/7.), f = fract(t/7.)*7.;
  if(f < 1.1){
    vec2 s = vec2((hash(vec2(k,1))-.5)*aspect(), .15+.3*hash(vec2(k,2)));
    vec2 dir = normalize(vec2(-1,-.42));
    vec2 rel = p - (s + dir*f*.8);
    float along = dot(rel,-dir), across = abs(dot(rel, vec2(-dir.y,dir.x)));
    if(along > 0.) c += vec3(.8,.9,1.) * smoothstep(px()*1.5,0.,across) * exp(-along*14.) * sin(f/1.1*3.14159);
  }
  return c;
}`,

  aurora: `
float ridge(float x, float base, float amp, float seed){ return base + amp*(fbm(vec2(x*2.2+seed, seed))-.5) + amp*.18*(noise(vec2(x*19.+seed,0))-.5); }
vec3 sky(vec2 p, float t){
  float h = clamp(p.y+.5, 0., 1.);
  vec3 c = mix(vec3(.03,.13,.20), vec3(.004,.012,.045), smoothstep(.15,.9,h));
  c += stars(p, 60., .2, t)*.6*smoothstep(.2,.6,h) + stars(p+4., 17., .1, t)*.8*smoothstep(.25,.6,h);
  for(int i=0;i<3;i++){
    float fi = float(i);
    float x = p.x*(1.1+fi*.35) + fi*3.1;
    float base = -.02 + fi*.09 + .16*(fbm(vec2(x*.9 + t*.025, fi))-.5) + .04*sin(x*3.+t*.11+fi);
    float d = p.y - base;
    float curtain = .35 + .95*pow(fbm(vec2(x*7. + .6*fbm(vec2(x*2.,t*.08)), t*.07+fi*4.)), 2.)*1.6;
    float shape = smoothstep(-.025,.012,d) * exp(-max(d,0.)*(4.5-fi));
    vec3 col = mix(vec3(.08,1.,.55), vec3(.55,.18,.95), clamp(d*3.4,0.,1.));
    c += col * shape * curtain * (.55-.1*fi);
  }
  return c;
}
vec3 scene(vec2 uv, vec2 p, float t){
  float shore = -.27;
  bool water = p.y < shore;
  vec2 q = p;
  if(water) q = vec2(p.x + .006*sin(p.y*260.+t*1.4)*(shore-p.y)*9. + .004*(noise(vec2(p.x*9., p.y*90.-t*.6))-.5), 2.*shore - p.y);
  vec3 c = sky(q, t);
  float far = ridge(q.x, -.12, .22, 2.);
  float m = smoothstep(px(), -px(), q.y - far);
  float snow = smoothstep(.05,.0, far - q.y - .035*fbm(q*vec2(30,45)));
  c = mix(c, mix(vec3(.012,.04,.065), vec3(.16,.33,.40), snow*.7), m);
  float near = ridge(q.x, -.215, .09, 8.) ;
  float cell = q.x*55., id = floor(cell), f = abs(fract(cell)-.5)*2.;
  near += (.018+.035*hash(vec2(id,3))) * max(0., 1.-f*1.25) * (.8+.2*step(.5,fract(q.y*140.)));
  c = mix(c, vec3(.003,.014,.022), smoothstep(px(), -px(), q.y - near));
  if(water){
    c *= .62; c += vec3(.0,.015,.025);
    c += vec3(.3,.8,.65) * pow(noise(vec2(p.x*22., p.y*240.+t)),9.) * .35;
  }
  return c;
}`,

  mountains: `
vec3 scene(vec2 uv, vec2 p, float t){
  float h = clamp(p.y+.5,0.,1.);
  bool live = uLive > .5;
  vec3 c = mix(vec3(.99,.78,.62), vec3(.52,.72,.93), smoothstep(.35,.68,h));
  c = mix(c, vec3(.15,.34,.70), smoothstep(.62,1.05,h));
  vec2 sun = vec2(-aspect()*.27, .13);
  float ds = length(p-sun);
  c += vec3(1.,.72,.42)*exp(-ds*5.)*.5 + vec3(1.,.93,.75)*smoothstep(.052,.048,ds);
  // clouds
  vec2 cq = vec2(p.x*1.5 + t*.012, p.y*4.2);
  float cl = fbm(cq + fbm(cq*2. + t*.006));
  float ca = smoothstep(.5,.82,cl) * smoothstep(.0,.25,p.y);
  c = mix(c, mix(vec3(1.,.80,.72), vec3(1.,.97,.95), smoothstep(.55,.8,cl)), ca*.85);
  if(live) c = liveSky(p, -.03, t, 1.);
  vec3 haze = live ? mix(lit(vec3(.86,.80,.82)), vec3(1.,.55,.34), goldAmt()*.35) : vec3(.86,.77,.77);

  // mountain ranges, far to near
  for(int i=0;i<4;i++){
    float fi = float(i);
    float x = p.x*(1.3+fi*.25) + fi*7.3;
    float peaks = 1. - abs(2.*noise(vec2(x*1.7, fi)) - 1.);
    float r = .03 - fi*.105 + (.21-fi*.025)*(peaks*.62 + fbm(vec2(x*3.6,fi*2.))*.7 - .55) + .012*noise(vec2(x*31.,0));
    float m = smoothstep(px(), -px(), p.y - r);
    vec3 base = i==0 ? vec3(.47,.54,.74) : i==1 ? vec3(.29,.40,.57) : i==2 ? vec3(.14,.29,.35) : vec3(.06,.18,.17);
    vec3 col = base * (.9 + .2*fbm(vec2(x*9., p.y*14.)));
    if(i < 2){
      float cap = smoothstep(.0,.012, p.y - (r - .045 - .03*fbm(vec2(x*14., p.y*22.))) ) * smoothstep(-.02,.05, r - (.05 - fi*.11));
      col = mix(col, i==0 ? vec3(.93,.87,.93) : vec3(.80,.82,.92), cap);
    }
    col = lit(col);
    col = mix(col, haze, smoothstep(.04 - fi*.105, -.2 - fi*.105, p.y)*(.55-.13*fi));
    c = mix(c, col, m);
  }
  // forest in the foreground
  for(int i=0;i<2;i++){
    float fi = float(i);
    float cells = 26. - fi*9.;
    float sway = .0015*sin(t*.7 + p.x*9.);
    float base = -.37 - fi*.085 + .06*(fbm(vec2(p.x*2.+fi*9.,1.))-.5);
    float top = base;
    for(int j=-1;j<=1;j++){
      float id = floor(p.x*cells) + float(j);
      float cx = (id + .5 + .5*(hash(vec2(id,fi))-.5))/cells;
      float th = (.06 + .07*hash(vec2(id,fi+5.))) * (1.+fi*.45);
      float up = clamp((p.y-base)/th, 0., 1.);
      float tier = 1. - .35*fract(up*6.);
      float w = th*.24*(1.-up)*tier + px();
      if(abs(p.x - cx - sway*up*4.) < w && p.y < base + th) top = max(top, p.y + .001);
    }
    float m = smoothstep(px(), -px(), p.y - top);
    c = mix(c, lit(i==0 ? vec3(.035,.12,.11) : vec3(.012,.055,.05)), m);
  }
  // drifting mist and a few birds
  c = mix(c, live ? haze : vec3(.88,.82,.83), .28*fbm(vec2(p.x*2.5 - t*.02, p.y*9.))*exp(-pow((p.y+.29)*14.,2.)));
  for(int i=0;i<5;i++){
    float fi = float(i), a = aspect()+.4;
    vec2 b = vec2(mod(t*.018 + fi*.045 + hash(vec2(fi,2))*.03, a) - a*.5, .39 + .04*hash(vec2(fi,4)) + .006*sin(t*.8+fi));
    vec2 d = (p-b)/(.008+.003*hash(vec2(fi,7)));
    float wing = abs(d.y - (abs(d.x)*(.45*sin(t*5.+fi*2.)) - .25*d.x*d.x*.3));
    if(abs(d.x)<1.) c = mix(c, vec3(.1,.13,.22), smoothstep(.28,.08,wing) * (live ? dayAmt() : 1.));
  }
  return c;
}`,

  desert: `
float dune(float x, float i){
  float s = i*13.7;
  return .0 - i*.11 + (.11+i*.012)*sin(x*(2.1-i*.2) + s) * .55 + .12*(noise(vec2(x*1.3+s, s))-.5);
}
vec3 scene(vec2 uv, vec2 p, float t){
  float h = clamp(p.y+.5,0.,1.);
  vec3 c = mix(vec3(1.,.66,.34), vec3(.93,.40,.38), smoothstep(.42,.64,h));
  c = mix(c, vec3(.44,.22,.45), smoothstep(.62,.82,h));
  c = mix(c, vec3(.11,.09,.27), smoothstep(.78,1.02,h));
  c += stars(p, 45., .14, t)*smoothstep(.72,1.,h)*.7;
  vec2 sun = vec2(aspect()*.2, .045);
  float ds = length(p-sun);
  c += vec3(1.,.55,.25)*exp(-ds*4.2)*.55;
  c = mix(c, mix(vec3(1.,.66,.33), vec3(1.,.93,.70), smoothstep(-.1,.14,p.y-sun.y)), smoothstep(.115+px(),.115-px(),ds));
  vec2 cq = vec2(p.x*1.1 + t*.006, p.y*11.);
  c = mix(c, vec3(.99,.55,.45), smoothstep(.52,.85,fbm(cq + fbm(cq)))*.55*smoothstep(.02,.2,p.y)*(1.-smoothstep(.3,.45,p.y)));
  if(uLive > .5) c = liveSky(p, -.02, t, 1.);

  for(int i=0;i<5;i++){
    float fi = float(i);
    float x = p.x*(1.+fi*.08) + fi*.9;
    float r = dune(x, fi) - .02;
    float depth = r - p.y;
    float m = smoothstep(px(), -px(), -depth);
    if(m <= 0.) continue;
    float k = fi/4.;
    vec3 sunlit = mix(vec3(.95,.55,.38), vec3(.80,.36,.17), k);
    vec3 shade = mix(vec3(.66,.31,.37), vec3(.24,.075,.13), k);
    // shadow side of each crest, with a curved edge running down the face
    float slope = (dune(x+.012,fi) - dune(x-.012,fi))/.024;
    float bend = dune(x + depth*1.3 + .05*sin(depth*18.+fi), fi) - dune(x + depth*1.3 - .02, fi);
    float side = smoothstep(-.012,.012, -(slope*.05 + bend*.6));
    if(uLive > .5) side = mix(1.-side, side, smoothstep(-.25,.25,uSun.x));   // shadows follow the sun
    vec3 col = mix(sunlit, shade, side);
    col *= 1. - .45*smoothstep(0.,.25,depth);
    col += (noise(vec2(x*40., (p.y - r*.7)*420.))-.5)*.035*(.4+k);       // wind ripples
    col += vec3(1.,.72,.45)*exp(-depth*260.)*.28*(1.-side);               // lit crest
    col = mix(col, vec3(.96,.57,.40), (1.-k)*.34);
    col = lit(col);
    c = mix(c, col, m);
  }
  // blowing sand
  for(int i=0;i<3;i++){
    float fi = float(i);
    vec2 g = vec2(p.x - t*(.09+.05*fi), p.y + .02*sin(p.x*5.+t+fi)) * vec2(60.-fi*12., 210.-fi*40.);
    float n = smoothstep(.83,.98,noise(g*vec2(.35,.5)+fi*19.));
    c += lit(vec3(1.,.72,.48))*n*.16*smoothstep(.05,-.3,p.y)*fbm(vec2(p.x*2.-t*.15,p.y*6.));
  }
  return c;
}`,

  ocean: `
vec3 skyColor(vec2 p, float t, vec2 moon, float disc){
  if(uLive > .5) return liveSky(p, -.06, t, disc);
  float h = max(p.y + .06, 0.);
  vec3 c = mix(vec3(.20,.38,.55), vec3(.055,.11,.27), smoothstep(0.,.28,h));
  c = mix(c, vec3(.012,.022,.085), smoothstep(.22,.62,h));
  float ds = length(p-moon);
  c += vec3(.55,.68,.95)*exp(-ds*6.)*.32;
  c += stars(p, 55., .16, t)*smoothstep(.08,.4,h)*.7;
  if(disc > 0. && ds < .075){
    float m = .86 + .2*fbm((p-moon)*38.) - .16*smoothstep(.55,.7,fbm((p-moon)*22.+4.));
    c = mix(c, vec3(.96,.96,.92)*m, smoothstep(.066+px(),.066-px(),ds));
  }
  vec2 cq = vec2(p.x*1.4 - t*.008, p.y*6.);
  float cl = smoothstep(.48,.85,fbm(cq + fbm(cq*1.8)));
  c = mix(c, vec3(.10,.16,.31) + vec3(.35,.42,.6)*exp(-ds*5.), cl*.75*smoothstep(0.,.12,h));
  return c;
}
vec3 scene(vec2 uv, vec2 p, float t){
  float hor = -.06;
  vec2 moon = vec2(-aspect()*.40, .34);
  // which body lays the glittering path on the water, its colour and strength
  vec2 lamp = moon; vec3 glow = vec3(.75,.85,1.); float power = 1.;
  if(uLive > .5){
    float s = smoothstep(-3.,2.,uSun.z);
    lamp = s > 0. ? bodyPos(uSun, hor) : bodyPos(uMoon, hor);
    glow = s > 0. ? mix(vec3(1.,.55,.25), vec3(1.,.95,.85), smoothstep(0.,22.,uSun.z)) : vec3(.75,.85,1.);
    power = s > 0. ? s : uPhase.x*smoothstep(-2.,3.,uMoon.z);
  }
  if(p.y > hor) return skyColor(p, t, moon, 1.);
  float d = hor - p.y;                     // below the horizon
  float z = 1./(d+.025);                   // perspective distance
  vec2 w = vec2(p.x*z, z);
  float n1 = noise(w*vec2(5.,2.2) + vec2(t*.25, t*.9));
  float n2 = noise(w*vec2(11.,5.) - vec2(t*.4, -t*1.3));
  float n3 = noise(w*vec2(2.,.8) + vec2(0, t*.5));
  float wave = (n1*.5 + n2*.25 + n3*.6) - .68;
  vec2 rp = vec2(p.x + wave*.06*smoothstep(0.,.2,d), hor + d*.9 + wave*.16*smoothstep(0.,.3,d));
  vec3 c = skyColor(rp, t, moon, 0.) * mix(.85,.34,smoothstep(0.,.4,d));
  float path = exp(-pow((p.x - lamp.x)/(.035 + d*.34), 2.));
  float glint = smoothstep(.58,.95, n1*.55 + n2*.55);
  if(uLive > .5) c = mix(c, lit(vec3(.04,.22,.32)), smoothstep(0.,.35,d)*.45);
  c += glow * path * (glint*.95 + .07) * power;
  c += lit(vec3(.08,.16,.25))*wave*.35;
  c = mix(c, uLive > .5 ? liveSky(vec2(p.x, hor+.004), hor, t, 0.) : vec3(.19,.34,.50), exp(-d*55.)*.8);   // haze at the horizon
  return c;
}`,
};

// The user's own pictures, filling the screen and drifting very slowly.
SCENES.photos = `
uniform sampler2D uPhotoA, uPhotoB;
uniform vec2 uSizeA, uSizeB;
uniform float uPhotoMix;
vec3 picture(sampler2D photo, vec2 size, vec2 uv, float t){
  if(size.x < 1.) return mix(vec3(.07,.08,.16), vec3(.24,.18,.36), uv.y);       // no pictures yet
  float screen = aspect(), shape = size.x/size.y;
  vec2 c = uv - .5;
  c *= screen > shape ? vec2(1., shape/screen) : vec2(screen/shape, 1.);
  c /= 1.05 + .03*sin(t*.03);
  c += .012*vec2(sin(t*.021), cos(t*.017));
  return texture(photo, vec2(.5 + c.x, .5 - c.y)).rgb;
}
vec3 scene(vec2 uv, vec2 p, float t){
  return mix(picture(uPhotoA, uSizeA, uv, t), picture(uPhotoB, uSizeB, uv, t), uPhotoMix);
}
`;
