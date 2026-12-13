// The live extras: weather beside the date, and in the corner the next calendar event, the next timer
// and what is playing. Uses `settings`, `params`, `dirty` and friends from wallpaper.js.
'use strict';

const sideEl = document.getElementById('side');
const eventEl = document.getElementById('event');
const timerEl = document.getElementById('timer');
const mediaEl = document.getElementById('media');

// ---------------------------------------------------------------- weather (Open-Meteo, free, no key)
let weather = null, weatherAsked = 0, weatherPlace = '';

// WMO weather codes: words, symbol, and how much cloud, rain and snow to draw.
function describeWeather(code, isDay) {
  if (code === 0) return ['Clear', isDay ? '☀' : '☾', 0, 0, 0];
  if (code <= 2) return ['Partly cloudy', isDay ? '⛅' : '☁', .35, 0, 0];
  if (code === 3) return ['Overcast', '☁', .85, 0, 0];
  if (code <= 48) return ['Fog', '🌫', .9, 0, 0];
  if (code <= 57) return ['Drizzle', '🌦', .7, .35, 0];
  if (code <= 67) return ['Rain', '🌧', .85, code >= 65 ? 1 : .7, 0];
  if (code <= 77) return ['Snow', '❄', .75, 0, code >= 75 ? 1 : .7];
  if (code <= 82) return ['Showers', '🌦', .75, code === 82 ? 1 : .6, 0];
  if (code <= 86) return ['Snow showers', '🌨', .75, 0, .7];
  return ['Thunderstorm', '⛈', 1, 1, 0];
}

const fahrenheit = () => settings.tempUnit === 'f' || (settings.tempUnit === 'auto' && /-(US|LR|MM)$/i.test(navigator.language));

async function refreshWeather() {
  const demo = params.get('wx');                        // preview: ?wx=0, 61, 75 …
  if (demo !== null) { weather = { code: Number(demo), isDay: true, temp: 12, high: 15, low: 7, rainChance: 40 }; showWeather(); return; }
  if (!settings.weather) { weather = null; showWeather(); return; }
  const place = skyLocation(settings.location);
  const key = `${place.lat},${place.lon},${fahrenheit()}`;
  if (key === weatherPlace && Date.now() - weatherAsked < (weather ? 20 : 2) * 60000) return;
  if (key !== weatherPlace) { weather = null; showWeather(); }
  weatherPlace = key; weatherAsked = Date.now();
  try {
    const url = `https://api.open-meteo.com/v1/forecast?latitude=${place.lat}&longitude=${place.lon}` +
      '&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max' +
      `&forecast_days=1&timezone=auto${fahrenheit() ? '&temperature_unit=fahrenheit' : ''}`;
    const data = await (await fetch(url, { signal: AbortSignal.timeout(15000) })).json();
    if (key !== weatherPlace) return;
    weather = { code: data.current.weather_code, isDay: !!data.current.is_day, temp: Math.round(data.current.temperature_2m),
      high: Math.round(data.daily.temperature_2m_max[0]), low: Math.round(data.daily.temperature_2m_min[0]),
      rainChance: data.daily.precipitation_probability_max[0], place: place.name, at: Date.now() };
  } catch { if (weather && Date.now() - weather.at > 3 * 3600000) weather = null; }
  showWeather();
}

function showWeather() {
  const el = document.getElementById('weather');
  if (el) el.textContent = weather ? `${describeWeather(weather.code, weather.isDay)[1]} ${weather.temp}°` : '';
  dirty = true;
  reportContext();
}

// Cloud, rain and snow for the background shader.
function weatherAmounts() {
  if (!weather) return [0, 0, 0];
  const [, , cloud, rain, snow] = describeWeather(weather.code, weather.isDay);
  return [cloud, rain, snow];
}

// ---------------------------------------------------------------- calendar
let calendarEvents = [], calendarBroken = false;

window.setCalendar = text => {
  calendarBroken = text === null;
  if (text !== null) calendarEvents = parseICS(text);
  showEvent();
  reportContext();
};

const clockText = ms => new Date(ms).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit', hourCycle: settings.hour24 ? 'h23' : 'h12' });
const midnight = offset => { const d = now(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() + offset); return d.getTime(); };

function showEvent() {
  const time = now().getTime();
  if (view() === 'agenda') {
    const today = eventsBetween(calendarEvents, time, midnight(1)).slice(0, 7);
    eventEl.hidden = false;
    eventEl.replaceChildren(el('div', 'small', '📅 Today'), ...(today.length
      ? today.map(e => el('div', 'title', `${e.allDay ? 'All day' : clockText(e.start)}  ${e.title}`))
      : [el('div', 'title', calendarBroken ? 'The calendar link is not working.' : settings.calendarUrl ? 'Nothing else today.' : 'Add your calendar link in settings.')]));
    reportButtons();
    return;
  }
  const next = eventsBetween(calendarEvents, time, midnight(8)).find(e => !e.allDay && e.end > time);
  eventEl.hidden = !next && !calendarBroken;
  if (calendarBroken) eventEl.replaceChildren(el('div', 'small', 'The calendar link is not working.'));
  else if (next) {
    const day = next.start < midnight(1) ? '' : next.start < midnight(2) ? 'Tomorrow ' :
      new Date(next.start).toLocaleDateString('en-US', { weekday: 'short' }) + ' ';
    const soon = next.start <= time ? 'Now' : next.start - time < 3600000 ? `In ${Math.ceil((next.start - time) / 60000)} min` : day + clockText(next.start);
    eventEl.replaceChildren(el('div', 'small', `📅 ${soon}`), el('div', 'title', next.title));
  }
  reportButtons();
}

// ---------------------------------------------------------------- timers and reminders
let reminders = [];
window.setReminders = list => { reminders = list; showTimer(); reportContext(); };

function showTimer() {
  const next = reminders.find(r => r.focus && r.at * 1000 > Date.now()) || reminders.find(r => r.at * 1000 > Date.now());
  const wasHidden = timerEl.hidden;
  timerEl.hidden = !next;
  if (next) {
    const left = Math.ceil(next.at - Date.now() / 1000), h = Math.floor(left / 3600), m = Math.floor(left / 60) % 60;
    const count = left >= 86400 ? `${Math.round(left / 86400)} days` :
      (h ? `${h}:${String(m).padStart(2, '0')}` : `${m}`) + `:${String(left % 60).padStart(2, '0')}`;
    timerEl.replaceChildren(el('div', 'small', `${next.focus ? '🎯' : '⏱'} ${count}${reminders.length > 1 ? `  (+${reminders.length - 1} more)` : ''}`), el('div', 'title', next.text));
  }
  const focusing = focusOn();
  if (focusing !== document.body.classList.contains('focus')) { document.body.classList.toggle('focus', focusing); dirty = true; }
  if (wasHidden !== timerEl.hidden) reportButtons();
}
const focusOn = () => reminders.some(r => r.focus && r.at * 1000 > Date.now());

// The ring around the orb empties as the next timer under an hour runs down.
function timerLeft() {
  const next = reminders.find(r => r.focus && r.at * 1000 > Date.now()) || reminders.find(r => r.at * 1000 > Date.now());
  if (!next || (!next.focus && next.at - next.set > 3600)) return 0;
  return Math.max(0, Math.min(1, (next.at - Date.now() / 1000) / (next.at - next.set)));
}

// ---------------------------------------------------------------- to-do list
const todoEl = document.getElementById('todos');
let todos = [];
window.setTodos = list => { todos = list; showTodos(); };
const todoTitle = el('div', 'small'), todoRows = new Map();      // item id -> its row on screen

function todoRow(item) {
  const row = el('div', 'row'), tick = el('i');
  tick.dataset.action = `todo-${item.id}`;
  row.append(tick, el('span', '', item.text));
  return row;
}

// A ticked item is struck through, then fades and closes up before it goes.
function finishTodo(id, row) {
  todoRows.delete(id);
  delete row.firstChild.dataset.action;
  row.classList.add('done');
  setTimeout(() => { row.style.height = `${row.offsetHeight}px`; row.offsetHeight; row.classList.add('gone'); }, 900);
  setTimeout(() => { row.remove(); showTodos(); }, 1600);
}

function showTodos() {
  const shown = todos.slice(0, 5);
  for (const [id, row] of todoRows) {
    if (!todos.some(t => t.id === id)) finishTodo(id, row);
  }
  if (!todoTitle.isConnected) todoEl.prepend(todoTitle);
  for (const item of shown) {
    if (todoRows.has(item.id)) continue;
    const row = todoRow(item);
    todoRows.set(item.id, row);
    todoEl.append(row);
  }
  todoTitle.textContent = `To-do${todos.length > 5 ? `  (${todos.length - 5} more)` : ''}`;
  todoEl.hidden = !todoEl.querySelector('.row');
  reportButtons();
}

// ---------------------------------------------------------------- countdowns
const countdownEl = document.getElementById('countdown');
let countdowns = [];
window.setCountdowns = list => { countdowns = list; showCountdowns(); reportContext(); };

// Whole days from today; a yearly date rolls on to next year once it has passed.
function daysUntil(c) {
  const [y, m, d] = c.date.split('-').map(Number), today = now();
  today.setHours(0, 0, 0, 0);
  let then = new Date(y, m - 1, d);
  if (c.yearly && then < today) {
    then = new Date(today.getFullYear(), m - 1, d);
    if (then < today) then = new Date(today.getFullYear() + 1, m - 1, d);
  }
  return Math.round((then - today) / 86400000);
}

function showCountdowns() {
  const next = countdowns.map(c => [c, daysUntil(c)]).filter(x => x[1] >= 0).sort((a, b) => a[1] - b[1]).slice(0, 3);
  countdownEl.hidden = !next.length;
  countdownEl.replaceChildren(el('div', 'small', '⏳ Counting down'), ...next.map(([c, days]) => {
    const row = el('div', 'row');
    row.append(el('span', '', c.name), el('b', '', days === 0 ? 'Today!' : days === 1 ? 'Tomorrow' : `${days} days`));
    return row;
  }));
  reportButtons();
}

// ---------------------------------------------------------------- system monitor
const statsEl = document.getElementById('stats');
let stats = null;
window.setStats = s => { stats = s; showStats(); };

function ring(label) {
  const box = el('div', 'ring');
  box.innerHTML = '<svg viewBox="0 0 40 40"><circle cx="20" cy="20" r="17"/><circle cx="20" cy="20" r="17" stroke-dasharray="106.8"/></svg><b></b>';
  box.append(label);
  statsEl.append(box);
  return box;
}
const rings = [['cpu', ring('CPU')], ['memory', ring('MEMORY')], ['gpu', ring('GPU')]];

function showStats() {
  statsEl.hidden = !settings.stats || !stats;
  if (statsEl.hidden) return;
  for (const [key, box] of rings) {
    const value = stats[key];
    box.hidden = value === null || value === undefined;
    if (box.hidden) continue;
    const arc = box.querySelectorAll('circle')[1];
    arc.style.strokeDashoffset = 106.8 * (1 - value / 100);
    arc.style.stroke = value >= 90 ? '#ff8a7a' : value >= 70 ? '#ffd479' : '#fff';
    box.querySelector('b').textContent = `${value}%`;
  }
}

// ---------------------------------------------------------------- now playing
let media = null, tint = null, artShown = '';
const artEl = document.getElementById('art');
window.setMedia = m => { media = m; showMedia(); };
const artTint = () => (media && settings.showMedia ? tint : null);

// The cover's most colourful colour: an average that favours saturated, mid-bright pixels.
artEl.onload = () => {
  const c = new OffscreenCanvas(24, 24).getContext('2d', { willReadFrequently: true });
  c.drawImage(artEl, 0, 0, 24, 24);
  const data = c.getImageData(0, 0, 24, 24).data, sum = [0, 0, 0];
  let total = 0;
  for (let i = 0; i < data.length; i += 4) {
    const rgb = [data[i], data[i + 1], data[i + 2]], high = Math.max(...rgb), low = Math.min(...rgb);
    const weight = ((high - low) / 255) ** 2 * (high / 255) + .002;
    rgb.forEach((v, k) => { sum[k] += v * weight; });
    total += weight;
  }
  const average = sum.map(v => v / total), lift = 235 / Math.max(90, ...average);
  tint = average.map(v => Math.min(255, Math.round(v * lift)));
  mediaEl.style.setProperty('--tint', tint.join(','));
  dirty = true;
};

function showMedia() {
  const show = !!media && settings.showMedia;
  mediaEl.hidden = !show;
  if (show) {
    document.getElementById('song').textContent = media.title;
    document.getElementById('artist').textContent = media.artist;
    if ((media.art || '') !== artShown) {
      artShown = media.art || '';
      if (artShown) artEl.src = artShown;
      else { artEl.removeAttribute('src'); tint = null; mediaEl.style.removeProperty('--tint'); }
    }
    document.querySelector('[data-action="play_pause"]').classList.toggle('playing', media.playing);
  }
  reportButtons();
}

// The wallpaper never receives the mouse, so the app needs to know where the buttons are.
function reportButtons() {
  requestAnimationFrame(() => {
    const dpr = devicePixelRatio;
    const list = [...document.querySelectorAll('[data-action]')].filter(b => b.offsetParent).map(b => {
      const r = b.getBoundingClientRect();
      return { id: b.dataset.action, x: Math.round((r.left + r.width / 2) * dpr), y: Math.round((r.top + r.height / 2) * dpr), r: Math.round(r.width / 2 * dpr) };
    });
    window.ipc?.postMessage(JSON.stringify({ type: 'buttons', list }));
  });
}
window.setOver = id => { for (const b of document.querySelectorAll('[data-action]')) b.classList.toggle('over', b.dataset.action === id); };

// ---------------------------------------------------------------- what Pulse should know
let lastContext = null;
function reportContext() {
  const lines = [];
  if (weather) {
    lines.push(`Weather in ${weather.place || 'the chosen city'}: ${describeWeather(weather.code, weather.isDay)[0]}, ${weather.temp}°${fahrenheit() ? 'F' : 'C'} ` +
      `now, high ${weather.high}°, low ${weather.low}°, ${weather.rainChance}% chance of rain or snow today.`);
  }
  if (settings.calendarUrl) {
    const today = eventsBetween(calendarEvents, now().getTime(), midnight(2)).slice(0, 12)
      .map(e => `${e.start >= midnight(1) ? 'tomorrow ' : ''}${e.allDay ? 'all day' : clockText(e.start)}: ${e.title.slice(0, 80)}`);
    lines.push(calendarBroken ? 'The calendar could not be read.' : `Calendar for today and tomorrow: ${today.join('; ') || 'nothing left'}.`);
  }
  const coming = countdowns.map(c => [c.name, daysUntil(c)]).filter(x => x[1] >= 0).slice(0, 8);
  if (coming.length) lines.push(`Countdowns: ${coming.map(([name, days]) => `${name} in ${days} days`).join('; ')}.`);
  const text = lines.join(' ');
  if (text !== lastContext) { lastContext = text; window.ipc?.postMessage(JSON.stringify({ type: 'context', text })); }
}

// The icons themselves are hidden and shown by the app; this is only the tab on the main screen.
const iconTab = document.getElementById('iconTab');
window.setRevealed = on => iconTab.classList.toggle('open', on);

function widgetsChanged() { iconTab.hidden = !settings.hideIcons || window.__PRIMARY__ === false; refreshWeather(); showEvent(); showTimer(); showTodos(); showCountdowns(); showStats(); showMedia(); reportContext(); }

setInterval(() => { showTimer(); if (reminders.length) dirty = true; }, 1000);
setInterval(() => { showEvent(); showCountdowns(); refreshWeather(); reportContext(); }, 30000);
if (params.has('demo')) {                               // preview the corner cards
  setTimeout(() => {
    const c = document.createElement('canvas'); c.width = c.height = 64;
    const x = c.getContext('2d'), g = x.createLinearGradient(0, 0, 64, 64);
    g.addColorStop(0, '#ff9a3c'); g.addColorStop(1, '#d6246e'); x.fillStyle = g; x.fillRect(0, 0, 64, 64);
    setMedia({ title: 'Clair de Lune', artist: 'Claude Debussy', playing: true, art: c.toDataURL() });
    setTodos([{ id: 1, text: 'Do the laundry' }, { id: 2, text: 'Email the landlord about the heater' }]);
    if (params.has('mood')) setOrbState(params.get('mood'), Array(400).fill(75), 70), setLevel(70);
    setReminders([{ id: 1, text: 'Check the oven', focus: params.has('focus'), at: Date.now() / 1000 + 754, set: Date.now() / 1000 - 300 }]);
    setCountdowns([{ id: 1, name: 'Christmas', date: '2026-12-25', yearly: true }]);
    setStats({ cpu: 23, memory: 74, gpu: 8 });
    setCalendar(`BEGIN:VEVENT\nDTSTART:${new Date(Date.now() + 1800000).toISOString().replace(/[-:]|\.\d+/g, '')}\nSUMMARY:Design review\nEND:VEVENT`);
  });
}
widgetsChanged();
