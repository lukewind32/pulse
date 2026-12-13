// Reads an iCalendar (.ics) feed, including repeating events, and lists what happens in a time range.
'use strict';

// Outlook names some zones the Windows way.
const WINDOWS_ZONES = {
  'Tokyo Standard Time': 'Asia/Tokyo', 'Korea Standard Time': 'Asia/Seoul', 'China Standard Time': 'Asia/Shanghai',
  'Singapore Standard Time': 'Asia/Singapore', 'India Standard Time': 'Asia/Kolkata', 'Arabian Standard Time': 'Asia/Dubai',
  'GMT Standard Time': 'Europe/London', 'W. Europe Standard Time': 'Europe/Berlin', 'Romance Standard Time': 'Europe/Paris',
  'Central Europe Standard Time': 'Europe/Budapest', 'Eastern Standard Time': 'America/New_York',
  'Central Standard Time': 'America/Chicago', 'Mountain Standard Time': 'America/Denver',
  'US Mountain Standard Time': 'America/Phoenix', 'Pacific Standard Time': 'America/Los_Angeles',
  'Alaskan Standard Time': 'America/Anchorage', 'Hawaiian Standard Time': 'Pacific/Honolulu',
  'AUS Eastern Standard Time': 'Australia/Sydney', 'New Zealand Standard Time': 'Pacific/Auckland', 'UTC': 'UTC',
};
const DAYS = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];

const zoneFormats = {};
// Turns a wall-clock time in a zone (undefined: this PC's) into milliseconds since 1970.
function toEpoch([y, mo, d, h, mi], zone) {
  if (!zone) return new Date(y, mo - 1, d, h, mi).getTime();
  let format = zoneFormats[zone];
  if (!format) {
    try {
      format = zoneFormats[zone] = new Intl.DateTimeFormat('en-US', { timeZone: zone, hourCycle: 'h23',
        year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' });
    } catch { return toEpoch([y, mo, d, h, mi]); }
  }
  const wanted = Date.UTC(y, mo - 1, d, h, mi);
  let guess = wanted;
  for (let i = 0; i < 2; i++) {
    const p = {};
    for (const part of format.formatToParts(guess)) p[part.type] = Number(part.value);
    guess += wanted - Date.UTC(p.year, p.month - 1, p.day, p.hour, p.minute);
  }
  return guess;
}

function parseTime(value, params) {
  const m = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)\d\d(Z?))?$/.exec(value.trim());
  if (!m) return null;
  const allDay = m[4] === undefined;
  const wall = [+m[1], +m[2], +m[3], allDay ? 0 : +m[4], allDay ? 0 : +m[5]];
  const named = (/TZID="?([^";:]+)/.exec(params) || [])[1];
  const zone = m[6] ? 'UTC' : allDay ? undefined : WINDOWS_ZONES[named] || named;
  return { wall, zone, allDay, ms: toEpoch(wall, zone) };
}

function parseICS(text) {
  const events = [];
  let event = null, depth = 0;
  for (const line of text.replace(/\r?\n[ \t]/g, '').split(/\r?\n/)) {
    if (line === 'BEGIN:VEVENT') { event = { except: [] }; depth = 0; continue; }
    if (!event) continue;
    if (line === 'END:VEVENT') { if (event.start) events.push(event); event = null; continue; }
    if (line.startsWith('BEGIN:')) { depth++; continue; }         // alarms inside an event
    if (line.startsWith('END:')) { depth--; continue; }
    const colon = line.search(/:(?=(?:[^"]*"[^"]*")*[^"]*$)/);     // the first colon outside quotes
    if (depth || colon < 0) continue;
    const [name, ...rest] = line.slice(0, colon).split(';');
    const params = rest.join(';'), value = line.slice(colon + 1);
    if (name === 'DTSTART') event.start = parseTime(value, params);
    else if (name === 'DTEND') event.end = parseTime(value, params);
    else if (name === 'SUMMARY') event.title = value.replace(/\\n/gi, ' ').replace(/\\([,;\\])/g, '$1');
    else if (name === 'UID') event.uid = value;
    else if (name === 'RRULE') event.rule = Object.fromEntries(value.split(';').map(p => p.split('=')));
    else if (name === 'STATUS') event.cancelled = value === 'CANCELLED';
    else if (name === 'RECURRENCE-ID') event.replaces = parseTime(value, params);
    else if (name === 'EXDATE') for (const v of value.split(',')) { const t = parseTime(v, params); if (t) event.except.push(t.ms); }
  }
  return events;
}

// Does the rule fall on calendar day `day` (a UTC-midnight number), given the first one was on `first`?
function onDay(rule, day, first) {
  const d = new Date(day), f = new Date(first), every = Number(rule.INTERVAL || 1);
  const list = key => (rule[key] ? rule[key].split(',') : null);
  if (list('BYMONTH') && !list('BYMONTH').map(Number).includes(d.getUTCMonth() + 1)) return false;
  const length = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 0)).getUTCDate();
  const byDay = list('BYDAY'), byDate = list('BYMONTHDAY');
  const dateMatches = date => byDate.map(Number).some(n => (n > 0 ? n : length + n + 1) === date);
  const weekdayMatches = (date, weekday) => byDay.some(entry => {
    const n = parseInt(entry, 10);
    if (entry.slice(-2) !== DAYS[weekday]) return false;
    if (!n) return true;
    return n > 0 ? Math.ceil(date / 7) === n : Math.ceil((length - date + 1) / 7) === -n;
  });

  switch (rule.FREQ) {
    case 'DAILY':
      return Math.round((day - first) / 864e5) % every === 0 && (!byDay || weekdayMatches(d.getUTCDate(), d.getUTCDay()));
    case 'WEEKLY': {
      const start = DAYS.indexOf(rule.WKST || 'MO');
      const week = x => Math.floor((x / 864e5 - (new Date(x).getUTCDay() - start + 7) % 7) / 7);
      return (week(day) - week(first)) % every === 0 &&
        (byDay ? byDay.some(e => e.slice(-2) === DAYS[d.getUTCDay()]) : d.getUTCDay() === f.getUTCDay());
    }
    case 'MONTHLY':
    case 'YEARLY': {
      const months = (d.getUTCFullYear() - f.getUTCFullYear()) * 12 + d.getUTCMonth() - f.getUTCMonth();
      if (rule.FREQ === 'YEARLY') {
        if ((d.getUTCFullYear() - f.getUTCFullYear()) % every) return false;
        if (!list('BYMONTH') && d.getUTCMonth() !== f.getUTCMonth()) return false;
      } else if (months % every) return false;
      const fits = date => {
        const weekday = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), date)).getUTCDay();
        if (byDay) return weekdayMatches(date, weekday) && (!byDate || dateMatches(date));
        return byDate ? dateMatches(date) : date === f.getUTCDate();
      };
      if (!fits(d.getUTCDate())) return false;
      if (!rule.BYSETPOS) return true;
      const all = Array.from({ length }, (_, i) => i + 1).filter(fits);   // e.g. "last weekday of the month"
      return list('BYSETPOS').map(Number).some(n => all.at(n > 0 ? n - 1 : n) === d.getUTCDate());
    }
    default: return day === first;
  }
}

function occurrences(event, from, to) {
  const length = event.end ? event.end.ms - event.start.ms : event.start.allDay ? 864e5 : 0;
  const make = ms => ({ title: event.title || '(untitled)', start: ms, end: ms + length, allDay: event.start.allDay });
  const overlaps = e => e.start < to && Math.max(e.end, e.start + 1) > from;
  if (!event.rule) return [make(event.start.ms)].filter(overlaps);

  const [y, mo, d, h, mi] = event.start.wall;
  const first = Date.UTC(y, mo - 1, d);
  const until = event.rule.UNTIL ? parseTime(event.rule.UNTIL, '') : null;
  const last = until ? until.ms + (until.allDay ? 864e5 - 1 : 0) : Infinity;
  let left = Number(event.rule.COUNT || Infinity);
  const found = [];
  // Without a COUNT there is no need to walk through the years before the range.
  let day = left === Infinity ? Math.max(first, Math.floor((from - length) / 864e5 - 2) * 864e5) : first;
  for (let steps = 0; day <= to + 864e5 && left > 0 && steps < 20000; day += 864e5, steps++) {
    if (!onDay(event.rule, day, first)) continue;
    const date = new Date(day);
    const ms = toEpoch([date.getUTCFullYear(), date.getUTCMonth() + 1, date.getUTCDate(), h, mi], event.start.zone);
    if (ms > last) break;
    left--;
    if (!event.except.includes(ms) && overlaps(make(ms))) found.push(make(ms));
  }
  return found;
}

// Events overlapping [from, to), soonest first.
function eventsBetween(events, from, to) {
  // An edited instance of a repeating event replaces the one the rule would produce.
  const moved = new Set(events.filter(e => e.replaces).map(e => `${e.uid} ${e.replaces.ms}`));
  return events
    .flatMap(e => (e.cancelled ? [] : occurrences(e, from, to).filter(o => e.replaces || !moved.has(`${e.uid} ${o.start}`))))
    .sort((a, b) => a.start - b.start);
}
