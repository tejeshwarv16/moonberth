// The live map. MapLibre draws OpenFreeMap's streets; Hometurf's file adds every named place in India up close.
const BASE = 'https://tiles.openfreemap.org/styles/positron', PLACES = '/maps/india-details.pmtiles';
let ready;
const script = src => new Promise((ok, no) => document.head.append(Object.assign(document.createElement('script'), { src, onload: ok, onerror: no })));
const load = () => ready ??= (async () => {
  document.head.append(Object.assign(document.createElement('link'), { rel: 'stylesheet', href: '/lib/maplibre-gl-5.24.1.css' }));
  await script('/lib/maplibre-gl-5.24.1.js');
  await script('/lib/pmtiles-4.5.0.js');
  maplibregl.addProtocol('pmtiles', new pmtiles.Protocol().tile);
})();
// text only: agencies choose their own names
const el = (tag, cls, text) => Object.assign(document.createElement(tag), { className: cls, textContent: text ?? '' });

export async function open(box, pick) {
  await load();
  if (!box.isConnected) return null;
  const map = new maplibregl.Map({ container: box, style: BASE, center: [78.4, 16], zoom: 4.8, attributionControl: false });
  map.addControl(new maplibregl.AttributionControl({ compact: true }), 'bottom-right');
  map.addControl(new maplibregl.NavigationControl({ showCompass: false }), 'top-right');
  const me = { map, pick, buses: new Map(), stops: [], raf: 0 };
  me.drawn = new Promise(ok => map.on('load', () => {
    const under = map.getStyle().layers.find(l => l.type === 'symbol')?.id; // the road goes below the town names
    map.addSource('road', { type: 'geojson', data: { type: 'FeatureCollection', features: [] } });
    map.addLayer({ id: 'road-edge', type: 'line', source: 'road', layout: { 'line-cap': 'round', 'line-join': 'round' }, paint: { 'line-color': '#fff', 'line-width': 8 } }, under);
    map.addLayer({ id: 'road', type: 'line', source: 'road', layout: { 'line-cap': 'round', 'line-join': 'round' }, paint: { 'line-color': '#2b4d97', 'line-width': 4.5 } }, under);
    map.addSource('india', { type: 'vector', url: `pmtiles://${location.origin}${PLACES}` });
    map.addLayer({ id: 'places', type: 'circle', source: 'india', 'source-layer': 'places', minzoom: 14, paint: { 'circle-radius': 3, 'circle-color': '#6b7a99', 'circle-stroke-width': 1, 'circle-stroke-color': '#fff' } });
    map.addLayer({ id: 'place-names', type: 'symbol', source: 'india', 'source-layer': 'places', minzoom: 15,
      layout: { 'text-field': ['get', 'name'], 'text-font': ['Noto Sans Regular'], 'text-size': 11, 'text-offset': [0, .8], 'text-anchor': 'top', 'text-optional': true },
      paint: { 'text-color': '#33405c', 'text-halo-color': '#fff', 'text-halo-width': 1.2 } });
    ok();
  }));
  map.on('error', e => { if (e.sourceId !== 'india') console.warn('map:', e.error?.message); });
  new ResizeObserver(() => map.resize()).observe(box);
  return me;
}
export function close(me) { cancelAnimationFrame(me.raf); me.map.remove(); }

// buses: [{ id, name, lat, lng, colour, old }]. Markers glide to their new place instead of jumping.
export function buses(me, json) {
  const list = JSON.parse(json), seen = new Set(), t0 = performance.now();
  me.map.getContainer().classList.toggle('crowded', list.length > 25);
  for (const b of list) {
    seen.add(b.id);
    let m = me.buses.get(b.id);
    if (!m) {
      const pin = el('button', 'bus-pin');
      pin.type = 'button';
      pin.append(el('i', ''), el('span', '', b.name));
      pin.addEventListener('click', e => { e.stopPropagation(); me.pick(b.id); });
      m = { pin, at: [b.lng, b.lat], mark: new maplibregl.Marker({ element: pin, anchor: 'bottom' }).setLngLat([b.lng, b.lat]).addTo(me.map) };
      me.buses.set(b.id, m);
    }
    m.pin.style.setProperty('--dot', b.colour);
    m.pin.classList.toggle('old', b.old);
    m.pin.setAttribute('aria-label', `Bus ${b.name}`);
    m.from = m.at; m.to = [b.lng, b.lat];
  }
  for (const [id, m] of me.buses) if (!seen.has(id)) { m.mark.remove(); me.buses.delete(id); }
  cancelAnimationFrame(me.raf);
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const step = now => {
    const k = still ? 1 : Math.min(1, (now - t0) / 4500);
    for (const m of me.buses.values()) m.mark.setLngLat(m.at = [m.from[0] + (m.to[0] - m.from[0]) * k, m.from[1] + (m.to[1] - m.from[1]) * k]);
    if (k < 1) me.raf = requestAnimationFrame(step);
  };
  me.raf = requestAnimationFrame(step);
}
// the road and its stops; an empty line clears them
export async function road(me, json, colour) {
  await me.drawn;
  const { line, stops } = JSON.parse(json);
  me.map.getSource('road').setData({ type: 'Feature', properties: {}, geometry: { type: 'LineString', coordinates: line } });
  me.map.setPaintProperty('road', 'line-color', colour);
  me.stops.forEach(s => s.remove());
  me.stops = stops.map(s => new maplibregl.Marker({ element: Object.assign(el('span', 'stop-pin' + (s.mine ? ' mine' : ''), s.mine ? s.name : ''), { title: s.name }) }).setLngLat([s.lng, s.lat]).addTo(me.map));
}
export function fit(me, json) {
  const pts = JSON.parse(json);
  if (!pts.length) return;
  if (pts.length === 1) return void me.map.easeTo({ center: pts[0], zoom: 11 });
  me.map.fitBounds(pts.reduce((b, p) => b.extend(p), new maplibregl.LngLatBounds(pts[0], pts[0])), { padding: { top: 90, bottom: 50, left: 60, right: 60 }, maxZoom: 13, duration: 700 });
}

// The driver's phone: hand over a position every few seconds, and keep the screen awake so it goes on doing so.
export function watch(got, failed) {
  let last = 0, lock;
  const wake = async () => { try { if (document.visibilityState === 'visible') lock = await navigator.wakeLock?.request('screen'); } catch { /* the battery is low; sharing still works while the page is open */ } };
  wake();
  document.addEventListener('visibilitychange', wake);
  const id = navigator.geolocation?.watchPosition(p => {
    if (Date.now() - last < 5000) return;
    last = Date.now();
    got(p.coords.latitude, p.coords.longitude, p.coords.speed == null ? -1 : p.coords.speed * 3.6);
  }, e => failed(e.code === 1 ? 'Allow location for this site, so travellers can follow the bus.' : "Can't find this phone's position yet."), { enableHighAccuracy: true, maximumAge: 5000 });
  if (id === undefined) failed("This browser can't share its location.");
  return () => { if (id !== undefined) navigator.geolocation.clearWatch(id); document.removeEventListener('visibilitychange', wake); lock?.release(); };
}
