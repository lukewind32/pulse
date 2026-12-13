// Low-precision sun and moon positions (within about a degree, plenty for a wallpaper).
const RAD = Math.PI / 180, TILT = 23.4397 * RAD;

function equatorial(lon, lat) {
  return {
    ra: Math.atan2(Math.sin(lon) * Math.cos(TILT) - Math.tan(lat) * Math.sin(TILT), Math.cos(lon)),
    dec: Math.asin(Math.sin(lat) * Math.cos(TILT) + Math.cos(lat) * Math.sin(TILT) * Math.sin(lon)),
  };
}

function skyState(date, place) {
  const d = date.getTime() / 86400000 - 10957.5;                    // days since J2000
  const sm = RAD * (357.5291 + .98560028 * d);
  const sunLon = sm + RAD * (1.9148 * Math.sin(sm) + .02 * Math.sin(2 * sm) + .0003 * Math.sin(3 * sm)) + RAD * 102.9372 + Math.PI;
  const sun = equatorial(sunLon, 0);
  const mm = RAD * (134.963 + 13.064993 * d);
  const moon = equatorial(RAD * (218.316 + 13.176396 * d) + RAD * 6.289 * Math.sin(mm),
    RAD * 5.128 * Math.sin(RAD * (93.272 + 13.22935 * d)));

  const lat = place.lat * RAD, sidereal = RAD * (280.16 + 360.9856235 * d + place.lon);
  // x: -1 at rising, 0 at its highest, +1 at setting.  y: height relative to the highest it gets today.
  const locate = body => {
    let h = (sidereal - body.ra) % (2 * Math.PI);
    if (h > Math.PI) h -= 2 * Math.PI;
    if (h < -Math.PI) h += 2 * Math.PI;
    const alt = Math.asin(Math.sin(lat) * Math.sin(body.dec) + Math.cos(lat) * Math.cos(body.dec) * Math.cos(h));
    const halfDay = Math.acos(Math.max(-1, Math.min(1, -Math.tan(lat) * Math.tan(body.dec))));
    const top = Math.max(20 * RAD, Math.PI / 2 - Math.abs(lat - body.dec));
    return {
      x: Math.max(-1.15, Math.min(1.15, h / Math.max(halfDay, .5))),
      y: Math.max(-.6, Math.min(1, alt / top)),
      alt: alt / RAD,
    };
  };
  const between = Math.acos(Math.max(-1, Math.min(1,
    Math.sin(sun.dec) * Math.sin(moon.dec) + Math.cos(sun.dec) * Math.cos(moon.dec) * Math.cos(sun.ra - moon.ra))));
  return {
    sun: locate(sun),
    moon: locate(moon),
    lit: (1 - Math.cos(between)) / 2,                               // 0 new, 1 full
    waxing: Math.sin(moon.ra - sun.ra) > 0 ? 1 : -1,
  };
}
