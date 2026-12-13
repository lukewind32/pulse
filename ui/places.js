// Cities used to work out where the sun and moon are: [time zone, latitude, longitude].
const SKY_PLACES = {
  'Tokyo': ['Asia/Tokyo', 35.68, 139.69], 'Osaka': ['Asia/Tokyo', 34.69, 135.50], 'Sapporo': ['Asia/Tokyo', 43.06, 141.35], 'Okinawa': ['Asia/Tokyo', 26.21, 127.68],
  'Seoul': ['Asia/Seoul', 37.57, 126.98], 'Beijing': ['Asia/Shanghai', 39.90, 116.41], 'Shanghai': ['Asia/Shanghai', 31.23, 121.47], 'Hong Kong': ['Asia/Hong_Kong', 22.32, 114.17],
  'Taipei': ['Asia/Taipei', 25.03, 121.57], 'Manila': ['Asia/Manila', 14.60, 120.98], 'Bangkok': ['Asia/Bangkok', 13.76, 100.50], 'Singapore': ['Asia/Singapore', 1.35, 103.82],
  'Jakarta': ['Asia/Jakarta', -6.21, 106.85], 'Delhi': ['Asia/Kolkata', 28.61, 77.21], 'Mumbai': ['Asia/Kolkata', 19.08, 72.88], 'Dubai': ['Asia/Dubai', 25.20, 55.27],
  'Istanbul': ['Europe/Istanbul', 41.01, 28.98], 'Moscow': ['Europe/Moscow', 55.76, 37.62], 'Cairo': ['Africa/Cairo', 30.04, 31.24], 'Nairobi': ['Africa/Nairobi', -1.29, 36.82],
  'Johannesburg': ['Africa/Johannesburg', -26.20, 28.05], 'Athens': ['Europe/Athens', 37.98, 23.73], 'Rome': ['Europe/Rome', 41.90, 12.50], 'Berlin': ['Europe/Berlin', 52.52, 13.41],
  'Paris': ['Europe/Paris', 48.86, 2.35], 'Madrid': ['Europe/Madrid', 40.42, -3.70], 'London': ['Europe/London', 51.51, -0.13], 'Dublin': ['Europe/Dublin', 53.35, -6.26],
  'Reykjavik': ['Atlantic/Reykjavik', 64.15, -21.94], 'Sao Paulo': ['America/Sao_Paulo', -23.55, -46.63], 'Buenos Aires': ['America/Argentina/Buenos_Aires', -34.60, -58.38],
  'New York': ['America/New_York', 40.71, -74.01], 'Washington DC': ['America/New_York', 38.91, -77.04], 'Miami': ['America/New_York', 25.76, -80.19], 'Atlanta': ['America/New_York', 33.75, -84.39],
  'Toronto': ['America/Toronto', 43.65, -79.38], 'Chicago': ['America/Chicago', 41.88, -87.63], 'Dallas': ['America/Chicago', 32.78, -96.80], 'Denver': ['America/Denver', 39.74, -104.99],
  'Phoenix': ['America/Phoenix', 33.45, -112.07], 'Los Angeles': ['America/Los_Angeles', 34.05, -118.24], 'San Francisco': ['America/Los_Angeles', 37.77, -122.42],
  'Seattle': ['America/Los_Angeles', 47.61, -122.33], 'Anchorage': ['America/Anchorage', 61.22, -149.90], 'Honolulu': ['Pacific/Honolulu', 21.31, -157.86],
  'Mexico City': ['America/Mexico_City', 19.43, -99.13], 'Guam': ['Pacific/Guam', 13.44, 144.79], 'Sydney': ['Australia/Sydney', -33.87, 151.21],
  'Melbourne': ['Australia/Melbourne', -37.81, 144.96], 'Perth': ['Australia/Perth', -31.95, 115.86], 'Auckland': ['Pacific/Auckland', -36.85, 174.76],
};

// The chosen city, or else one in the PC's own time zone.
function skyLocation(chosen) {
  const pick = name => ({ name, lat: SKY_PLACES[name][1], lon: SKY_PLACES[name][2] });
  if (chosen && SKY_PLACES[chosen]) return pick(chosen);
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const name = Object.keys(SKY_PLACES).find(n => SKY_PLACES[n][0] === tz);
  if (name) return pick(name);
  return { name: 'your time zone', lat: 40, lon: -new Date().getTimezoneOffset() / 4 };
}
