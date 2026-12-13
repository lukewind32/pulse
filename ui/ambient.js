// Quiet sound to match the scene, made on the spot (no recordings): waves, wind, a few birds, a low drone,
// and rain when it is raining. Only the main screen plays. The app calls setQuiet() while other audio
// plays, Pulse's box is open or a game is running.
'use strict';

let sound = null, hushed = false;
window.setQuiet = on => { hushed = on; mixAmbient(); };

function noise(context, brown) {
  const buffer = context.createBuffer(1, context.sampleRate * 8, context.sampleRate), data = buffer.getChannelData(0);
  let last = 0;
  for (let i = 0; i < data.length; i++) {
    const white = Math.random() * 2 - 1;
    last = brown ? (last + .02 * white) / 1.02 : white;
    data[i] = brown ? last * 3.5 : white * .5;
  }
  // fade the join, so the loop cannot be heard
  const edge = context.sampleRate / 4;
  for (let i = 0; i < edge; i++) { data[i] *= i / edge; data[data.length - 1 - i] *= i / edge; }
  const source = context.createBufferSource();
  source.buffer = buffer; source.loop = true;
  source.start(0, Math.random() * 7);
  return source;
}

// noise -> filter -> loudness, optionally swelling slowly
function layer(context, out, { brown, type, frequency, q = .7, level, swell = 0, depth = 0, sweep = 0 }) {
  const filter = context.createBiquadFilter(), gain = context.createGain();
  filter.type = type; filter.frequency.value = frequency; filter.Q.value = q; gain.gain.value = level;
  noise(context, brown).connect(filter).connect(gain).connect(out);
  if (swell) {
    const wave = context.createOscillator(), amount = context.createGain();
    wave.frequency.value = swell; amount.gain.value = level * depth;
    wave.connect(amount).connect(gain.gain); wave.start();
    if (sweep) { const to = context.createGain(); to.gain.value = sweep; wave.connect(to).connect(filter.frequency); }
  }
  return gain;
}

function drone(context, out, pitches, level) {
  for (const [i, pitch] of pitches.entries()) {
    const tone = context.createOscillator(), gain = context.createGain(), wave = context.createOscillator(), amount = context.createGain();
    tone.frequency.value = pitch; gain.gain.value = level;
    wave.frequency.value = .05 + i * .017; amount.gain.value = level * .7;
    wave.connect(amount).connect(gain.gain);
    tone.connect(gain).connect(out);
    tone.start(); wave.start();
  }
}

const VOICES = {
  ocean(c, out) {
    layer(c, out, { brown: true, type: 'lowpass', frequency: 520, level: .5, swell: .11, depth: .85, sweep: 260 });
    layer(c, out, { brown: false, type: 'bandpass', frequency: 1800, q: .5, level: .035, swell: .11, depth: 1, sweep: 700 });
  },
  mountains(c, out) {
    layer(c, out, { brown: true, type: 'bandpass', frequency: 420, q: .9, level: .42, swell: .07, depth: .6, sweep: 140 });
    out.birds = true;
  },
  desert(c, out) {
    layer(c, out, { brown: false, type: 'bandpass', frequency: 620, q: 2.2, level: .09, swell: .06, depth: .8, sweep: 260 });
    layer(c, out, { brown: true, type: 'lowpass', frequency: 260, level: .35 });
  },
  aurora(c, out) {
    drone(c, out, [220, 277.2, 329.6, 415.3], .022);
    layer(c, out, { brown: true, type: 'lowpass', frequency: 340, level: .25, swell: .05, depth: .5 });
  },
  space(c, out) {
    drone(c, out, [55, 82.4, 110.3, 164.8], .06);
    layer(c, out, { brown: true, type: 'lowpass', frequency: 150, level: .3 });
  },
};
VOICES.photos = VOICES.mountains;

function chirp() {
  if (!sound?.voice?.birds || hushed || Math.random() > .35) return;
  const c = sound.context, start = c.currentTime + Math.random(), pitch = 2600 + Math.random() * 1800;
  for (let i = 0; i < 2 + Math.floor(Math.random() * 3); i++) {
    const tone = c.createOscillator(), gain = c.createGain(), at = start + i * .13;
    tone.frequency.setValueAtTime(pitch, at);
    tone.frequency.exponentialRampToValueAtTime(pitch * (1.15 + Math.random() * .25), at + .07);
    gain.gain.setValueAtTime(.0001, at);
    gain.gain.exponentialRampToValueAtTime(.014, at + .015);
    gain.gain.exponentialRampToValueAtTime(.0001, at + .09);
    tone.connect(gain).connect(sound.voice);
    tone.start(at); tone.stop(at + .1);
  }
}

function mixAmbient() {
  const wanted = settings.ambient && window.__PRIMARY__ !== false;
  if (!wanted) {
    if (sound) { sound.context.close(); sound = null; }
    return;
  }
  if (!sound) {
    const context = new AudioContext(), master = context.createGain(), rain = context.createGain();
    master.gain.value = 0; rain.gain.value = 0;
    master.connect(context.destination); rain.connect(master);
    layer(context, rain, { brown: false, type: 'highpass', frequency: 900, level: .16 });
    sound = { context, master, rain, voice: null, scene: '' };
  }
  const { context, master, rain } = sound, at = context.currentTime;
  const scene = incoming || current || 'mountains';
  if (scene !== sound.scene) {                                  // cross-fade to the new scene's sound
    const old = sound.voice, voice = context.createGain();
    voice.gain.value = 0;
    voice.gain.setTargetAtTime(1, at, .8);
    voice.connect(master);
    (VOICES[scene] || VOICES.mountains)(context, voice);
    if (old) { old.gain.setTargetAtTime(0, at, .8); setTimeout(() => old.disconnect(), 4000); }
    sound.voice = voice; sound.scene = scene;
  }
  const wet = typeof weatherAmounts === 'function' && scene !== 'space' ? weatherAmounts()[1] : 0;
  rain.gain.setTargetAtTime(wet, at, 1);
  const volume = Math.max(0, Math.min(100, settings.ambientVolume)) / 100;
  master.gain.setTargetAtTime(hushed ? 0 : volume * volume * 1.4, at, hushed ? .25 : 1.2);
}

setInterval(() => { mixAmbient(); chirp(); }, 1500);
