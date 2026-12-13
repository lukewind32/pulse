'use strict';

const DEFAULTS = {
  background: 'mountains', cycleMinutes: 15, hour24: false, showCities: true,
  font: 'refined', followSun: false, location: '', showQuote: true, weather: true, tempUnit: 'auto', showMedia: true, calendarUrl: '', otherScreens: 'same', hideIcons: true, glassDock: true, ambient: false, ambientVolume: 35, stats: true, photoFolder: '',
  cities: [{ name: 'New York', tz: 'America/New_York' }, { name: 'London', tz: 'Europe/London' }, { name: 'Tokyo', tz: 'Asia/Tokyo' }],
};
const params = new URLSearchParams(location.search);
let settings = { ...DEFAULTS, ...(window.__SETTINGS__ || {}) };
if (params.get('bg')) settings.background = params.get('bg');
if (params.get('font')) settings.font = params.get('font');
if (params.has('live')) settings.followSun = true;
const ORDER = ['mountains', 'desert', 'ocean', 'aurora', 'space'];

// Rounded numerals drawn as thick strokes: [advance width, SVG path]. Height is 140.
const STROKE = 27;
const GLYPHS = {
  0: [80, 'M0 40 A40 40 0 0 1 80 40 L80 100 A40 40 0 0 1 0 100 Z'],
  1: [50, 'M4 28 L46 0 L46 140'],
  2: [78, 'M4 36 C4 14 20 0 40 0 C62 0 76 15 76 35 C76 52 66 65 52 80 L4 140 L78 140'],
  3: [80, 'M6 22 C14 7 26 0 41 0 C62 0 75 14 75 33 C75 53 60 66 34 66 C62 66 80 80 80 102 C80 125 62 140 40 140 C23 140 9 132 2 118'],
  4: [86, 'M64 140 L64 0 L0 99 L86 99'],
  5: [80, 'M70 0 L14 0 L8 68 C17 57 29 52 42 52 C64 52 80 70 80 95 C80 121 63 140 39 140 C23 140 11 134 3 122'],
  6: [80, 'M66 7 C58 2 51 0 44 0 C18 0 0 32 0 85 C0 121 16 140 40 140 C63 140 80 122 80 98 C80 74 64 57 42 57 C22 57 6 69 1 87'],
  7: [78, 'M0 0 L78 0 L28 140'],
  8: [80, 'M40 0 C60 0 73 14 73 33 C73 52 60 66 40 66 C20 66 7 52 7 33 C7 14 20 0 40 0 Z M40 66 C64 66 80 82 80 103 C80 125 64 140 40 140 C16 140 0 125 0 103 C0 82 16 66 40 66 Z'],
  9: [80, 'M14 133 C22 138 29 140 36 140 C62 140 80 108 80 55 C80 19 64 0 40 0 C17 0 0 18 0 42 C0 66 16 83 38 83 C58 83 74 71 79 53'],
  ':': [8, 'M4 42 L4 42.1 M4 104 L4 104.1'],
};
const GAP = STROKE + 15;

// Installed Windows fonts: [family, weight, letter spacing as a fraction of the size]. 'rounded' uses the strokes above.
const FONTS = {
  refined: ['"Segoe UI Variable Display", "Segoe UI"', 600, -.012],
  light: ['"Segoe UI Variable Display", "Segoe UI"', 350, 0],
  modern: ['Bahnschrift', 600, 0],
  serif: ['Cambria, Georgia', 700, 0],
};

function clockParts(date, tz) {
  const f = new Intl.DateTimeFormat('en-US', { hour: 'numeric', minute: '2-digit', hourCycle: settings.hour24 ? 'h23' : 'h12', timeZone: tz });
  const o = {};
  for (const part of f.formatToParts(date)) o[part.type] = part.value;
  return o;
}

function now() {
  const d = new Date();
  const day = params.get('date');
  if (day) { const [y, mo, dd] = day.split('-').map(Number); d.setFullYear(y, mo - 1, dd); }
  const t = params.get('t');
  if (t) { const [h, m] = t.split(':').map(Number); d.setHours(h, m); }
  return d;
}

// ---------------------------------------------------------------- WebGL setup
const canvas = document.getElementById('gl');
const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'low-power', preserveDrawingBuffer: true });

const VERT = `#version 300 es
void main(){ vec2 v = vec2((gl_VertexID<<1)&2, gl_VertexID&2); gl_Position = vec4(v*2.-1., 0, 1); }`;

const GLASS = `#version 300 es
precision highp float;
uniform sampler2D uScene, uOld, uNew;
uniform vec2 uRes;
uniform vec4 uRect;          // clock area in pixels: x, y (from bottom), w, h
uniform float uBevel, uMix;
uniform vec3 uOrb;           // the Pulse orb: centre x, centre y (from bottom), radius
uniform float uGlow, uSpin;  // 0..1 while hovered or open; seconds of slow rotation
uniform float uRing;         // share of the next timer still to run
uniform vec3 uMood;          // how much Pulse is listening, thinking, speaking
uniform float uLevel;        // loudness of the voice being heard or spoken
uniform vec4 uTint;          // colour of the album cover, and how strongly to use it
out vec4 outColor;

// r: signed distance in pixels (positive inside), g: coverage
vec2 field(vec2 frag){
  vec2 uv = (frag - uRect.xy)/uRect.zw;
  uv.y = 1. - uv.y;
  if(uv.x<0.||uv.x>1.||uv.y<0.||uv.y>1.) return vec2(-1e4, 0);
  return mix(texture(uOld, uv).rg, texture(uNew, uv).rg, uMix);
}
vec3 sceneAt(vec2 frag, float lod){ return textureLod(uScene, frag/uRes, lod).rgb; }
vec3 soft(vec2 frag, float lod, float r){
  return (sceneAt(frag+vec2(r,r),lod) + sceneAt(frag+vec2(-r,r),lod) + sceneAt(frag+vec2(r,-r),lod) + sceneAt(frag+vec2(-r,-r),lod))*.25;
}

vec3 hue(float a){             // cyan -> violet -> pink and round again
  float t = fract(a/6.2831853)*3.;
  vec3 c = vec3(.30,.90,1.), v = vec3(.46,.34,1.), k = vec3(1.,.42,.84);
  return t<1. ? mix(c,v,t) : t<2. ? mix(v,k,t-1.) : mix(k,c,t-2.);
}

// A drop of liquid glass with slowly turning light inside it.
vec3 orb(vec2 frag, vec3 col){
  float R = uOrb.z;
  vec2 p = frag - uOrb.xy;
  float dist = length(p), r = dist/R;
  if(R < 1. || r > 2.6) return col;
  vec2 n = p/max(dist, 1e-4);
  float breathe = .5 + .5*sin(uSpin*1.7);

  // shadow below and coloured light around
  float under = length(p + vec2(0, R*.28))/R;
  col *= 1. - .22*exp(-max(under-1., 0.)*3.5)*step(1., r);
  float halo = exp(-max(r-1., 0.)*mix(3.6, 2.2, uGlow))*(1.-smoothstep(2.0, 2.6, r));
  col += hue(atan(p.y,p.x) + uSpin*.45) * halo * (.17 + .07*breathe + .33*uGlow) * step(1., r);

  if(uRing > 0.){
    float turn = fract(atan(p.x, p.y)/6.2831853);                       // 0 at the top, clockwise
    float band = 1. - smoothstep(0., 1.5, abs(dist - R*1.3) - max(1., R*.035));
    col = mix(col, turn <= uRing ? hue(turn*6.2831853)*.45 + .6 : vec3(1), band*(turn <= uRing ? .95 : .18));
  }

  // ripples: drawn inwards while listening, sent outwards while speaking
  for(int i=0;i<3;i++){
    float phase = fract(uSpin*.6 + float(i)/3.);
    float fade = sin(phase*3.14159265);              // nothing at either end, so no ripple pops in or out
    float in_ = exp(-pow((r - (2.2 - phase*1.1))*13., 2.)) * fade;
    float out_ = exp(-pow((r - (1.08 + phase*1.2))*13., 2.)) * fade;
    float wave = in_*uMood.x*(.25 + .75*uLevel) + out_*uMood.z*(.15 + .85*uLevel);
    col += hue(atan(p.y,p.x) + float(i)*2.) * wave * .8;
  }
  if(uMood.y > .01){                                                     // a comet circling while thinking
    float tail = fract(atan(p.y,p.x)/6.2831853 + uSpin*.25);
    col += vec3(.85,.9,1.) * pow(tail, 4.) * smoothstep(1., .9, tail) * (1. - smoothstep(0., 2., abs(dist - R*1.18) - max(1., R*.04))) * uMood.y;
  }

  float cover = clamp(dist < R ? R-dist+.5 : .5-(dist-R), 0., 1.);
  if(cover <= 0.) return col;

  // what lies behind, magnified and bent at the rim, slightly split into colours
  float bend = pow(clamp(r,0.,1.), 5.);
  vec2 lens = uOrb.xy + p*.72;
  vec2 off = -n*bend*R*.75;
  float blur = max(1., R*.03);
  vec3 glass = vec3(soft(lens + off*1.12, 1.2, blur).r, soft(lens + off, 1.2, blur).g, soft(lens + off*.88, 1.2, blur).b);
  glass = glass*1.08 + .05;

  // the light inside: three soft blobs circling each other
  vec2 q = p/R;
  vec3 light = vec3(0);
  float amount = 0.;
  for(int i=0;i<3;i++){
    float k = float(i);
    float a = uSpin*(.55 + .12*k) + k*2.0944;
    vec2 c = vec2(cos(a), sin(a)) * (.47 + .07*sin(uSpin*.8 + k*2.));
    vec2 d = q - c;
    float w = exp(-dot(d,d)*4.6);
    light += hue(k*2.0944 + uSpin*.25) * w*w*w;   // cubed, so the colours stay distinct
    amount += w*w*w;
  }
  light /= max(amount, 1e-4);
  light = mix(light, uTint.rgb*1.25 + light*.25, uTint.a);
  float fill = (1.-smoothstep(.68, 1., r)) * clamp(.35 + amount*1.6, 0., 1.);
  glass = mix(glass, light*(1.08 + .22*uGlow), fill*(.86 + .12*uGlow));
  glass += vec3(1) * exp(-dot(q,q)*(20. - 6.*breathe)) * (.60 + .35*uGlow);   // beating heart

  // glass surface: bright rim, a highlight above, light gathered below
  vec2 L = normalize(vec2(-.55,.83));
  float facing = dot(n, L);
  float rim = smoothstep(1. - max(.07, 2.2/R), 1., r);
  glass = mix(glass, vec3(1), rim*clamp(.28 + .7*pow(abs(facing), 2.), 0., 1.));
  glass += pow(clamp(r,0.,1.), 3.)*(.26*pow(max(facing,0.),3.) + .20*pow(max(-facing,0.),3.));
  vec2 h = vec2(dot(q - L*.62, vec2(L.y,-L.x))*2.1, dot(q - L*.62, L)*5.2);
  glass += .75*exp(-dot(h,h));
  glass += .5*exp(-dot(q - vec2(.38,-.52), q - vec2(.38,-.52))*55.);
  return mix(col, clamp(glass*(1. + .12*uGlow), 0., 1.), cover);
}

void main(){
  vec2 frag = gl_FragCoord.xy;
  vec3 col = sceneAt(frag, 0.);
  vec2 f = field(frag);

  // soft drop shadow under the glass
  float sd = field(frag + vec2(0, uBevel*.55)).x;
  col *= 1. - .26*exp(-max(-sd, 0.)/(uBevel*.85))*step(-9e3, sd)*(1. - f.y);

  if(f.y > .001){
    float e = max(2., uBevel*.12);
    vec2 g = vec2(field(frag+vec2(e,0)).x - field(frag-vec2(e,0)).x, field(frag+vec2(0,e)).x - field(frag-vec2(0,e)).x);
    vec2 n = -g / max(length(g), 1e-4) * min(length(g)/(2.*e)*1.4, 1.);   // points out of the glass
    float d = max(f.x, 0.);
    float t = clamp(d/uBevel, 0., 1.);
    float bend = pow(1.-t, 2.2);                      // strong at the rim, flat in the middle
    vec2 off = n*bend*uBevel*1.9;
    vec2 base = (frag - (uRect.xy+uRect.zw*.5))*-.03;  // slight magnification
    float r = max(1.5, uBevel*.07);
    vec3 glass;
    glass.r = soft(frag + base + off*1.12, 1.6, r).r;
    glass.g = soft(frag + base + off,      1.6, r).g;
    glass.b = soft(frag + base + off*.88,  1.6, r).b;

    float lum = dot(glass, vec3(.3,.6,.1));
    glass = mix(vec3(lum), glass, 1.35);              // richer colour through the glass
    glass = glass*1.10 + .035;
    glass = mix(glass, vec3(1), .17 + .13*(1.-smoothstep(.1,.6,lum)));
    float v = clamp((frag.y - uRect.y)/uRect.w, 0., 1.);
    glass += .07*smoothstep(.45,1.,v);

    vec2 L = normalize(vec2(-.55,.83));
    float facing = dot(n, L);
    float rim = 1. - smoothstep(.6, max(2.4, uBevel*.11), d);
    glass = mix(glass, vec3(1), rim*clamp(.22 + .75*pow(abs(facing), 2.5), 0., 1.));
    glass += bend*(.30*pow(max(facing,0.),3.) + .14*pow(max(-facing,0.),3.));
    glass -= bend*(1.-rim)*.10*(1.-abs(facing));      // thickness shading along the sides
    col = mix(col, clamp(glass,0.,1.), f.y);
  }
  col = orb(frag, col);
  outColor = vec4(col, 1);
}`;

function program(fragment) {
  const p = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, fragment]]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    gl.attachShader(p, s);
  }
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
  const cache = {};
  p.u = name => (name in cache ? cache[name] : (cache[name] = gl.getUniformLocation(p, name)));
  return p;
}

const scenePrograms = {};
const sceneProgram = name => (scenePrograms[name] ||= program(SCENE_COMMON + SCENES[name] + SCENE_MAIN));
let glassProgram, sceneTex, sceneFbo, sceneSize = [1, 1];
let clock = null;       // { rect, bevel, key, tex, oldTex, changedAt }
let dirty = true;

function makeTexture(minFilter) {
  const t = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, t);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, minFilter);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.MIRRORED_REPEAT);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.MIRRORED_REPEAT);
  return t;
}

function resize() {
  canvas.width = Math.max(1, Math.round(innerWidth * devicePixelRatio));
  canvas.height = Math.max(1, Math.round(innerHeight * devicePixelRatio));
  const scale = Math.min(1, 1600 / Math.max(canvas.width, canvas.height));
  sceneSize = [Math.round(canvas.width * scale), Math.round(canvas.height * scale)];
  if (sceneTex) gl.deleteTexture(sceneTex);
  sceneTex = makeTexture(gl.LINEAR_MIPMAP_LINEAR);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, ...sceneSize, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
  sceneFbo ||= gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, sceneFbo);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, sceneTex, 0);
  if (clock) { gl.deleteTexture(clock.tex); gl.deleteTexture(clock.oldTex); clock = null; }
  updateText();
}

// ---------------------------------------------------- distance field for digits
function edt1d(grid, offset, stride, n, f, v, z) {
  let k = 0;
  v[0] = 0; z[0] = -1e20; z[1] = 1e20;
  for (let q = 0; q < n; q++) f[q] = grid[offset + q * stride];
  for (let q = 1; q < n; q++) {
    let s;
    do {
      const r = v[k];
      s = (f[q] - f[r] + q * q - r * r) / (2 * (q - r));
    } while (s <= z[k] && --k >= 0);
    k++; v[k] = q; z[k] = s; z[k + 1] = 1e20;
  }
  for (let q = 0, j = 0; q < n; q++) {
    while (z[j + 1] < q) j++;
    const r = v[j];
    grid[offset + q * stride] = f[r] + (q - r) * (q - r);
  }
}
function edt(grid, w, h) {
  const n = Math.max(w, h), f = new Float64Array(n), v = new Int32Array(n), z = new Float64Array(n + 1);
  for (let x = 0; x < w; x++) edt1d(grid, x, w, h, f, v, z);
  for (let y = 0; y < h; y++) edt1d(grid, y * w, 1, w, f, v, z);
}

function distanceTexture(mask, w, h) {
  const alpha = mask.getImageData(0, 0, w, h).data;
  const outer = new Float64Array(w * h), inner = new Float64Array(w * h);
  for (let i = 0; i < w * h; i++) {
    const a = alpha[i * 4 + 3] / 255;
    outer[i] = a === 1 ? 0 : a === 0 ? 1e20 : Math.max(0, .5 - a) ** 2;
    inner[i] = a === 1 ? 1e20 : a === 0 ? 0 : Math.max(0, a - .5) ** 2;
  }
  edt(outer, w, h); edt(inner, w, h);
  const data = new Float32Array(w * h * 4);
  let deepest = 1;
  for (let i = 0; i < w * h; i++) {
    deepest = Math.max(deepest, inner[i]);
    data[i * 4] = Math.sqrt(inner[i]) - Math.sqrt(outer[i]);
    data[i * 4 + 1] = alpha[i * 4 + 3] / 255;
  }
  const t = makeTexture(gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.FLOAT, data);
  return { tex: t, depth: Math.sqrt(deepest) };
}

const lineWidthUnits = chars => [...chars].reduce((w, c) => w + GLYPHS[c][0], 0) + GAP * (chars.length - 1);

// What this monitor shows: everything, or on other monitors perhaps only the clock or the day's agenda.
const view = () => (window.__PRIMARY__ === false ? settings.otherScreens : params.get('view') || 'same');
const extras = () => (view() === 'clock' ? 0 : view() === 'agenda' ? 2 : (settings.showCities && settings.cities.length ? 1 : 0) + (settings.showQuote ? 1 : 0));

function newMask(w, h) {
  const c = new OffscreenCanvas(w, h).getContext('2d', { willReadFrequently: true });
  c.fillStyle = c.strokeStyle = '#fff';
  c.lineCap = c.lineJoin = 'round';
  return c;
}

// Each builder returns the drawn mask with its size and the padding around the digits.
function fontMask(lines, maxW, maxH) {
  const [family, weight, tracking] = FONTS[settings.font] || FONTS.refined;
  const probe = newMask(1, 1);
  const size = 1000;
  probe.font = `${weight} ${size}px ${family}`;
  const zero = probe.measureText('0');
  const cap = zero.actualBoundingBoxAscent + zero.actualBoundingBoxDescent;
  // equal cells for the digits, so the clock does not shift as the minutes change
  const cell = Math.max(...[...'0123456789'].map(d => probe.measureText(d).width)) + tracking * size;
  const colon = probe.measureText(':');
  const colonCell = colon.width + size * .07;
  const advance = ch => (ch === ':' ? colonCell : cell);
  const widthOf = chars => [...chars].reduce((w, c) => w + advance(c), 0);
  // a one-digit hour still reserves the width of two, so 9:59 and 10:00 are the same size
  const widest = Math.max(...lines.map(l => widthOf(l.includes(':') ? '00:00' : '00')));
  const gap = cap * .14;
  const height = lines.length * cap + (lines.length - 1) * gap;
  const scale = Math.min(maxW / widest, maxH / height);
  const pad = Math.ceil(cap * scale * .2);
  const w = Math.ceil(widest * scale) + pad * 2, h = Math.ceil(height * scale) + pad * 2;
  const c = newMask(w, h);
  c.font = `${weight} ${size * scale}px ${family}`;
  c.textAlign = 'center';
  lines.forEach((chars, row) => {
    let x = w / 2 - widthOf(chars) * scale / 2;
    const top = pad + row * (cap + gap) * scale;
    for (const ch of chars) {
      let y = top + zero.actualBoundingBoxAscent * scale;
      // lift the colon to sit at the middle of the digits
      if (ch === ':') y = top + (cap / 2 + (colon.actualBoundingBoxAscent - colon.actualBoundingBoxDescent) / 2) * scale;
      c.fillText(ch, x + advance(ch) * scale / 2, y);
      x += advance(ch) * scale;
    }
  });
  return { c, w, h, pad };
}

function roundedMask(lines, maxW, maxH) {
  const unitsW = Math.max(...lines.map(l => lineWidthUnits(l.includes(':') ? '00:00' : '00'))) + STROKE;
  const lineH = 140 + STROKE, lineGap = 26;
  const unitsH = lines.length * lineH + (lines.length - 1) * lineGap;
  const scale = Math.min(maxW / unitsW, maxH / unitsH);
  const pad = Math.ceil(STROKE * scale * 1.4);
  const w = Math.ceil(unitsW * scale) + pad * 2, h = Math.ceil(unitsH * scale) + pad * 2;
  const c = newMask(w, h);
  lines.forEach((chars, row) => {
    let cursor = (unitsW - STROKE - lineWidthUnits(chars)) / 2;
    for (const ch of chars) {
      const [adv, path] = GLYPHS[ch];
      c.setTransform(scale, 0, 0, scale,
        pad + (STROKE / 2 + cursor) * scale, pad + (STROKE / 2 + row * (lineH + lineGap)) * scale);
      c.lineWidth = ch === ':' ? STROKE * 1.12 : STROKE;
      c.stroke(new Path2D(path));
      cursor += adv + GAP;
    }
  });
  return { c, w, h, pad };
}

// Draws the time and returns its place on screen.
function buildClock(lines) {
  const W = canvas.width, H = canvas.height, portrait = lines.length > 1;
  const build = settings.font === 'rounded' ? roundedMask : fontMask;
  const { c, w, h, pad } = build(lines, W * (portrait ? .76 : .80), H * (portrait ? .48 : [.43, .40, .37][extras()]));
  const x = Math.round((W - w) / 2);
  const y = Math.round(H * [.40, .36, .33][extras()] - h / 2);
  const { tex, depth } = distanceTexture(c, w, h);
  return { rect: [x, H - y - h, w, h], bevel: depth * .95, tex, top: y + pad, bottom: y + h - pad };
}

// ---------------------------------------------------------------- text overlay
const dateEl = document.getElementById('date');
const citiesEl = document.getElementById('cities');
const quoteEl = document.getElementById('quote');
const infoEl = document.getElementById('info');

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function cityCard(city, date) {
  const p = clockParts(date, city.tz);
  const card = el('div', 'city');
  const time = el('div', 'time', `${p.hour}:${p.minute}`);
  if (p.dayPeriod) time.append(el('small', '', p.dayPeriod));
  // offset from local time, in minutes
  const wall = tz => new Date(date.toLocaleString('en-US', { timeZone: tz }));
  const here = wall(undefined), there = wall(city.tz);
  const mins = Math.round((there - here) / 60000);
  const days = Math.round((new Date(there).setHours(0, 0, 0, 0) - new Date(here).setHours(0, 0, 0, 0)) / 86400000);
  const day = days > 0 ? 'Tomorrow' : days < 0 ? 'Yesterday' : 'Today';
  const a = Math.abs(mins), hrs = Math.floor(a / 60), rem = a % 60;
  const diff = mins === 0 ? 'same time' : `${mins > 0 ? '+' : '−'}${hrs}${rem ? ':' + String(rem).padStart(2, '0') : ''} h`;
  card.append(el('div', 'name', city.name), time, el('div', 'diff', `${day}, ${diff}`));
  return card;
}

let lastKey = '';
function updateText() {
  const date = now();
  const p = clockParts(date);
  const portrait = canvas.height > canvas.width;
  const lines = portrait ? [p.hour.padStart(2, '0'), p.minute] : [`${p.hour}:${p.minute}`];
  const key = lines.join('|') + date.toDateString();

  const [text, author] = quoteFor(date);
  quoteEl.replaceChildren(...(settings.showQuote ? [el('div', 'text', `“${text}”`), ...(author ? [el('div', 'author', author)] : [])] : []));

  const symbol = document.getElementById('weather')?.textContent || '';
  const weatherSpan = el('span', '', symbol);
  weatherSpan.id = 'weather';
  dateEl.replaceChildren(date.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric' }), weatherSpan);
  citiesEl.replaceChildren(...(settings.showCities ? settings.cities.map(c => cityCard(c, date)) : []));

  document.body.classList.toggle('clock-only', view() === 'clock');
  document.body.classList.toggle('windows-bar', !settings.glassDock);
  document.body.classList.toggle('agenda', view() === 'agenda');
  if (!clock || key !== lastKey) {
    lastKey = key;
    const next = buildClock(lines);
    const previous = clock;
    if (previous) gl.deleteTexture(previous.oldTex);
    // cross-fade only when the box did not move, otherwise swap at once
    const fade = previous && previous.rect.join() === next.rect.join() && !paused;
    if (previous && !fade) gl.deleteTexture(previous.tex);
    next.oldTex = fade ? previous.tex : distanceTextureCopy(next);
    next.changedAt = fade ? performance.now() : -1e9;
    clock = next;
  }
  const dpr = devicePixelRatio;
  dateEl.style.fontSize = `${Math.min(innerHeight * .036, innerWidth * .058)}px`;
  infoEl.style.top = `${clock.bottom / dpr + Math.min(innerHeight * .028, innerWidth * .04)}px`;
  dirty = true;
  reportOrb();
}

// The orb is drawn by the shader over an empty element that reserves its place. This also tells the app
// where it is, since the wallpaper itself never receives the mouse.
const orb = document.getElementById('pulse');
let orbAt = [0, 0, 0], glow = 0, spin = 0, spunAt = 0, sceneClock = 0, calm = 0;
let orbState = 'idle', envelope = null, envelopeStep = 70, envelopeAt = 0, micLevel = 0, level = 0;
const moods = [0, 0, 0];
window.setOrbState = (state, values, step) => {
  orbState = state; envelope = values || null; envelopeStep = step || 70; envelopeAt = performance.now();
  micLevel = 0; dirty = true;
};
window.setLevel = v => { micLevel = v / 100; };
function moveOrb(dt) {
  const want = [orbState === 'listening', orbState === 'thinking', orbState === 'speaking'];
  want.forEach((on, i) => { moods[i] = paused ? +on : moods[i] + (on - moods[i]) * .18; });
  // between two loudness samples, so the orb swells rather than steps
  const at = (performance.now() - envelopeAt) / envelopeStep, i = Math.floor(at);
  const spoken = envelope ? ((envelope[i] || 0) * (1 - (at - i)) + (envelope[i + 1] || 0) * (at - i)) / 100 : 0;
  const target = orbState === 'speaking' ? spoken : orbState === 'listening' ? micLevel : 0;
  level += (target - level) * (target > level ? .3 : .12);   // quick to swell, slow to settle
  if (!paused) spin += dt * (1 + 3.5 * moods[1] + 1.2 * moods[2]);
}
const lit = () => (orb.classList.contains('hover') || orb.classList.contains('active') ? 1 : 0);
function reportOrb() {
  requestAnimationFrame(() => {
    const r = orb.getBoundingClientRect(), dpr = devicePixelRatio;
    const [x, y, radius] = [(r.left + r.width / 2) * dpr, (r.top + r.height / 2) * dpr, r.width / 2 * dpr];
    orbAt = [x, canvas.height - y, radius];
    dirty = true;
    window.ipc?.postMessage(JSON.stringify({ type: 'orb', x: Math.round(x), y: Math.round(y), r: Math.round(radius) }));
  });
}
// An empty stand-in for "previous digits" when there is nothing to fade from.
function distanceTextureCopy() {
  const t = makeTexture(gl.LINEAR);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, 1, 1, 0, gl.RGBA, gl.FLOAT, new Float32Array([-1e4, 0, 0, 0]));
  return t;
}

// ------------------------------------------------------------------ rendering
let current = null, incoming = null, fadeStart = 0, paused = false;

function wantedScene(time) {
  if (settings.background === 'cycle') {
    const slot = Math.floor(Date.now() / (Math.max(1, settings.cycleMinutes) * 60000));
    return ORDER[slot % ORDER.length];
  }
  return SCENES[settings.background] ? settings.background : 'mountains';
}

// ---- the user's own pictures
let photoCount = 0, photoStamp = 0, photoNow = null, photoNext = null, photoFade = 0, photoKey = '';
window.setPhotos = (count, stamp) => { photoCount = count; photoStamp = stamp; photoKey = ''; dirty = true; loadPhoto(); };

async function loadPhoto() {
  if (settings.background !== 'photos' && !params.has('photo')) return;
  if (!photoCount) { photoNow = photoNext = null; dirty = true; return; }
  const slot = Math.floor(Date.now() / (Math.max(1, settings.cycleMinutes) * 60000)) % photoCount;
  const key = `${photoStamp}:${slot}`;
  if (key === photoKey) return;
  photoKey = key;
  try {
    const blob = await (await fetch(params.get('photo') || `photo/${slot}?v=${photoStamp}`)).blob();
    let image = await createImageBitmap(blob);
    const scale = Math.min(1, 2560 / Math.max(image.width, image.height));
    if (scale < 1) image = await createImageBitmap(image, { resizeWidth: Math.round(image.width * scale), resizeQuality: 'high' });
    if (key !== photoKey) return;
    const tex = makeTexture(gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
    gl.generateMipmap(gl.TEXTURE_2D);
    if (photoNext) { if (photoNow) gl.deleteTexture(photoNow.tex); photoNow = photoNext; }
    photoNext = { tex, size: [image.width, image.height] };
    photoFade = performance.now();
    dirty = true;
  } catch { }                                  // a picture that cannot be read is skipped
}

function bindPhotos(p) {
  let mix = photoNext ? Math.min(1, (performance.now() - photoFade) / 1500) : 0;
  if (photoNext && (mix >= 1 || paused)) {
    if (photoNow) gl.deleteTexture(photoNow.tex);
    photoNow = photoNext; photoNext = null; mix = 0;
  }
  const a = photoNow || photoNext, b = photoNext || a;
  for (const [unit, photo, sampler, size] of [[3, a, 'uPhotoA', 'uSizeA'], [4, b, 'uPhotoB', 'uSizeB']]) {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, photo ? photo.tex : null);
    gl.uniform1i(p.u(sampler), unit);
    gl.uniform2f(p.u(size), ...(photo ? photo.size : [0, 0]));
  }
  gl.uniform1f(p.u('uPhotoMix'), photoNow ? mix : 1);
  gl.activeTexture(gl.TEXTURE0);
}

let sky = null, skySecond = -1;
function currentSky() {
  const date = now(), second = Math.floor(date.getTime() / 1000);
  if (!sky || second !== skySecond) { skySecond = second; sky = skyState(date, skyLocation(settings.location)); }
  return sky;
}

function drawScene(name, t, alpha) {
  const p = sceneProgram(name);
  gl.useProgram(p);
  gl.uniform2f(p.u('uRes'), ...sceneSize);
  gl.uniform1f(p.u('uTime'), t);
  gl.uniform1f(p.u('uLive'), settings.followSun ? 1 : 0);
  let wx = name === 'space' || typeof weatherAmounts !== 'function' ? [0, 0, 0] : weatherAmounts();
  if (name === 'photos') { wx = [0, wx[1], wx[2]]; bindPhotos(p); }        // never grey out someone's picture
  gl.uniform3f(p.u('uWeather'), ...wx);
  gl.uniform1f(p.u('uCalm'), calm);
  if (settings.followSun) {
    const s = currentSky();
    gl.uniform3f(p.u('uSun'), s.sun.x, s.sun.y, s.sun.alt);
    gl.uniform3f(p.u('uMoon'), s.moon.x, s.moon.y, s.moon.alt);
    gl.uniform2f(p.u('uPhase'), s.lit, s.waxing);
  }
  if (alpha < 1) { gl.enable(gl.BLEND); gl.blendColor(0, 0, 0, alpha); gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA); }
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  gl.disable(gl.BLEND);
}

function render(ms) {
  const dt = Math.min(.1, Math.max(0, (ms - spunAt) / 1000));
  spunAt = ms;
  const focusing = typeof focusOn === 'function' && focusOn();
  calm = paused ? +focusing : calm + (focusing - calm) * .06;
  moveOrb(dt);
  if (!paused) sceneClock = (sceneClock + dt * (1 - .75 * calm)) % 3600;
  const t = params.has('time') ? Number(params.get('time')) : sceneClock;
  const wanted = wantedScene();
  if (!current) current = wanted;
  if (wanted !== current && wanted !== incoming) { incoming = wanted; fadeStart = ms; }
  let alpha = incoming ? Math.min(1, (ms - fadeStart) / 1500) : 0;
  if (incoming && (paused || alpha >= 1)) { current = incoming; incoming = null; alpha = 0; }

  gl.bindFramebuffer(gl.FRAMEBUFFER, sceneFbo);
  gl.viewport(0, 0, ...sceneSize);
  drawScene(current, t, 1);
  if (incoming) drawScene(incoming, t, alpha);
  gl.activeTexture(gl.TEXTURE0);
  gl.bindTexture(gl.TEXTURE_2D, sceneTex);
  gl.generateMipmap(gl.TEXTURE_2D);

  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.useProgram(glassProgram);
  gl.uniform1i(glassProgram.u('uScene'), 0);
  gl.uniform1i(glassProgram.u('uOld'), 1);
  gl.uniform1i(glassProgram.u('uNew'), 2);
  gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, clock.oldTex);
  gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, clock.tex);
  gl.activeTexture(gl.TEXTURE0);
  gl.uniform2f(glassProgram.u('uRes'), canvas.width, canvas.height);
  gl.uniform4f(glassProgram.u('uRect'), ...clock.rect);
  gl.uniform1f(glassProgram.u('uBevel'), clock.bevel);
  gl.uniform1f(glassProgram.u('uMix'), Math.min(1, Math.max(0, (ms - clock.changedAt) / 600)));
  glow = paused ? lit() : glow + (lit() - glow) * .25;
  gl.uniform3f(glassProgram.u('uOrb'), orbAt[0], orbAt[1], orbAt[2] * (1 + .1 * glow + .14 * level * moods[2] + .06 * level * moods[0]));
  gl.uniform3f(glassProgram.u('uMood'), ...moods);
  gl.uniform1f(glassProgram.u('uLevel'), level);
  const tint = typeof artTint === 'function' ? artTint() : null;
  gl.uniform4f(glassProgram.u('uTint'), ...(tint ? [...tint.map(v => v / 255), .65] : [0, 0, 0, 0]));
  gl.uniform1f(glassProgram.u('uGlow'), Math.max(glow, .8 * Math.max(...moods)));
  gl.uniform1f(glassProgram.u('uRing'), typeof timerLeft === 'function' ? timerLeft() : 0);
  gl.uniform1f(glassProgram.u('uSpin'), params.has('time') ? Number(params.get('time')) : spin);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
}

let lastFrame = 0;
function frame(ms) {
  requestAnimationFrame(frame);
  if (ms - lastFrame < 32) return;           // about 30 frames per second
  if (paused && !dirty) return;
  lastFrame = ms;
  dirty = false;
  render(ms);
}

window.applySettings = s => {
  settings = { ...DEFAULTS, ...s };
  sky = null;
  if (clock) {   // rebuild from scratch: the font or layout may have changed
    gl.deleteTexture(clock.tex); gl.deleteTexture(clock.oldTex); clock = null;
  }
  lastKey = '';
  updateText();
  widgetsChanged();
  photoKey = '';
  loadPhoto();
};
window.setPaused = p => { if (p !== paused) { paused = p; dirty = true; document.body.classList.toggle('still', p); } };
window.setHover = on => { orb.classList.toggle('hover', on); dirty = true; };
window.setActive = on => { orb.classList.toggle('active', on); dirty = true; };

function start() {
  glassProgram = program(GLASS);
  resize();
  addEventListener('resize', resize);
  requestAnimationFrame(frame);
  let minute = now().getMinutes();
  setInterval(() => {
    const m = now().getMinutes();
    if (m !== minute) { minute = m; updateText(); }
    if (paused && wantedScene() !== current) dirty = true;
    loadPhoto();
  }, 500);
}

canvas.addEventListener('webglcontextlost', e => e.preventDefault());
canvas.addEventListener('webglcontextrestored', () => location.reload());
try { start(); } catch (e) { document.body.textContent = e.message; document.body.style.color = '#fff'; }
