/* ==========================================================================
   Mauve Shared UI Runtime — Notebook Theme, Hand-Drawn Brand Mark & Doodles
   ========================================================================== */
(function (global) {
  "use strict";

  const ICONS = {
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M2 12h2m16 0h2M4.93 19.07l1.41-1.41m11.32-11.32 1.41-1.41"/>',
    moon: '<path d="M21 12.79A9 9 0 1 1 11.21 3a7 7 0 0 0 9.79 9.79z"/>',
    copy: '<rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>',
    check: '<path d="M20 6 9 17l-5-5"/>',
    play: '<polygon points="6 3 20 12 6 21 6 3"/>',
    stop: '<rect x="5" y="5" width="14" height="14" rx="1.5"/>',
    refresh: '<path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><path d="M21 3v5h-5"/>',
    pause: '<rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>',
    search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
    download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>',
    upload: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/>',
    sliders: '<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="2" y1="14" x2="6" y2="14"/><line x1="10" y1="8" x2="14" y2="8"/><line x1="18" y1="16" x2="22" y2="16"/>',
    phone: '<rect x="5" y="2" width="14" height="20" rx="2"/><line x1="12" y1="18" x2="12.01" y2="18"/>',
    monitor: '<rect x="2" y="3" width="20" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/>',
    help: '<circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><line x1="12" y1="17" x2="12.01" y2="17"/>',
    map: '<polygon points="3 6 9 3 15 6 21 3 21 18 15 21 9 18 3 21 3 6"/><line x1="9" y1="3" x2="9" y2="18"/><line x1="15" y1="6" x2="15" y2="21"/>',
    pin: '<path d="M20 10c0 6-8 12-8 12s-8-6-8-12a8 8 0 0 1 16 0Z"/><circle cx="12" cy="10" r="3"/>',
    crosshair: '<circle cx="12" cy="12" r="10"/><line x1="22" y1="12" x2="18" y2="12"/><line x1="6" y1="12" x2="2" y2="12"/><line x1="12" y1="6" x2="12" y2="2"/><line x1="12" y1="22" x2="12" y2="18"/>',
    box: '<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/><path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>',
    layers: '<polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/>',
    folder: '<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>',
    globe: '<circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>',
    link: '<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>',
    save: '<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/>',
    up: '<polyline points="18 15 12 9 6 15"/>',
    x: '<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>',
    plus: '<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>',
    minus: '<line x1="5" y1="12" x2="19" y2="12"/>',
    shuffle: '<polyline points="16 3 21 3 21 8"/><line x1="4" y1="20" x2="21" y2="3"/><polyline points="21 16 21 21 16 21"/><line x1="15" y1="15" x2="21" y2="21"/><line x1="4" y1="4" x2="9" y2="9"/>',
    settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>',
    compass: '<circle cx="12" cy="12" r="10"/><polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76"/>',
    archive: '<polyline points="21 8 21 21 3 21 3 8"/><rect x="1" y="3" width="22" height="5"/><line x1="10" y1="12" x2="14" y2="12"/>',
    terminal: '<polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/>',
    shield: '<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/>',
    trash: '<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/>',
    flame: '<path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"/>',
    cpu: '<rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M9 1v3m6-3v3M9 20v3m6-3v3M20 9h3m-3 6h3M1 9h3m-3 6h3"/>',
    file: '<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/>',
    camera: '<path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/>',
    share: '<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" y1="13.51" x2="15.42" y2="17.49"/><line x1="15.41" y1="6.51" x2="8.59" y2="10.49"/>',
    heart: '<path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>',
    package: '<path d="M16.5 9.4 7.55 4.24"/><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.27 6.96 12 12.01 20.73 6.96"/><line x1="12" y1="22.08" x2="12" y2="12"/>',
    zap: '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>',
    sparkles: '<path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3L12 3Z"/>',
    eye: '<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/>',
    arrowLeft: '<line x1="19" y1="12" x2="5" y2="12"/><polyline points="12 19 5 12 12 5"/>',
    arrowRight: '<line x1="5" y1="12" x2="19" y2="12"/><polyline points="12 5 19 12 12 19"/>',
    clock: '<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>',
    users: '<path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M23 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>',
    message: '<path d="M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8v.5z"/>',
  };

  /* Hand-drawn inline SVG margin doodles (adapt automatically via CSS vars) */
  let brandMarkUid = 0;
  function mauveBrandMarkInner(uid) {
    const idMoon = `mMoon_${uid}`;
    const idSlopeL = `mSlopeL_${uid}`;
    const idSlopeR = `mSlopeR_${uid}`;
    return (
      `<defs>`
      + `<radialGradient id="${idMoon}" cx="50%" cy="46%" r="54%">`
      + `<stop offset="0%" stop-color="#281d29"/>`
      + `<stop offset="68%" stop-color="#332334"/>`
      + `<stop offset="100%" stop-color="#4b324c"/>`
      + `</radialGradient>`
      + `<linearGradient id="${idSlopeL}" x1="0.35" y1="0.05" x2="0.45" y2="0.98">`
      + `<stop offset="0%" stop-color="#8b4d78"/>`
      + `<stop offset="35%" stop-color="#613355"/>`
      + `<stop offset="72%" stop-color="#2a1b2a" stop-opacity="0.72"/>`
      + `<stop offset="100%" stop-color="#19161d" stop-opacity="0"/>`
      + `</linearGradient>`
      + `<linearGradient id="${idSlopeR}" x1="0.55" y1="0.05" x2="0.48" y2="0.98">`
      + `<stop offset="0%" stop-color="#965682"/>`
      + `<stop offset="38%" stop-color="#68375b"/>`
      + `<stop offset="74%" stop-color="#2a1b2a" stop-opacity="0.72"/>`
      + `<stop offset="100%" stop-color="#19161d" stop-opacity="0"/>`
      + `</linearGradient>`
      + `</defs>`
      + `<rect width="64" height="64" fill="#19161d"/>`
      + `<circle cx="32" cy="28.2" r="20.2" fill="url(#${idMoon})" stroke="#d294be" stroke-width="1.8"/>`
      + `<path d="M5.6 56.2 C15.2 51.0 20.3 40.8 22.8 25.4 C23.1 24.4 23.7 24.4 24.2 25.2 C27.2 30.0 30.2 35.6 33.7 40.3 C36.6 38.7 39.2 36.2 41.3 33.5 C41.9 32.8 42.5 32.9 42.8 33.8 C46.0 42.6 50.5 49.6 57.8 54.0 L64 64 L0 64 Z" fill="#19161d"/>`
      + `<path d="M9.6 53.6 C16.4 48.8 20.6 40.0 22.9 26.2 L24.0 26.2 C27.0 31.0 30.0 36.2 33.7 40.7 C33.2 44.2 31.6 46.2 28.8 47.0 C24.4 48.2 20.8 52.8 14.8 55.6 Z" fill="url(#${idSlopeL})"/>`
      + `<path d="M33.7 40.7 C36.7 39.0 39.3 36.4 41.4 33.9 L42.5 34.3 C45.7 42.8 49.8 49.0 55.2 52.8 L51.4 53.8 C46.6 50.6 43.2 46.8 39.6 45.2 C36.8 44.0 34.8 42.8 33.7 40.7 Z" fill="url(#${idSlopeR})"/>`
      + `<path d="M20.6 37.8 C21.8 33.6 22.4 29.4 22.8 25.4 C23.1 24.4 23.7 24.4 24.2 25.2 C26.0 28.1 27.6 30.9 29.4 33.7 C28.4 34.6 27.6 33.2 26.7 34.8 C25.7 36.6 24.7 37.5 23.8 35.8 C22.9 34.2 21.8 35.2 20.6 37.8 Z" fill="#f4e8d1"/>`
      + `<path d="M36.8 38.2 C38.5 36.8 40.0 35.2 41.3 33.5 C41.9 32.8 42.5 32.9 42.8 33.8 C43.6 35.8 44.4 37.8 45.4 39.8 C44.4 38.6 43.4 37.7 42.4 38.9 C41.4 40.0 40.5 39.4 39.6 38.3 C38.8 37.3 37.9 38.6 36.8 38.2 Z" fill="#f4e8d1"/>`
      + `<path d="M5.6 56.2 C14.9 51.0 19.9 40.8 22.4 25.2 C22.8 24.0 23.8 23.9 24.6 24.9 C27.6 29.7 30.4 35.1 33.8 39.6 C36.4 38.0 38.9 35.7 40.9 33.1 C41.7 32.2 42.7 32.4 43.2 33.5 C46.4 42.3 50.8 49.3 57.8 54.0 C57.9 54.1 57.8 54.3 57.6 54.2 C50.1 50.0 45.2 43.0 42.0 34.4 C41.9 34.1 41.7 34.1 41.5 34.4 C39.5 37.1 36.8 39.6 34.0 41.1 C33.6 41.3 33.2 41.2 32.9 40.8 C29.5 36.3 26.6 30.8 23.8 26.2 C23.6 25.9 23.5 26.0 23.4 26.3 C21.0 41.8 15.8 52.0 5.8 56.4 C5.6 56.5 5.4 56.3 5.6 56.2 Z" fill="#f4e8d1"/>`
    );
  }

  const DOODLES = {
    bee:
      '<ellipse cx="22" cy="18" rx="6" ry="4" transform="rotate(-20 22 18)" fill="var(--cyan-soft)" stroke="var(--fg)" stroke-width="1.9"/>'
      + '<ellipse cx="29" cy="18" rx="5" ry="3.5" transform="rotate(20 29 18)" fill="var(--cyan-soft)" stroke="var(--fg)" stroke-width="1.9"/>'
      + '<rect x="13" y="21" width="22" height="14" rx="5" fill="var(--amber-soft)" stroke="var(--fg)" stroke-width="2.1"/>'
      + '<path d="M23 21 V35 M29 21 V35" stroke="var(--fg)" stroke-width="2"/>'
      + '<circle cx="17.5" cy="27" r="1.4" fill="var(--fg)"/>'
      + '<path d="M37 15 H41 L37 19 H41" stroke="var(--accent-fg)" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>',
    torch:
      '<path d="M22 24 L26 24 L25 41 L23 41 Z" fill="var(--amber-soft)" stroke="var(--fg)" stroke-width="2" stroke-linejoin="round"/>'
      + '<path d="M24 23 C19 20 19 14 24 9 C27 13 30 17 27 22" fill="var(--amber-soft)" stroke="var(--amber)" stroke-width="2" stroke-linecap="round"/>'
      + '<path d="M16 14 L14 12 M33 13 L35 11" stroke="var(--amber)" stroke-width="1.8" stroke-linecap="round"/>',
    compass:
      '<circle cx="24" cy="24" r="15" stroke="var(--fg)" stroke-width="1.8" stroke-dasharray="3 3"/>'
      + '<path d="M24 10 L27.5 24 L24 38 L20.5 24 Z" fill="var(--accent-soft)" stroke="var(--accent-fg)" stroke-width="1.8" stroke-linejoin="round"/>'
      + '<path d="M10 24 L24 20.5 L38 24 L24 27.5 Z" stroke="var(--fg)" stroke-width="1.6" stroke-linejoin="round"/>',
    pickaxe:
      '<path d="M14 36 L32 18" stroke="var(--amber)" stroke-width="2.6" stroke-linecap="round"/>'
      + '<path d="M19 12 C27 12 34 17 37 28 C33 23 28 19 19 12 Z" fill="var(--accent-soft)" stroke="var(--fg)" stroke-width="2" stroke-linejoin="round"/>',
    chest:
      '<rect x="10" y="16" width="28" height="21" rx="3" fill="var(--amber-soft)" stroke="var(--fg)" stroke-width="2"/>'
      + '<path d="M10 24 H38" stroke="var(--fg)" stroke-width="2"/>'
      + '<rect x="21.5" y="21.5" width="5" height="6" rx="1" fill="var(--surface)" stroke="var(--fg)" stroke-width="1.8"/>'
      + '<path d="M38 11 L40 9 M41 15 L43 14" stroke="var(--accent-fg)" stroke-width="1.7" stroke-linecap="round"/>',
    moon:
      '<path d="M29 12 C21 13 15 19 15 27 C15 34 21 39 29 38 C23 36 21 29 22 23 C23 18 25 14 29 12 Z" fill="var(--accent-soft)" stroke="var(--accent-fg)" stroke-width="2" stroke-linejoin="round"/>'
      + '<path d="M33 17 L33 21 M31 19 L35 19" stroke="var(--amber)" stroke-width="1.8" stroke-linecap="round"/>',
    arrow:
      '<path d="M3 14 Q14 7 27 12 M22 7 L28 12 L22 17" stroke="var(--accent-fg)" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
  };

  function iconSvg(name, cls) {
    const d = ICONS[name] || "";
    return `<svg class="ico ${cls || ""}" viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
  }

  function doodleSvg(name, cls) {
    if (name === "mauveMark" || name === "sproutCube") {
      const d = mauveBrandMarkInner(++brandMarkUid);
      return `<svg class="doodle ${cls || "doodle-sm"}" viewBox="0 0 64 64" fill="none" aria-hidden="true">${d}</svg>`;
    }
    const d = DOODLES[name] || "";
    const vb = name === "arrow" ? "0 0 32 24" : "0 0 48 48";
    return `<svg class="doodle ${cls || "doodle-sm"}" viewBox="${vb}" fill="none" aria-hidden="true">${d}</svg>`;
  }

  function brandMarkSvg(cls) {
    return doodleSvg("mauveMark", cls || "brand-mark brand-bob");
  }

  function escapeHtml(s) {
    return String(s ?? "").replace(/[&<>"']/g, (c) => ({
      "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"
    }[c]));
  }

  function isSafeHttpUrl(raw) {
    const s = String(raw || "").trim();
    if (!/^https?:\/\//i.test(s)) return false;
    try {
      const u = new URL(s);
      return u.protocol === "http:" || u.protocol === "https:";
    } catch (_) {
      return false;
    }
  }

  const THEME_STORAGE_KEY = "mauve_theme_v2";

  function isLightTheme() {
    return document.documentElement.classList.contains("light");
  }

  /* Apply saved/default theme immediately in <head> to eliminate FOUC (defaults to Night Paper dark mode) */
  (function applyInitialThemeSync() {
    let saved = "dark";
    try { saved = localStorage.getItem(THEME_STORAGE_KEY) || "dark"; } catch (_) {}
    if (typeof document !== "undefined" && document.documentElement) {
      document.documentElement.classList.toggle("light", saved === "light");
    }
  })();

  /* Draws the Night Paper Mountain "M" Moon logo crisply onto any brand <canvas> */
  const trackedBrandCanvases = new Set();
  function drawBrandCube(canvasId) {
    const id = canvasId || "brandCubeCanvas";
    const c = document.getElementById(id);
    if (!c) return;
    trackedBrandCanvases.add(id);
    c.classList.remove("pixelated");
    if ((c.width || 0) < 128 || (c.height || 0) < 128) {
      c.width = 128;
      c.height = 128;
    }
    const ctx = c.getContext("2d");
    const w = c.width;
    const h = c.height;
    ctx.clearRect(0, 0, w, h);

    ctx.save();
    ctx.imageSmoothingEnabled = true;
    ctx.scale(w / 64, h / 64);

    /* Deep plum-charcoal Night Paper background */
    ctx.fillStyle = "#19161d";
    ctx.fillRect(0, 0, 64, 64);

    /* Luminous pastel-mauve moon halo */
    const moonGrad = ctx.createRadialGradient(32, 26.6, 2, 32, 28.2, 20.6);
    moonGrad.addColorStop(0, "#281d29");
    moonGrad.addColorStop(0.68, "#332334");
    moonGrad.addColorStop(1, "#4b324c");
    ctx.beginPath();
    ctx.arc(32, 28.2, 20.2, 0, Math.PI * 2);
    ctx.fillStyle = moonGrad;
    ctx.fill();
    ctx.strokeStyle = "#d294be";
    ctx.lineWidth = 1.8;
    ctx.stroke();

    /* Base silhouette occluding lower moon ring seamlessly into Night Paper */
    ctx.fillStyle = "#19161d";
    ctx.fill(new Path2D("M5.6 56.2 C15.2 51.0 20.3 40.8 22.8 25.4 C23.1 24.4 23.7 24.4 24.2 25.2 C27.2 30.0 30.2 35.6 33.7 40.3 C36.6 38.7 39.2 36.2 41.3 33.5 C41.9 32.8 42.5 32.9 42.8 33.8 C46.0 42.6 50.5 49.6 57.8 54.0 L64 64 L0 64 Z"));

    /* Left & right painted plum-mauve slopes fading into Night Paper */
    const slopeL = ctx.createLinearGradient(20, 27, 23, 55);
    slopeL.addColorStop(0, "#8b4d78");
    slopeL.addColorStop(0.35, "#613355");
    slopeL.addColorStop(0.72, "rgba(42, 27, 42, 0.72)");
    slopeL.addColorStop(1, "rgba(25, 22, 29, 0)");
    ctx.fillStyle = slopeL;
    ctx.fill(new Path2D("M9.6 53.6 C16.4 48.8 20.6 40.0 22.9 26.2 L24.0 26.2 C27.0 31.0 30.0 36.2 33.7 40.7 C33.2 44.2 31.6 46.2 28.8 47.0 C24.4 48.2 20.8 52.8 14.8 55.6 Z"));

    const slopeR = ctx.createLinearGradient(45, 34, 43, 54);
    slopeR.addColorStop(0, "#965682");
    slopeR.addColorStop(0.38, "#68375b");
    slopeR.addColorStop(0.74, "rgba(42, 27, 42, 0.72)");
    slopeR.addColorStop(1, "rgba(25, 22, 29, 0)");
    ctx.fillStyle = slopeR;
    ctx.fill(new Path2D("M33.7 40.7 C36.7 39.0 39.3 36.4 41.4 33.9 L42.5 34.3 C45.7 42.8 49.8 49.0 55.2 52.8 L51.4 53.8 C46.6 50.6 43.2 46.8 39.6 45.2 C36.8 44.0 34.8 42.8 33.7 40.7 Z"));

    /* Warm cream snowcaps + sweeping tapered M gel-pen ridge */
    ctx.fillStyle = "#f4e8d1";
    ctx.fill(new Path2D("M20.6 37.8 C21.8 33.6 22.4 29.4 22.8 25.4 C23.1 24.4 23.7 24.4 24.2 25.2 C26.0 28.1 27.6 30.9 29.4 33.7 C28.4 34.6 27.6 33.2 26.7 34.8 C25.7 36.6 24.7 37.5 23.8 35.8 C22.9 34.2 21.8 35.2 20.6 37.8 Z"));
    ctx.fill(new Path2D("M36.8 38.2 C38.5 36.8 40.0 35.2 41.3 33.5 C41.9 32.8 42.5 32.9 42.8 33.8 C43.6 35.8 44.4 37.8 45.4 39.8 C44.4 38.6 43.4 37.7 42.4 38.9 C41.4 40.0 40.5 39.4 39.6 38.3 C38.8 37.3 37.9 38.6 36.8 38.2 Z"));
    ctx.fill(new Path2D("M5.6 56.2 C14.9 51.0 19.9 40.8 22.4 25.2 C22.8 24.0 23.8 23.9 24.6 24.9 C27.6 29.7 30.4 35.1 33.8 39.6 C36.4 38.0 38.9 35.7 40.9 33.1 C41.7 32.2 42.7 32.4 43.2 33.5 C46.4 42.3 50.8 49.3 57.8 54.0 C57.9 54.1 57.8 54.3 57.6 54.2 C50.1 50.0 45.2 43.0 42.0 34.4 C41.9 34.1 41.7 34.1 41.5 34.4 C39.5 37.1 36.8 39.6 34.0 41.1 C33.6 41.3 33.2 41.2 32.9 40.8 C29.5 36.3 26.6 30.8 23.8 26.2 C23.6 25.9 23.5 26.0 23.4 26.3 C21.0 41.8 15.8 52.0 5.8 56.4 C5.6 56.5 5.4 56.3 5.6 56.2 Z"));

    ctx.restore();
  }

  function applyTheme(theme, persist) {
    const isLight = theme === "light";
    document.documentElement.classList.toggle("light", isLight);
    const btn = document.getElementById("themeToggleBtn");
    if (btn) {
      btn.textContent = isLight ? "Night Paper" : "Day Paper";
      btn.setAttribute("aria-label", isLight ? "Switch to Night Paper dark theme" : "Switch to Day Paper light theme");
    }
    if (persist) {
      try { localStorage.setItem(THEME_STORAGE_KEY, isLight ? "light" : "dark"); } catch (_) {}
    }
    trackedBrandCanvases.forEach((id) => drawBrandCube(id));
    try {
      window.dispatchEvent(new CustomEvent("mauve:themechange", { detail: { theme: isLight ? "light" : "dark" } }));
    } catch (_) {}
  }

  function toggleColorTheme() {
    const isLight = !document.documentElement.classList.contains("light");
    applyTheme(isLight ? "light" : "dark", true);
  }

  function initTheme() {
    /* Default to Night Paper ("dark") with warm cream stationery accents */
    let saved = "dark";
    try { saved = localStorage.getItem(THEME_STORAGE_KEY) || "dark"; } catch (_) {}
    applyTheme(saved, false);
  }

  function copyToClipboard(text, onDone, onFail) {
    if (!text) return;
    const finish = () => { if (typeof onDone === "function") onDone(); };
    const fail = () => { if (typeof onFail === "function") onFail(); };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(finish).catch(() => fallbackCopy(text, finish, fail));
    } else {
      fallbackCopy(text, finish, fail);
    }
  }

  function fallbackCopy(text, onDone, onFail) {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.top = "-9999px";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    let ok = false;
    try { ok = Boolean(document.execCommand("copy")); } catch (_) { ok = false; }
    document.body.removeChild(ta);
    if (ok) {
      if (typeof onDone === "function") onDone();
    } else if (typeof onFail === "function") {
      onFail();
    }
  }

  /* ========================================================================
     Shared Unexplored-Chunk Fog of War Renderer (Field Book + Admin Radar)
     Non-repeating 2D Perlin mist + soft clean-room Minecraft Cloud Atlas
     ======================================================================== */
  const CLOUD_ATLAS_CELL = 48; // 4x4 grid of 48x48 blocky voxel cloud formations = 192x192 atlas
  const CLOUD_ATLAS_COLS = 4;
  const cloudAtlasCache = new Map();
  let fogBufferCanvas = null;
  let fogBufferCtx = null;
  let fogPerlinCanvas = null;
  let fogPerlinCtx = null;
  let fogPerlinImgData = null;
  let perlinWin = null; // sliding world-space Perlin cache: { originChX, originChZ, spanChX, spanChZ, chunkPx, dim, isDayPaper }
  let fogMaskGridCanvas = null;
  let fogMaskGridCtx = null;
  let fogMaskImgData = null;
  let fogRawBuf = null;
  let fogTmpBuf = null;
  let fogBlurBuf = null;
  let fogBlurBuf2 = null;
  let lastFogMaskSig = "";
  let lastFogScanKey = "";
  let lastFogGeomKey = "";
  let lastFogAnyExplored = false;
  let lastFogAnyUnexplored = true;
  let lastFogMaskRebuildMs = 0;
  let fogAnimEnabled = null;
  let fogAccumMs = 0;
  let fogLastTickMs = null;

  // Improved 2D Ken Perlin gradient noise (deterministic permutation table, infinite non-repeating fBm)
  const PERLIN_PERM = new Uint8Array(512);
  const PERLIN_GX = new Float32Array([1, -1, 1, -1, 1, -1, 0, 0]);
  const PERLIN_GY = new Float32Array([1, 1, -1, -1, 0, 0, 1, -1]);
  (function initPerlinTable() {
    const p = new Uint8Array(256);
    for (let i = 0; i < 256; i++) p[i] = i;
    let s = 0x5EED1234;
    for (let i = 255; i > 0; i--) {
      s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
      const j = s % (i + 1);
      const t = p[i]; p[i] = p[j]; p[j] = t;
    }
    for (let i = 0; i < 512; i++) PERLIN_PERM[i] = p[i & 255];
  })();

  function perlin2(x, y) {
    const X = Math.floor(x);
    const Y = Math.floor(y);
    const xf = x - X;
    const yf = y - Y;
    const xi = X & 255;
    const yi = Y & 255;
    const u = xf * xf * xf * (xf * (xf * 6 - 15) + 10);
    const v = yf * yf * yf * (yf * (yf * 6 - 15) + 10);

    const p0 = PERLIN_PERM[xi];
    const p1 = PERLIN_PERM[xi + 1];
    const aa = PERLIN_PERM[p0 + yi] & 7;
    const ba = PERLIN_PERM[p1 + yi] & 7;
    const ab = PERLIN_PERM[p0 + yi + 1] & 7;
    const bb = PERLIN_PERM[p1 + yi + 1] & 7;

    const d00 = PERLIN_GX[aa] * xf + PERLIN_GY[aa] * yf;
    const d10 = PERLIN_GX[ba] * (xf - 1) + PERLIN_GY[ba] * yf;
    const d01 = PERLIN_GX[ab] * xf + PERLIN_GY[ab] * (yf - 1);
    const d11 = PERLIN_GX[bb] * (xf - 1) + PERLIN_GY[bb] * (yf - 1);

    const nx0 = d00 + (d10 - d00) * u;
    const nx1 = d01 + (d11 - d01) * u;
    return nx0 + (nx1 - nx0) * v;
  }

  // Non-repeating 2-octave Perlin fBm with incommensurate frequency ratio (fast & infinite)
  function perlinFbm2(x, y) {
    const o1 = perlin2(x, y) * 0.65;
    const o2 = perlin2(x * 2.13 + 31.7, y * 2.13 - 17.3) * 0.35;
    return Math.max(0, Math.min(1, 0.5 + 0.58 * (o1 + o2)));
  }

  // Multi-octave Perlin fBm with incommensurate octave ratios so it never repeats across world space
  function perlinFbm3(x, y) {
    const o1 = perlin2(x, y) * 0.56;
    const o2 = perlin2(x * 2.07 + 31.7, y * 2.07 - 17.3) * 0.30;
    const o3 = perlin2(x * 4.31 - 53.1, y * 4.31 + 41.9) * 0.14;
    return Math.max(0, Math.min(1, 0.5 + 0.55 * (o1 + o2 + o3)));
  }

  function cellHashU32(x, y, seed) {
    let h = (Math.imul(x | 0, 374761393) + Math.imul(y | 0, 668265263) + Math.imul(seed | 0, 1442695041)) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return (h ^ (h >>> 16)) >>> 0;
  }

  function isMobileTouchDevice() {
    if (typeof navigator === "undefined") return false;
    if (/Android|iPhone|iPad|iPod|Mobile/i.test(navigator.userAgent || "")) return true;
    const coarse = typeof window !== "undefined" && window.matchMedia && window.matchMedia("(pointer: coarse)").matches;
    const narrow = typeof window !== "undefined" && window.screen && Math.min(window.screen.width || 9999, window.screen.height || 9999) <= 1024;
    return Boolean((navigator.maxTouchPoints > 1 || coarse) && narrow);
  }

  function isFogAnimated() {
    if (fogAnimEnabled !== null) return fogAnimEnabled;
    let saved = null;
    try { saved = localStorage.getItem("mauve_fog_anim"); } catch (_) {}
    if (saved === "0" || saved === "false") {
      fogAnimEnabled = false;
    } else if (saved === "1" || saved === "true") {
      fogAnimEnabled = true;
    } else {
      const reduced = typeof window !== "undefined" && window.matchMedia
        && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      // Default drifting 60fps fog animation OFF on mobile/phones to keep touch scrolling & battery silky smooth
      fogAnimEnabled = !reduced && !isMobileTouchDevice();
    }
    return fogAnimEnabled;
  }

  function setFogAnimated(enabled) {
    const next = Boolean(enabled);
    const prev = isFogAnimated();
    if (!next) {
      fogLastTickMs = null;
    } else if (!prev) {
      fogLastTickMs = (typeof performance !== "undefined" && performance.now) ? performance.now() : Date.now();
    }
    fogAnimEnabled = next;
    try { localStorage.setItem("mauve_fog_anim", next ? "1" : "0"); } catch (_) {}
    try {
      window.dispatchEvent(new CustomEvent("mauve:foganimchange", { detail: { animated: next } }));
    } catch (_) {}
    return next;
  }

  function toggleFogAnimated() {
    return setFogAnimated(!isFogAnimated());
  }

  function getFogTimeMs(explicitTimeMs) {
    if (explicitTimeMs != null) return explicitTimeMs;
    if (!isFogAnimated()) {
      fogLastTickMs = null;
      return fogAccumMs;
    }
    const now = (typeof performance !== "undefined" && performance.now) ? performance.now() : Date.now();
    if (fogLastTickMs !== null) {
      const dt = Math.max(0, Math.min(100, now - fogLastTickMs));
      fogAccumMs += dt;
    }
    fogLastTickMs = now;
    return fogAccumMs;
  }

  function fogPaletteFor(dim, isDayPaper) {
    if (dim === 1) {
      // Nether: warm volcanic ash & crimson haze with ember-tinted voxel clouds
      return isDayPaper
        ? { lo: [32, 16, 20], mid: [52, 25, 30], hi: [88, 42, 42], cloudTop: [176, 102, 86], cloudSide: [74, 32, 32], cloudRim: [212, 134, 108], minA: 214, maxA: 244, cloudAlpha: 0.38 }
        : { lo: [20, 10, 13], mid: [38, 18, 22], hi: [76, 33, 33], cloudTop: [154, 82, 70], cloudSide: [58, 24, 26], cloudRim: [186, 108, 90], minA: 218, maxA: 246, cloudAlpha: 0.36 };
    }
    if (dim === 2) {
      // The End: deep obsidian indigo & amethyst void mist with ethereal voxel clouds
      return isDayPaper
        ? { lo: [24, 19, 36], mid: [40, 31, 60], hi: [70, 54, 102], cloudTop: [164, 138, 212], cloudSide: [62, 46, 98], cloudRim: [202, 180, 240], minA: 214, maxA: 244, cloudAlpha: 0.40 }
        : { lo: [15, 12, 23], mid: [28, 22, 44], hi: [56, 43, 82], cloudTop: [144, 118, 192], cloudSide: [48, 36, 78], cloudRim: [182, 158, 226], minA: 218, maxA: 246, cloudAlpha: 0.38 };
    }
    // Overworld: warm sketchbook parchment mist (Day Paper) or moonlit plum-cream mist (Night Paper)
    return isDayPaper
      ? { lo: [194, 181, 162], mid: [216, 205, 187], hi: [236, 227, 211], cloudTop: [255, 254, 250], cloudSide: [168, 156, 142], cloudRim: [255, 255, 255], minA: 204, maxA: 240, cloudAlpha: 0.56 }
      : { lo: [18, 14, 25], mid: [30, 24, 40], hi: [54, 45, 68], cloudTop: [212, 200, 204], cloudSide: [86, 72, 102], cloudRim: [242, 232, 216], minA: 212, maxA: 245, cloudAlpha: 0.44 };
  }

  /**
   * Procedurally synthesizes a clean-room 192x192 Minecraft-style blocky voxel cloud atlas
   * (4x4 = 16 complete cloud formations with soft top faces, subtle pixel variation, and iconic
   * 3D south-facing underside bevel shading — zero Mojang assets redistributed).
   */
  function getMinecraftCloudAtlas(dim, isDayPaper) {
    const key = `${dim | 0}:${isDayPaper ? "L" : "D"}`;
    const cached = cloudAtlasCache.get(key);
    if (cached) return cached;

    const pal = fogPaletteFor(dim | 0, Boolean(isDayPaper));
    const C = CLOUD_ATLAS_CELL;
    const N = CLOUD_ATLAS_COLS;
    const atlas = document.createElement("canvas");
    atlas.width = C * N;
    atlas.height = C * N;
    const actx = atlas.getContext("2d");
    actx.clearRect(0, 0, atlas.width, atlas.height);

    const vox = 4; // 4px per cloud voxel inside a 12x12 grid (1-voxel safe margin -> 10x10 drawable)
    const G = 12;
    const grid = new Uint8Array(G * G);

    for (let idx = 0; idx < N * N; idx++) {
      grid.fill(0);
      const cellOx = (idx % N) * C;
      const cellOy = ((idx / N) | 0) * C;

      // Union 3-5 horizontal blocky rectangles to create authentic Minecraft-style stepped cloud silhouettes
      const h0 = cellHashU32(idx, 17, 911);
      const rectCount = 3 + (h0 % 3);
      for (let r = 0; r < rectCount; r++) {
        const hr = cellHashU32(idx * 13 + r, r * 29 + 3, 4099);
        const rw = 3 + (hr % 6);             // elongated East-West bars (3..8 voxels)
        const rh = 1 + ((hr >>> 4) % 3);     // 1..3 voxels tall
        const maxX = Math.max(1, G - 2 - rw);
        const maxY = Math.max(1, G - 3 - rh);
        const rx = 1 + ((hr >>> 8) % (maxX + 1));
        const ry = 2 + ((hr >>> 13) % Math.max(1, maxY));
        for (let vy = ry; vy < ry + rh && vy < G - 2; vy++) {
          for (let vx = rx; vx < rx + rw && vx < G - 1; vx++) {
            grid[vy * G + vx] = 1;
          }
        }
      }
      // Guarantee a solid core bar so no atlas slot is sparse
      const coreY = 4 + (h0 % 3);
      const coreX = 2 + ((h0 >>> 3) % 3);
      const coreW = 4 + ((h0 >>> 6) % 4);
      for (let vx = coreX; vx < Math.min(G - 1, coreX + coreW); vx++) {
        grid[coreY * G + vx] = 1;
        grid[(coreY + 1) * G + vx] = 1;
      }

      // Pass 1: Iconic Minecraft 3D underside/south bevel lip where south neighbor is empty
      for (let vy = 1; vy < G - 1; vy++) {
        for (let vx = 1; vx < G - 1; vx++) {
          if (!grid[vy * G + vx] || grid[(vy + 1) * G + vx]) continue;
          actx.fillStyle = `rgba(${pal.cloudSide[0]},${pal.cloudSide[1]},${pal.cloudSide[2]},0.72)`;
          actx.fillRect(cellOx + vx * vox, cellOy + (vy + 1) * vox, vox, 2);
        }
      }

      // Pass 2: Soft blocky top voxel faces + gentle northern sunlit rim
      for (let vy = 1; vy < G - 1; vy++) {
        for (let vx = 1; vx < G - 1; vx++) {
          if (!grid[vy * G + vx]) continue;
          const isEdge = !grid[(vy - 1) * G + vx] || !grid[(vy + 1) * G + vx]
            || !grid[vy * G + vx - 1] || !grid[vy * G + vx + 1];
          const jitter = ((cellHashU32(vx + idx * 7, vy, 733) & 7) - 3) * 2;
          const tr = Math.max(0, Math.min(255, pal.cloudTop[0] + jitter));
          const tg = Math.max(0, Math.min(255, pal.cloudTop[1] + jitter));
          const tb = Math.max(0, Math.min(255, pal.cloudTop[2] + jitter));
          actx.fillStyle = `rgba(${tr},${tg},${tb},${isEdge ? 0.84 : 0.96})`;
          actx.fillRect(cellOx + vx * vox, cellOy + vy * vox, vox, vox);

          if (!grid[(vy - 1) * G + vx]) {
            actx.fillStyle = `rgba(${pal.cloudRim[0]},${pal.cloudRim[1]},${pal.cloudRim[2]},0.55)`;
            actx.fillRect(cellOx + vx * vox, cellOy + vy * vox, vox, 1);
          }
        }
      }
    }

    cloudAtlasCache.set(key, atlas);
    return atlas;
  }

  function renderPerlinMistLayer(fctx, W, H, ox, oy, chunkPx, tSec, dim, isDayPaper, pal, windChX, windChZ, interacting) {
    const viewChW = W / chunkPx;
    const viewChH = H / chunkPx;
    // Current top-left of viewport in the drifting Perlin world space (moves smoothly along wind direction)
    const curChX = -ox / chunkPx - tSec * windChX;
    const curChZ = -oy / chunkPx - tSec * windChZ;

    const zoomTol = interacting ? 0.45 : 0.22;
    const needsBake = !perlinWin
      || perlinWin.dim !== dim
      || perlinWin.isDayPaper !== isDayPaper
      || Math.abs(perlinWin.chunkPx - chunkPx) > chunkPx * zoomTol
      || curChX < perlinWin.originChX
      || curChZ < perlinWin.originChZ
      || (curChX + viewChW) > (perlinWin.originChX + perlinWin.spanChX)
      || (curChZ + viewChH) > (perlinWin.originChZ + perlinWin.spanChZ);

    if (needsBake) {
      // Pad window by 28% on every side so 98%+ of drifting/panning frames are pure 0.02ms GPU draws!
      const padChX = viewChW * 0.28;
      const padChZ = viewChH * 0.28;
      const originChX = curChX - padChX;
      const originChZ = curChZ - padChZ;
      const spanChX = viewChW + padChX * 2;
      const spanChZ = viewChH + padChZ * 2;

      const pw = Math.max(28, Math.min(64, Math.ceil((W * 1.56) / 16)));
      const ph = Math.max(22, Math.min(44, Math.ceil((H * 1.56) / 16)));
      if (!fogPerlinCanvas) {
        fogPerlinCanvas = document.createElement("canvas");
        fogPerlinCtx = fogPerlinCanvas.getContext("2d");
      }
      if (fogPerlinCanvas.width !== pw || fogPerlinCanvas.height !== ph) {
        fogPerlinCanvas.width = pw;
        fogPerlinCanvas.height = ph;
        fogPerlinImgData = fogPerlinCtx.createImageData(pw, ph);
      }

      const perlinChunksPerUnit = 6.5;
      const stepWx = (spanChX / pw) / perlinChunksPerUnit;
      const stepWz = (spanChZ / ph) / perlinChunksPerUnit;
      const baseWx = originChX / perlinChunksPerUnit + dim * 73.1;
      const baseWz = originChZ / perlinChunksPerUnit - dim * 41.7;

      const pd = fogPerlinImgData.data;
      const lo0 = pal.lo[0], lo1 = pal.lo[1], lo2 = pal.lo[2];
      const m0 = pal.mid[0], m1 = pal.mid[1], m2 = pal.mid[2];
      const h0 = pal.hi[0], h1 = pal.hi[1], h2 = pal.hi[2];
      const minA = pal.minA, spanA = pal.maxA - pal.minA;

      for (let py = 0; py < ph; py++) {
        const wz = baseWz + (py + 0.5) * stepWz;
        const row = py * pw;
        for (let px = 0; px < pw; px++) {
          const wx = baseWx + (px + 0.5) * stepWx;
          const n = perlinFbm2(wx, wz);
          const c = Math.max(0, Math.min(1, (n - 0.16) / 0.68));
          const soft = c * c * (3 - 2 * c);
          let r, g, b;
          if (soft < 0.5) {
            const t = soft * 2;
            r = lo0 + (m0 - lo0) * t;
            g = lo1 + (m1 - lo1) * t;
            b = lo2 + (m2 - lo2) * t;
          } else {
            const t = (soft - 0.5) * 2;
            r = m0 + (h0 - m0) * t;
            g = m1 + (h1 - m1) * t;
            b = m2 + (h2 - m2) * t;
          }
          const idx = (row + px) << 2;
          pd[idx] = r | 0;
          pd[idx + 1] = g | 0;
          pd[idx + 2] = b | 0;
          pd[idx + 3] = (minA + spanA * soft) | 0;
        }
      }
      fogPerlinCtx.putImageData(fogPerlinImgData, 0, 0);
      perlinWin = { originChX, originChZ, spanChX, spanChZ, chunkPx, dim, isDayPaper };
    }

    const drawX = (perlinWin.originChX - curChX) * chunkPx;
    const drawY = (perlinWin.originChZ - curChZ) * chunkPx;
    const drawW = perlinWin.spanChX * chunkPx;
    const drawH = perlinWin.spanChZ * chunkPx;

    fctx.save();
    fctx.imageSmoothingEnabled = true;
    fctx.imageSmoothingQuality = "high";
    fctx.drawImage(fogPerlinCanvas, drawX, drawY, drawW, drawH);
    fctx.restore();
  }

  /**
   * Stamps soft blocky clouds from the Minecraft Cloud Atlas across visible world cells using
   * aperiodic hashing + continuous non-repeating Perlin density modulation so clouds gently form,
   * drift westward, and dissolve without ever repeating.
   */
  function drawPerlinCloudAtlasLayer(fctx, atlas, W, H, ox, oy, chunkPx, tSec, dim, cellChunks, driftChX, driftChZ, maxAlpha, seed) {
    if (maxAlpha <= 0.01) return;
    const cellPx = Math.max(48, chunkPx * cellChunks, W / 24, H / 24);
    const effCellChunks = cellPx / chunkPx;
    const driftPxX = tSec * driftChX * chunkPx;
    const driftPxZ = tSec * driftChZ * chunkPx;

    const minGx = Math.floor((-ox - driftPxX) / cellPx) - 1;
    const maxGx = Math.ceil((W - ox - driftPxX) / cellPx) + 1;
    const minGz = Math.floor((-oy - driftPxZ) / cellPx) - 1;
    const maxGz = Math.ceil((H - oy - driftPxZ) / cellPx) + 1;

    // Slight Perlin modulator phase drift relative to clouds makes clouds softly bloom & dissolve
    const pPhaseX = tSec * 0.032 + dim * 29.3 + seed * 11.7;
    const pPhaseZ = -tSec * 0.018 - dim * 17.9 + seed * 5.3;

    fctx.save();
    fctx.imageSmoothingEnabled = true;
    fctx.imageSmoothingQuality = "high";

    for (let gz = minGz; gz <= maxGz; gz++) {
      for (let gx = minGx; gx <= maxGx; gx++) {
        const h = cellHashU32(gx, gz, seed + dim * 97);
        const jx = (((h >>> 8) & 255) / 255 - 0.5) * 0.56;
        const jz = (((h >>> 16) & 255) / 255 - 0.5) * 0.56;

        // World chunk coords of this cloud center -> sampled in infinite Perlin noise
        const worldChX = (gx + 0.5 + jx) * effCellChunks + tSec * driftChX;
        const worldChZ = (gz + 0.5 + jz) * effCellChunks + tSec * driftChZ;
        const density = perlinFbm3(worldChX * 0.115 + pPhaseX, worldChZ * 0.115 + pPhaseZ);
        const rawMask = Math.max(0, Math.min(1, (density - 0.30) / 0.44));
        if (rawMask < 0.03) continue;
        const softMask = rawMask * rawMask * (3 - 2 * rawMask);

        const spriteIdx = h & 15;
        const sx = (spriteIdx % CLOUD_ATLAS_COLS) * CLOUD_ATLAS_CELL;
        const sy = ((spriteIdx / CLOUD_ATLAS_COLS) | 0) * CLOUD_ATLAS_CELL;
        const flipX = (h & 16) !== 0;
        const scaleVar = 0.86 + (((h >>> 24) & 63) / 63) * 0.36;
        const drawSize = cellPx * scaleVar;

        const cxScreen = ox + driftPxX + (gx + 0.5 + jx) * cellPx;
        const cyScreen = oy + driftPxZ + (gz + 0.5 + jz) * cellPx;
        if (cxScreen + drawSize * 0.6 < 0 || cxScreen - drawSize * 0.6 > W
            || cyScreen + drawSize * 0.6 < 0 || cyScreen - drawSize * 0.6 > H) {
          continue;
        }

        fctx.globalAlpha = softMask * maxAlpha;
        if (flipX) {
          fctx.save();
          fctx.translate(cxScreen, cyScreen);
          fctx.scale(-1, 1);
          fctx.drawImage(atlas, sx, sy, CLOUD_ATLAS_CELL, CLOUD_ATLAS_CELL, -drawSize * 0.5, -drawSize * 0.5, drawSize, drawSize);
          fctx.restore();
        } else {
          fctx.drawImage(atlas, sx, sy, CLOUD_ATLAS_CELL, CLOUD_ATLAS_CELL, cxScreen - drawSize * 0.5, cyScreen - drawSize * 0.5, drawSize, drawSize);
        }
      }
    }
    fctx.restore();
  }

  function blurMaskSeparable(src, dst, mw, mh) {
    for (let y = 0; y < mh; y++) {
      const row = y * mw;
      for (let x = 0; x < mw; x++) {
        const l = x > 0 ? src[row + x - 1] : src[row + x];
        const c = src[row + x];
        const r = x + 1 < mw ? src[row + x + 1] : src[row + x];
        fogTmpBuf[row + x] = (l + (c << 1) + r + 2) >> 2;
      }
    }
    for (let y = 0; y < mh; y++) {
      const row = y * mw;
      const up = y > 0 ? row - mw : row;
      const dn = y + 1 < mh ? row + mw : row;
      for (let x = 0; x < mw; x++) {
        dst[row + x] = (fogTmpBuf[up + x] + (fogTmpBuf[row + x] << 1) + fogTmpBuf[dn + x] + 2) >> 2;
      }
    }
  }

  /**
   * Renders non-repeating Perlin fog + softly blended Minecraft-style voxel cloud atlas formations
   * over unexplored chunks, feathered cleanly along explored frontiers.
   * Returns {@code true} if unexplored fog was drawn, {@code false} if all visible chunks are explored.
   */
  function drawUnexploredFog(ctx, opts) {
    if (!ctx || !opts) return false;
    const W = Math.ceil(opts.width || 0);
    const H = Math.ceil(opts.height || 0);
    const chunkPx = opts.chunkPx || 16;
    if (W < 4 || H < 4 || chunkPx <= 0 || typeof opts.isExplored !== "function") return false;

    const pad = 2;
    const gMinCx = opts.minCx - pad;
    const gMaxCx = opts.maxCx + pad;
    const gMinCz = opts.minCz - pad;
    const gMaxCz = opts.maxCz + pad;
    const rawCols = gMaxCx - gMinCx + 1;
    const rawRows = gMaxCz - gMinCz + 1;
    if (rawCols <= 0 || rawRows <= 0) return false;

    // 1. Scan visible explored chunks (stride-bounded when zoomed far out to avoid unbounded loops)
    const stride = (rawCols > 180 || rawRows > 180)
      ? Math.max(1, Math.ceil(Math.max(rawCols, rawRows) / 160))
      : 1;
    const cols = Math.ceil(rawCols / stride);
    const rows = Math.ceil(rawRows / stride);
    const sub = stride > 1 ? 1 : ((cols <= 80 && rows <= 80) ? 3 : ((cols <= 140 && rows <= 140) ? 2 : 1));
    const mw = cols * sub;
    const mh = rows * sub;
    const cellCount = mw * mh;

    const dim = opts.dim | 0;
    const maskKey = opts.maskKey ? String(opts.maskKey) : "";
    const geomKey = `${dim}|${gMinCx},${gMaxCx},${gMinCz},${gMaxCz},${stride},${sub}`;
    const scanKey = maskKey ? `${maskKey}|${geomKey}` : "";
    const nowMs = (typeof performance !== "undefined" && performance.now) ? performance.now() : Date.now();
    const maskThrottleMs = Number(opts.maskThrottleMs) || 0;

    // Fast path: if maskKey + viewport geometry match the previous frame (or we are within the
    // streaming throttle window for identical viewport geometry), skip scanning & blurring completely!
    const maskCanvasReady = !lastFogAnyExplored || (fogMaskGridCanvas && fogMaskGridCanvas.width === mw && fogMaskGridCanvas.height === mh);
    const reuseCachedScan = Boolean(scanKey) && maskCanvasReady && (
      scanKey === lastFogScanKey
      || (maskThrottleMs > 0 && geomKey === lastFogGeomKey && (nowMs - lastFogMaskRebuildMs) < maskThrottleMs)
    );

    let anyExplored = lastFogAnyExplored;
    let anyUnexplored = lastFogAnyUnexplored;

    if (!reuseCachedScan) {
      if (!fogRawBuf || fogRawBuf.length < cellCount) {
        fogRawBuf = new Uint8Array(cellCount);
        fogTmpBuf = new Uint8Array(cellCount);
        fogBlurBuf = new Uint8Array(cellCount);
        fogBlurBuf2 = new Uint8Array(cellCount);
      }

      anyExplored = false;
      anyUnexplored = false;
      let hash = 2166136261;
      for (let r = 0; r < rows; r++) {
        const cz = gMinCz + r * stride;
        const baseY = r * sub;
        for (let c = 0; c < cols; c++) {
          const cx = gMinCx + c * stride;
          let exp = 0;
          if (stride === 1) {
            exp = opts.isExplored(cx, cz) ? 255 : 0;
          } else {
            outer: for (let dz = 0; dz < stride && cz + dz <= gMaxCz; dz++) {
              for (let dx = 0; dx < stride && cx + dx <= gMaxCx; dx++) {
                if (opts.isExplored(cx + dx, cz + dz)) { exp = 255; break outer; }
              }
            }
          }
          hash = Math.imul(hash ^ (exp ? 1 : 0), 16777619);
          if (exp) anyExplored = true;
          else anyUnexplored = true;
          const baseX = c * sub;
          for (let dy = 0; dy < sub; dy++) {
            const rowOff = (baseY + dy) * mw + baseX;
            for (let dx = 0; dx < sub; dx++) {
              fogRawBuf[rowOff + dx] = exp;
            }
          }
        }
      }

      lastFogScanKey = scanKey;
      lastFogGeomKey = geomKey;
      lastFogAnyExplored = anyExplored;
      lastFogAnyUnexplored = anyUnexplored;
      lastFogMaskRebuildMs = nowMs;

      if (!anyUnexplored) return false;

      // 2. Rebuild tiny feathered cutout mask ONLY when viewport chunk grid, dim/world, or explored set changes
      if (anyExplored) {
        const sig = `${maskKey}|${geomKey}:${hash >>> 0}`;
        if (!fogMaskGridCanvas) {
          fogMaskGridCanvas = document.createElement("canvas");
          fogMaskGridCtx = fogMaskGridCanvas.getContext("2d");
        }
        if (fogMaskGridCanvas.width !== mw || fogMaskGridCanvas.height !== mh) {
          fogMaskGridCanvas.width = mw;
          fogMaskGridCanvas.height = mh;
          fogMaskImgData = fogMaskGridCtx.createImageData(mw, mh);
          lastFogMaskSig = "";
        }
        if (sig !== lastFogMaskSig) {
          blurMaskSeparable(fogRawBuf, fogBlurBuf, mw, mh);
          blurMaskSeparable(fogBlurBuf, fogBlurBuf2, mw, mh);
          const md = fogMaskImgData.data;
          for (let i = 0; i < cellCount; i++) {
            const b = fogBlurBuf2[i];
            const a = fogRawBuf[i]
              ? Math.min(255, (b * 384) >> 8)
              : ((b * 215) >> 8);
            const p = i << 2;
            md[p] = 255;
            md[p + 1] = 255;
            md[p + 2] = 255;
            md[p + 3] = a;
          }
          fogMaskGridCtx.putImageData(fogMaskImgData, 0, 0);
          lastFogMaskSig = sig;
        }
      }
    } else if (!anyUnexplored) {
      return false;
    }

    // 3. Render infinite non-repeating Perlin mist + soft Minecraft cloud atlas onto reusable fog buffer
    if (!fogBufferCanvas) {
      fogBufferCanvas = document.createElement("canvas");
      fogBufferCtx = fogBufferCanvas.getContext("2d");
    }
    if (fogBufferCanvas.width !== W || fogBufferCanvas.height !== H) {
      fogBufferCanvas.width = W;
      fogBufferCanvas.height = H;
    }
    const fctx = fogBufferCtx;
    fctx.clearRect(0, 0, W, H);

    const isDayPaper = opts.isDayPaper !== undefined ? Boolean(opts.isDayPaper) : isLightTheme();
    const pal = fogPaletteFor(dim, isDayPaper);
    const atlas = getMinecraftCloudAtlas(dim, isDayPaper);
    const tSec = getFogTimeMs(opts.timeMs) * 0.001;
    const ox = opts.originX || 0;
    const oy = opts.originY || 0;

    // Unified West-Southwest wind breeze across 3 parallax strata (keeps visible speed graceful at every zoom)
    const windPxScale = Math.max(24, chunkPx) / 32;
    const mistChX = (-12.5 * windPxScale) / chunkPx;
    const mistChZ = (5.0 * windPxScale) / chunkPx;
    const upperChX = (-20.0 * windPxScale) / chunkPx;
    const upperChZ = (8.0 * windPxScale) / chunkPx;
    const mainChX = (-31.0 * windPxScale) / chunkPx;
    const mainChZ = (12.5 * windPxScale) / chunkPx;

    renderPerlinMistLayer(fctx, W, H, ox, oy, chunkPx, tSec, dim, isDayPaper, pal, mistChX, mistChZ, Boolean(opts.interacting));
    drawPerlinCloudAtlasLayer(fctx, atlas, W, H, ox, oy, chunkPx, tSec, dim, 3.8, upperChX, upperChZ, pal.cloudAlpha * 0.55, 509);
    drawPerlinCloudAtlasLayer(fctx, atlas, W, H, ox, oy, chunkPx, tSec, dim, 5.2, mainChX, mainChZ, pal.cloudAlpha, 101);

    // 4. Hardware-interpolated feathered cutout (zero per-frame CSS blur!)
    if (anyExplored) {
      const gx = ox + gMinCx * chunkPx;
      const gy = oy + gMinCz * chunkPx;
      const gw = cols * stride * chunkPx;
      const gh = rows * stride * chunkPx;

      fctx.save();
      fctx.globalCompositeOperation = "destination-out";
      fctx.imageSmoothingEnabled = true;
      fctx.imageSmoothingQuality = "high";
      fctx.drawImage(fogMaskGridCanvas, gx, gy, gw, gh);
      fctx.restore();
    }

    // 5. Composite fog layer onto destination map canvas
    ctx.save();
    if (typeof opts.opacity === "number" && opts.opacity >= 0 && opts.opacity < 1) {
      ctx.globalAlpha = opts.opacity;
    }
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(fogBufferCanvas, 0, 0, W, H);
    ctx.restore();
    return true;
  }

  /* ========================================================================
     Self-Contained ISO/IEC 18004 QR Code Encoder (Versions 1..10, ECC-L)
     Renders a clean scannable SVG with quiet zone (zero external CDN deps).
     ======================================================================== */
  const QR_SPECS_L = [
    null,
    { ver: 1,  size: 21, ecPer: 7,  blocks: [[1, 19]],          align: [] },
    { ver: 2,  size: 25, ecPer: 10, blocks: [[1, 34]],          align: [6, 18] },
    { ver: 3,  size: 29, ecPer: 15, blocks: [[1, 55]],          align: [6, 22] },
    { ver: 4,  size: 33, ecPer: 20, blocks: [[1, 80]],          align: [6, 26] },
    { ver: 5,  size: 37, ecPer: 26, blocks: [[1, 108]],         align: [6, 30] },
    { ver: 6,  size: 41, ecPer: 18, blocks: [[2, 68]],          align: [6, 34] },
    { ver: 7,  size: 45, ecPer: 20, blocks: [[2, 78]],          align: [6, 22, 38] },
    { ver: 8,  size: 49, ecPer: 24, blocks: [[2, 97]],          align: [6, 24, 42] },
    { ver: 9,  size: 53, ecPer: 30, blocks: [[2, 116]],         align: [6, 26, 46] },
    { ver: 10, size: 57, ecPer: 18, blocks: [[2, 68], [2, 69]], align: [6, 28, 50] },
  ];

  function qrGfMul(a, b) {
    let r = 0;
    for (let i = 0; i < 8; i++) {
      if (b & 1) r ^= a;
      const hi = a & 0x80;
      a = (a << 1) & 0xff;
      if (hi) a ^= 0x1d;
      b >>>= 1;
    }
    return r;
  }

  function qrRsCompute(data, ecCount) {
    let gen = [1];
    let root = 1;
    for (let i = 0; i < ecCount; i++) {
      const next = new Array(gen.length + 1).fill(0);
      for (let j = 0; j < gen.length; j++) {
        next[j] ^= gen[j];
        next[j + 1] ^= qrGfMul(gen[j], root);
      }
      gen = next;
      root = qrGfMul(root, 2);
    }
    const rem = new Uint8Array(ecCount);
    for (let i = 0; i < data.length; i++) {
      const factor = data[i] ^ rem[0];
      for (let j = 0; j < ecCount - 1; j++) rem[j] = rem[j + 1];
      rem[ecCount - 1] = 0;
      for (let j = 0; j < ecCount; j++) rem[j] ^= qrGfMul(gen[j + 1], factor);
    }
    return rem;
  }

  function qrEncodeMatrix(text) {
    const bytes = new TextEncoder().encode(String(text || ""));
    let spec = null;
    for (let v = 1; v < QR_SPECS_L.length; v++) {
      const sp = QR_SPECS_L[v];
      const totalData = sp.blocks.reduce((acc, [cnt, dc]) => acc + cnt * dc, 0);
      const countBits = v >= 10 ? 16 : 8;
      if (4 + countBits + bytes.length * 8 <= totalData * 8) {
        spec = sp;
        break;
      }
    }
    if (!spec) return null;

    const totalData = spec.blocks.reduce((acc, [cnt, dc]) => acc + cnt * dc, 0);
    const bits = [];
    const pushBits = (val, len) => {
      for (let i = len - 1; i >= 0; i--) bits.push((val >>> i) & 1);
    };
    pushBits(0b0100, 4); // Byte mode
    pushBits(bytes.length, spec.ver >= 10 ? 16 : 8);
    for (let i = 0; i < bytes.length; i++) pushBits(bytes[i], 8);
    const maxBits = totalData * 8;
    const term = Math.min(4, maxBits - bits.length);
    for (let i = 0; i < term; i++) bits.push(0);
    while (bits.length % 8 !== 0) bits.push(0);
    const padBytes = [0xec, 0x11];
    let pi = 0;
    while (bits.length < maxBits) {
      pushBits(padBytes[pi++ & 1], 8);
    }

    const codewords = new Uint8Array(totalData);
    for (let i = 0; i < totalData; i++) {
      let b = 0;
      for (let k = 0; k < 8; k++) b = (b << 1) | bits[i * 8 + k];
      codewords[i] = b;
    }

    // Split into RS blocks and interleave
    const dataBlocks = [];
    const ecBlocks = [];
    let off = 0;
    for (const [cnt, dc] of spec.blocks) {
      for (let c = 0; c < cnt; c++) {
        const blk = codewords.subarray(off, off + dc);
        off += dc;
        dataBlocks.push(blk);
        ecBlocks.push(qrRsCompute(blk, spec.ecPer));
      }
    }
    const stream = [];
    const maxDc = Math.max(...dataBlocks.map((b) => b.length));
    for (let i = 0; i < maxDc; i++) {
      for (const blk of dataBlocks) if (i < blk.length) stream.push(blk[i]);
    }
    for (let i = 0; i < spec.ecPer; i++) {
      for (const ec of ecBlocks) stream.push(ec[i]);
    }

    const N = spec.size;
    const mod = Array.from({ length: N }, () => new Uint8Array(N));
    const isFn = Array.from({ length: N }, () => new Uint8Array(N));
    const setFn = (r, c, dark) => {
      if (r < 0 || r >= N || c < 0 || c >= N) return;
      mod[r][c] = dark ? 1 : 0;
      isFn[r][c] = 1;
    };

    // Finder patterns + separators
    const drawFinder = (tr, tc) => {
      for (let dr = -1; dr <= 7; dr++) {
        for (let dc = -1; dc <= 7; dc++) {
          const r = tr + dr, c = tc + dc;
          if (r < 0 || r >= N || c < 0 || c >= N) continue;
          const dark = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6
            && (dr === 0 || dr === 6 || dc === 0 || dc === 6 || (dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4));
          setFn(r, c, dark);
        }
      }
    };
    drawFinder(0, 0);
    drawFinder(0, N - 7);
    drawFinder(N - 7, 0);

    // Timing patterns
    for (let i = 8; i < N - 8; i++) {
      setFn(6, i, (i & 1) === 0);
      setFn(i, 6, (i & 1) === 0);
    }

    // Alignment patterns
    for (const ar of spec.align) {
      for (const ac of spec.align) {
        if ((ar === 6 && ac === 6) || (ar === 6 && ac === N - 7) || (ar === N - 7 && ac === 6)) continue;
        for (let dr = -2; dr <= 2; dr++) {
          for (let dc = -2; dc <= 2; dc++) {
            const dist = Math.max(Math.abs(dr), Math.abs(dc));
            setFn(ar + dr, ac + dc, dist !== 1);
          }
        }
      }
    }

    // Dark module + reserve format info strips
    setFn(N - 8, 8, true);
    for (let i = 0; i < 9; i++) {
      if (i !== 6) { setFn(8, i, false); setFn(i, 8, false); }
    }
    for (let i = 0; i < 8; i++) {
      setFn(8, N - 1 - i, false);
      setFn(N - 1 - i, 8, false);
    }

    // Version info for v >= 7 (BCH 18,6)
    if (spec.ver >= 7) {
      let rem = spec.ver;
      for (let i = 0; i < 12; i++) rem = (rem << 1) ^ (((rem >>> 11) & 1) * 0x1f25);
      const vbits = (spec.ver << 12) | rem;
      for (let i = 0; i < 18; i++) {
        const bit = ((vbits >>> i) & 1) === 1;
        const a = N - 11 + (i % 3);
        const b = Math.floor(i / 3);
        setFn(a, b, bit);
        setFn(b, a, bit);
      }
    }

    // Zig-zag bit placement
    let bitIdx = 0;
    const totalStreamBits = stream.length * 8;
    for (let right = N - 1; right >= 1; right -= 2) {
      if (right === 6) right = 5;
      const upward = (((right + 1) & 2) === 0);
      for (let step = 0; step < N; step++) {
        const r = upward ? (N - 1 - step) : step;
        for (let dx = 0; dx < 2; dx++) {
          const c = right - dx;
          if (isFn[r][c]) continue;
          let dark = 0;
          if (bitIdx < totalStreamBits) {
            dark = (stream[bitIdx >>> 3] >>> (7 - (bitIdx & 7))) & 1;
          }
          bitIdx++;
          mod[r][c] = dark;
        }
      }
    }

    const maskPred = [
      (r, c) => ((r + c) & 1) === 0,
      (r, c) => (r & 1) === 0,
      (r, c) => (c % 3) === 0,
      (r, c) => ((r + c) % 3) === 0,
      (r, c) => (((r >>> 1) + Math.floor(c / 3)) & 1) === 0,
      (r, c) => ((r * c) % 2 + (r * c) % 3) === 0,
      (r, c) => ((((r * c) % 2) + ((r * c) % 3)) & 1) === 0,
      (r, c) => ((((r + c) % 2) + ((r * c) % 3)) & 1) === 0,
    ];

    function applyFormat(grid, m) {
      const fdata = (0b01 << 3) | m; // ECC Level L = 01
      let rem = fdata;
      for (let i = 0; i < 10; i++) rem = (rem << 1) ^ (((rem >>> 9) & 1) * 0x537);
      const fbits = ((fdata << 10) | rem) ^ 0x5412;
      const bitAt = (i) => (fbits >>> i) & 1;
      for (let i = 0; i <= 5; i++) grid[i][8] = bitAt(i);
      grid[7][8] = bitAt(6);
      grid[8][8] = bitAt(7);
      grid[8][7] = bitAt(8);
      for (let i = 9; i < 15; i++) grid[8][14 - i] = bitAt(i);
      for (let i = 0; i < 8; i++) grid[8][N - 1 - i] = bitAt(i);
      for (let i = 8; i < 15; i++) grid[N - 15 + i][8] = bitAt(i);
      grid[N - 8][8] = 1;
    }

    function scoreGrid(g) {
      let pen = 0;
      for (let r = 0; r < N; r++) {
        let run = 1;
        for (let c = 1; c < N; c++) {
          if (g[r][c] === g[r][c - 1]) { run++; if (run === 5) pen += 3; else if (run > 5) pen += 1; }
          else run = 1;
        }
      }
      for (let c = 0; c < N; c++) {
        let run = 1;
        for (let r = 1; r < N; r++) {
          if (g[r][c] === g[r - 1][c]) { run++; if (run === 5) pen += 3; else if (run > 5) pen += 1; }
          else run = 1;
        }
      }
      for (let r = 0; r < N - 1; r++) {
        for (let c = 0; c < N - 1; c++) {
          const v = g[r][c];
          if (v === g[r][c + 1] && v === g[r + 1][c] && v === g[r + 1][c + 1]) pen += 3;
        }
      }
      let dark = 0;
      for (let r = 0; r < N; r++) for (let c = 0; c < N; c++) dark += g[r][c];
      const pct = Math.abs(Math.floor((dark * 100) / (N * N)) - 50);
      pen += Math.floor(pct / 5) * 10;
      return pen;
    }

    let bestGrid = null;
    let bestPen = Infinity;
    for (let m = 0; m < 8; m++) {
      const fn = maskPred[m];
      const g = Array.from({ length: N }, (_, r) => {
        const row = new Uint8Array(N);
        for (let c = 0; c < N; c++) row[c] = isFn[r][c] ? mod[r][c] : (mod[r][c] ^ (fn(r, c) ? 1 : 0));
        return row;
      });
      applyFormat(g, m);
      const p = scoreGrid(g);
      if (p < bestPen) { bestPen = p; bestGrid = g; }
    }
    return bestGrid;
  }

  function makeQrSvg(text, pixelSize) {
    const grid = qrEncodeMatrix(text);
    if (!grid) return "";
    const N = grid.length;
    const quiet = 4;
    const total = N + quiet * 2;
    const sz = Math.max(96, Number(pixelSize) || 148);
    let path = "";
    for (let r = 0; r < N; r++) {
      let c = 0;
      while (c < N) {
        if (!grid[r][c]) { c++; continue; }
        const start = c;
        while (c < N && grid[r][c]) c++;
        path += `M${start + quiet},${r + quiet}h${c - start}v1h-${c - start}z`;
      }
    }
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${sz}" height="${sz}" viewBox="0 0 ${total} ${total}" shape-rendering="crispEdges" role="img" aria-label="Phone pairing QR code">`
      + `<rect width="${total}" height="${total}" fill="#ffffff"/>`
      + `<path d="${path}" fill="#18111a"/></svg>`;
  }

  const ONBOARDING_STORAGE_KEY = "mauve_onboarding_v1_seen";
  let onboardingSeenInMemory = false;
  let onboardingModalEl = null;
  let onboardingKeyHandler = null;
  let onboardingPrevFocus = null;

  function hasSeenOnboarding() {
    if (onboardingSeenInMemory) return true;
    try {
      return localStorage.getItem(ONBOARDING_STORAGE_KEY) === "1";
    } catch (_) {
      return false;
    }
  }

  function markOnboardingSeen() {
    onboardingSeenInMemory = true;
    try {
      localStorage.setItem(ONBOARDING_STORAGE_KEY, "1");
    } catch (_) {}
  }

  function resolveOnboardingSampleHost(explicitHost) {
    const raw = String(explicitHost || (typeof window !== "undefined" && window.location ? window.location.hostname : "") || "").trim();
    const isIpOrLocal = !raw || raw === "localhost" || raw === "0.0.0.0" || /^[0-9.]+$/.test(raw) || raw.includes(":");
    return isIpOrLocal ? "my-world.play.example.com" : `my-world.${raw}`;
  }

  function closeOnboarding(reason) {
    markOnboardingSeen();
    if (onboardingKeyHandler) {
      document.removeEventListener("keydown", onboardingKeyHandler, true);
      onboardingKeyHandler = null;
    }
    const el = onboardingModalEl;
    if (!el) return;
    onboardingModalEl = null;
    el.classList.remove("open");
    const finish = () => {
      if (el.parentNode) el.parentNode.removeChild(el);
      if (onboardingPrevFocus && typeof onboardingPrevFocus.focus === "function") {
        try { onboardingPrevFocus.focus(); } catch (_) {}
      }
      onboardingPrevFocus = null;
      if (typeof el._onClose === "function") {
        try { el._onClose(reason || "close"); } catch (_) {}
      }
    };
    const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduced) finish();
    else setTimeout(finish, 190);
  }

  function openOnboarding(opts) {
    if (typeof document === "undefined" || !document.body) return;
    const cfg = opts || {};
    const maxWorlds = Math.max(1, Number(cfg.maxWorlds) || 12);
    const sampleAddr = resolveOnboardingSampleHost(cfg.host);

    if (onboardingModalEl) {
      if (typeof onboardingModalEl._goTo === "function") {
        onboardingModalEl._goTo(Math.max(0, Math.min(3, Number(cfg.startStep) || 0)));
      }
      return;
    }

    onboardingPrevFocus = document.activeElement;
    const total = 4;
    let idx = Math.max(0, Math.min(total - 1, Number(cfg.startStep) || 0));

    const backdrop = document.createElement("div");
    backdrop.id = "mauveOnboardingModal";
    backdrop.className = "ob-backdrop";
    backdrop.setAttribute("role", "dialog");
    backdrop.setAttribute("aria-modal", "true");
    backdrop.setAttribute("aria-labelledby", "obSlideTitle0");
    backdrop._onClose = cfg.onClose || null;

    backdrop.innerHTML =
      `<div class="ob-shell">`
      + `<div class="ob-card">`
      + `<button type="button" class="ob-close" id="obCloseBtn" aria-label="Close tutorial">${iconSvg("x", "ico-lg")}</button>`
      + `<div class="ob-viewport" id="obViewport">`
      + `<div class="ob-track" id="obTrack">`

      /* Step 1 */
      + `<section class="ob-slide" aria-hidden="false">`
      + `<div class="ob-stage" aria-hidden="true">`
      + `<div class="ob-mock-input">My survival world</div>`
      + `<div class="ob-mock-cta">Create world</div>`
      + `</div>`
      + `<p class="ob-step">Step 1 of 4</p>`
      + `<h2 class="ob-title" id="obSlideTitle0">Create your world</h2>`
      + `<p class="ob-desc">Name it, pick survival or creative, and press Create world. It's free, and you can have up to <span id="obMaxWorlds">${escapeHtml(String(maxWorlds))}</span>.</p>`
      + `</section>`

      /* Step 2 */
      + `<section class="ob-slide" aria-hidden="true">`
      + `<div class="ob-stage" aria-hidden="true">`
      + `<div class="ob-mock-addr"><span id="obSampleAddr">${escapeHtml(sampleAddr)}</span>${iconSvg("copy", "ico-sm")}</div>`
      + `</div>`
      + `<p class="ob-step">Step 2 of 4</p>`
      + `<h2 class="ob-title" id="obSlideTitle1">Join from Minecraft</h2>`
      + `<p class="ob-desc">Copy your <code>*.mauve.world</code> address and join from Minecraft Java (:25565) or Bedrock (:19132). If your world is asleep, it wakes up automatically when you connect.</p>`
      + `</section>`

      /* Step 3 */
      + `<section class="ob-slide" aria-hidden="true">`
      + `<div class="ob-stage ob-stage-col" aria-hidden="true">`
      + `<div class="ob-mock-cmd">/mauve link</div>`
      + `<div class="ob-mock-code">K7QM-2XPD-9TFA</div>`
      + `</div>`
      + `<p class="ob-step">Step 3 of 4</p>`
      + `<h2 class="ob-title" id="obSlideTitle2">Pair your Field Book</h2>`
      + `<p class="ob-desc">Type <code>/mauve link</code> in Java/Cross-Play or copy the on-screen 12-character Pair Code in Native Bedrock to open your live biome map and cave slicer.</p>`
      + `</section>`

      /* Step 4 */
      + `<section class="ob-slide" aria-hidden="true">`
      + `<div class="ob-stage ob-stage-screens" aria-hidden="true">`
      + `<div class="ob-screen-tile">${iconSvg("monitor")}<span>Second screen</span></div>`
      + `<div class="ob-screen-tile">${iconSvg("phone")}<span>Phone QR</span></div>`
      + `</div>`
      + `<p class="ob-step">Step 4 of 4</p>`
      + `<h2 class="ob-title" id="obSlideTitle3">Keep the tab open</h2>`
      + `<p class="ob-desc">Leave the Field Book on a second screen, or run <code>/mauve qr</code> to scan it with your phone. An open tab helps your world run smoothly.</p>`
      + `</section>`

      + `</div>`
      + `</div>`
      + `<div class="ob-nav">`
      + `<button type="button" id="obBackBtn" class="mc-btn-secondary btn-sm" style="min-width:72px;">Back</button>`
      + `<div class="ob-dots" id="obDots" role="tablist" aria-label="Onboarding steps"></div>`
      + `<button type="button" id="obNextBtn" class="mc-btn btn-sm" style="min-width:96px;">Next</button>`
      + `</div>`
      + `</div>`
      + `<div class="ob-skip-wrap">`
      + `<button type="button" id="obSkipBtn" class="ob-skip">Skip tutorial</button>`
      + `</div>`
      + `</div>`;

    document.body.appendChild(backdrop);
    onboardingModalEl = backdrop;

    const track = backdrop.querySelector("#obTrack");
    const dotsWrap = backdrop.querySelector("#obDots");
    const backBtn = backdrop.querySelector("#obBackBtn");
    const nextBtn = backdrop.querySelector("#obNextBtn");
    const skipBtn = backdrop.querySelector("#obSkipBtn");
    const closeBtn = backdrop.querySelector("#obCloseBtn");
    const viewport = backdrop.querySelector("#obViewport");
    const slides = backdrop.querySelectorAll(".ob-slide");

    for (let i = 0; i < total; i++) {
      const dot = document.createElement("button");
      dot.type = "button";
      dot.className = "ob-dot";
      dot.setAttribute("role", "tab");
      dot.setAttribute("aria-label", `Go to step ${i + 1} of ${total}`);
      dot.addEventListener("click", () => { idx = i; render(); });
      dotsWrap.appendChild(dot);
    }

    function render() {
      track.style.transform = `translateX(-${idx * 100}%)`;
      backdrop.setAttribute("aria-labelledby", `obSlideTitle${idx}`);
      for (let i = 0; i < slides.length; i++) {
        slides[i].setAttribute("aria-hidden", i === idx ? "false" : "true");
      }
      const dots = dotsWrap.children;
      for (let i = 0; i < dots.length; i++) {
        const active = i === idx;
        dots[i].classList.toggle("active", active);
        dots[i].setAttribute("aria-selected", active ? "true" : "false");
      }
      backBtn.style.visibility = idx === 0 ? "hidden" : "visible";
      backBtn.disabled = idx === 0;
      skipBtn.style.visibility = idx === total - 1 ? "hidden" : "visible";
      skipBtn.style.pointerEvents = idx === total - 1 ? "none" : "auto";
      skipBtn.tabIndex = idx === total - 1 ? -1 : 0;
      nextBtn.textContent = idx === total - 1 ? "Get started" : "Next";
    }

    backdrop._goTo = (step) => {
      idx = Math.max(0, Math.min(total - 1, step));
      render();
    };

    backBtn.addEventListener("click", () => {
      if (idx > 0) { idx--; render(); }
    });
    nextBtn.addEventListener("click", () => {
      if (idx < total - 1) {
        idx++;
        render();
      } else {
        closeOnboarding("complete");
      }
    });
    skipBtn.addEventListener("click", () => closeOnboarding("skip"));
    closeBtn.addEventListener("click", () => closeOnboarding("close"));
    backdrop.addEventListener("click", (ev) => {
      if (ev.target === backdrop) closeOnboarding("close");
    });

    /* Touch swipe support */
    let touchStartX = null;
    viewport.addEventListener("touchstart", (ev) => {
      if (ev.touches && ev.touches.length === 1) touchStartX = ev.touches[0].clientX;
    }, { passive: true });
    viewport.addEventListener("touchend", (ev) => {
      if (touchStartX == null || !ev.changedTouches || !ev.changedTouches.length) return;
      const dx = ev.changedTouches[0].clientX - touchStartX;
      touchStartX = null;
      if (Math.abs(dx) < 42) return;
      if (dx < 0 && idx < total - 1) { idx++; render(); }
      else if (dx > 0 && idx > 0) { idx--; render(); }
    }, { passive: true });

    onboardingKeyHandler = (ev) => {
      if (!onboardingModalEl) return;
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeOnboarding("close");
      } else if (ev.key === "ArrowRight") {
        if (idx < total - 1) { ev.preventDefault(); idx++; render(); }
      } else if (ev.key === "ArrowLeft") {
        if (idx > 0) { ev.preventDefault(); idx--; render(); }
      } else if (ev.key === "Tab") {
        const focusables = Array.from(
          backdrop.querySelectorAll('button:not(:disabled):not([tabindex="-1"])')
        ).filter((el) => el.style.visibility !== "hidden");
        if (focusables.length > 0) {
          const first = focusables[0];
          const last = focusables[focusables.length - 1];
          if (ev.shiftKey && document.activeElement === first) {
            ev.preventDefault();
            last.focus();
          } else if (!ev.shiftKey && document.activeElement === last) {
            ev.preventDefault();
            first.focus();
          }
        }
      }
    };
    document.addEventListener("keydown", onboardingKeyHandler, true);

    render();
    requestAnimationFrame(() => {
      if (onboardingModalEl === backdrop) {
        backdrop.classList.add("open");
        try { nextBtn.focus({ preventScroll: true }); } catch (_) {}
      }
    });
  }

  function updateOnboardingMeta(opts) {
    if (!onboardingModalEl || !opts) return;
    if (opts.maxWorlds != null) {
      const mw = onboardingModalEl.querySelector("#obMaxWorlds");
      if (mw) mw.textContent = String(Math.max(1, Number(opts.maxWorlds) || 12));
    }
    if (opts.host) {
      const sa = onboardingModalEl.querySelector("#obSampleAddr");
      if (sa) sa.textContent = resolveOnboardingSampleHost(opts.host);
    }
  }

  function initOnboarding(opts) {
    const cfg = opts || {};
    let forceShow = false;
    try {
      const q = new URLSearchParams(window.location.search || "");
      forceShow = q.get("tour") === "1" || q.get("onboarding") === "1";
    } catch (_) {}
    if (forceShow || (cfg.autoShow !== false && !hasSeenOnboarding())) {
      openOnboarding(cfg);
    }
  }

  /* =========================================================================
     Global Feedback Button & Modal (auto-mounted on every Mauve screen)
     ========================================================================= */
  let feedbackModalEl = null;
  let feedbackKeyHandler = null;
  let feedbackPasteHandler = null;
  let feedbackCooldownTimer = null;
  let feedbackLimits = {
    max_text_len: 2000,
    max_images_per_post: 3,
    max_images_total: 10,
    max_image_bytes: 2 * 1024 * 1024,
    used_images: 0,
    remaining_images: 10,
    burst_max: 2,
    burst_window_sec: 600,
    remaining_burst: 2,
    daily_max: 6,
    remaining_daily: 6,
    retry_after_sec: 0,
  };
  let feedbackCooldownUntilMs = 0;

  function formatCountdown(sec) {
    const s = Math.max(0, Math.ceil(sec));
    if (s < 60) return `${s}s`;
    const m = Math.floor(s / 60);
    const rem = s % 60;
    if (m < 60) return rem > 0 ? `${m}m ${rem}s` : `${m}m`;
    const h = Math.floor(m / 60);
    const rm = m % 60;
    return rm > 0 ? `${h}h ${rm}m` : `${h}h`;
  }

  function currentPageContext() {
    let page = "/";
    let world = "";
    try {
      const path = window.location.pathname || "/";
      const search = window.location.search || "";
      page = (path + search).slice(0, 200);
      const q = new URLSearchParams(search);
      world = (q.get("world") || "").trim().slice(0, 64);
    } catch (_) {}
    return { page, world };
  }

  function fileToDataUrl(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result || ""));
      reader.onerror = () => reject(new Error("Could not read file."));
      reader.readAsDataURL(file);
    });
  }

  function estimateDataUrlBytes(dataUrl) {
    const comma = dataUrl.indexOf(",");
    if (comma < 0) return dataUrl.length;
    return Math.floor(((dataUrl.length - comma - 1) * 3) / 4);
  }

  async function compressImageFile(file, maxBytes) {
    const allowedMimes = ["image/png", "image/jpeg", "image/webp", "image/gif"];
    const mime = String(file.type || "").toLowerCase();
    if (mime && !allowedMimes.includes(mime)) {
      throw new Error("Only PNG, JPEG, WebP, and GIF images are supported.");
    }
    const rawUrl = await fileToDataUrl(file);
    if (!rawUrl.startsWith("data:image/")) {
      throw new Error("File is not a valid image.");
    }
    // Preserve animated GIFs directly when within size cap
    if (mime === "image/gif") {
      if (estimateDataUrlBytes(rawUrl) <= maxBytes) {
        return { name: file.name || "image.gif", data_url: rawUrl, size: estimateDataUrlBytes(rawUrl) };
      }
      throw new Error(`GIF is too large (max ${Math.round(maxBytes / (1024 * 1024))} MB).`);
    }

    // Load into Image so we can downscale large screenshots / phone photos cleanly
    const img = await new Promise((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () => reject(new Error("Could not decode image."));
      el.src = rawUrl;
    });

    const maxDim = 1600;
    const rawSize = estimateDataUrlBytes(rawUrl);
    if (img.naturalWidth <= maxDim && img.naturalHeight <= maxDim && rawSize <= Math.min(maxBytes, 600 * 1024)) {
      return { name: file.name || "screenshot.png", data_url: rawUrl, size: rawSize };
    }

    const scale = Math.min(1, maxDim / Math.max(img.naturalWidth || 1, img.naturalHeight || 1));
    const w = Math.max(1, Math.round((img.naturalWidth || 1) * scale));
    const h = Math.max(1, Math.round((img.naturalHeight || 1) * scale));
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    ctx.drawImage(img, 0, 0, w, h);

    const qualities = [0.84, 0.72, 0.56];
    for (const q of qualities) {
      let out = canvas.toDataURL("image/webp", q);
      if (!out.startsWith("data:image/webp")) {
        out = canvas.toDataURL("image/jpeg", q);
      }
      const sz = estimateDataUrlBytes(out);
      if (sz <= maxBytes) {
        return { name: file.name || "screenshot.webp", data_url: out, size: sz };
      }
    }
    throw new Error(`Image is still larger than ${Math.round(maxBytes / (1024 * 1024))} MB after compression.`);
  }

  function closeFeedback() {
    if (feedbackCooldownTimer) {
      clearInterval(feedbackCooldownTimer);
      feedbackCooldownTimer = null;
    }
    if (feedbackKeyHandler) {
      document.removeEventListener("keydown", feedbackKeyHandler, true);
      feedbackKeyHandler = null;
    }
    if (feedbackPasteHandler) {
      document.removeEventListener("paste", feedbackPasteHandler, true);
      feedbackPasteHandler = null;
    }
    if (!feedbackModalEl) return;
    const el = feedbackModalEl;
    feedbackModalEl = null;
    el.classList.remove("open");
    setTimeout(() => { if (el.parentNode) el.parentNode.removeChild(el); }, 180);
  }

  function openFeedback() {
    if (feedbackModalEl) return;
    const ctx = currentPageContext();
    let selectedCategory = "bug";
    let attachedImages = []; // [{name, data_url, size}]
    let submitting = false;

    const backdrop = document.createElement("div");
    backdrop.id = "mauveFeedbackBackdrop";
    backdrop.className = "fb-backdrop";
    backdrop.setAttribute("role", "dialog");
    backdrop.setAttribute("aria-modal", "true");
    backdrop.setAttribute("aria-labelledby", "fbModalTitle");

    backdrop.innerHTML = `
      <div class="fb-dialog">
        <div class="fb-head">
          <div>
            <h2 id="fbModalTitle" class="fb-title">Send Feedback</h2>
            <div class="fb-sub">Report a bug, terrain glitch, or idea — screenshots welcome!</div>
          </div>
          <button type="button" class="fb-close" id="fbCloseBtn" aria-label="Close feedback dialog">${iconSvg("x")}</button>
        </div>

        <div id="fbFormView">
          <div class="fb-cats" role="radiogroup" aria-label="Feedback category">
            <button type="button" class="fb-cat active" data-cat="bug">Bug</button>
            <button type="button" class="fb-cat" data-cat="idea">Idea</button>
            <button type="button" class="fb-cat" data-cat="terrain">Terrain</button>
            <button type="button" class="fb-cat" data-cat="other">Other</button>
          </div>

          <div class="fb-field">
            <div class="fb-label-row">
              <label for="fbMessage">What happened or what would you like to see?</label>
              <span id="fbCharCounter" class="fb-counter">0 / 2000</span>
            </div>
            <textarea id="fbMessage" class="fb-textarea" maxlength="2000" placeholder="Describe the issue or suggestion..."></textarea>
          </div>

          <div class="fb-field">
            <div class="fb-label-row">
              <label for="fbFileInput">Screenshots (optional)</label>
              <span id="fbImgQuota" class="fb-counter">0 / 3 attached</span>
            </div>
            <div id="fbDropzone" class="fb-dropzone" tabindex="0" role="button" aria-label="Attach images">
              <input id="fbFileInput" type="file" accept="image/png,image/jpeg,image/webp,image/gif" multiple hidden />
              <div class="fb-dropzone-text">
                ${iconSvg("camera")}
                <span>Click to pick images, drag &amp; drop, or paste a screenshot</span>
              </div>
              <div id="fbDropSub" class="fb-dropzone-sub">Up to 3 images &middot; PNG, JPEG, WebP, GIF</div>
            </div>
            <div id="fbThumbs" class="fb-thumbs hidden"></div>
          </div>

          <div class="fb-field">
            <div class="fb-label-row">
              <label for="fbContact">Contact (optional)</label>
              <span class="fb-counter">Discord / IGN / email</span>
            </div>
            <input id="fbContact" class="fb-input" type="text" maxlength="100" placeholder="Only if you want a reply" />
          </div>

          <div id="fbStatus" class="fb-status hidden"></div>

          <div class="fb-foot">
            <div class="fb-context" title="${escapeHtml(ctx.page)}">
              Page: ${escapeHtml(ctx.page)}${ctx.world ? ` · World: ${escapeHtml(ctx.world)}` : ""}
            </div>
            <div class="fb-actions">
              <button type="button" class="secondary btn-sm" id="fbCancelBtn">Cancel</button>
              <button type="button" class="primary btn-sm" id="fbSubmitBtn">Send Feedback</button>
            </div>
          </div>
        </div>

        <div id="fbDoneView" class="hidden" style="text-align:center;padding:18px 8px 6px;">
          <div style="margin-bottom:10px;"><span class="brand-mark" style="width:42px;height:42px;border-radius:11px;">${brandMarkSvg("doodle")}</span></div>
          <h3 class="fb-title" style="font-size:22px;margin-bottom:6px;">Thanks for the feedback!</h3>
          <p class="muted" style="font-size:13px;margin:0 0 16px;">Your note has been saved for the server owner to review.</p>
          <button type="button" class="primary btn-sm" id="fbDoneCloseBtn">Done</button>
        </div>
      </div>
    `;

    document.body.appendChild(backdrop);
    feedbackModalEl = backdrop;

    const msgEl = backdrop.querySelector("#fbMessage");
    const counterEl = backdrop.querySelector("#fbCharCounter");
    const contactEl = backdrop.querySelector("#fbContact");
    const dropzoneEl = backdrop.querySelector("#fbDropzone");
    const fileInputEl = backdrop.querySelector("#fbFileInput");
    const thumbsEl = backdrop.querySelector("#fbThumbs");
    const imgQuotaEl = backdrop.querySelector("#fbImgQuota");
    const dropSubEl = backdrop.querySelector("#fbDropSub");
    const statusEl = backdrop.querySelector("#fbStatus");
    const submitBtn = backdrop.querySelector("#fbSubmitBtn");
    const cancelBtn = backdrop.querySelector("#fbCancelBtn");
    const closeBtn = backdrop.querySelector("#fbCloseBtn");
    const doneCloseBtn = backdrop.querySelector("#fbDoneCloseBtn");
    const formView = backdrop.querySelector("#fbFormView");
    const doneView = backdrop.querySelector("#fbDoneView");

    function setStatus(kind, text) {
      if (!text) {
        statusEl.className = "fb-status hidden";
        statusEl.textContent = "";
        return;
      }
      statusEl.className = `fb-status ${kind}`;
      statusEl.textContent = text;
    }

    function maxAttachableNow() {
      const perPost = Math.max(0, Number(feedbackLimits.max_images_per_post) || 3);
      const remTotal = Math.max(0, Number(feedbackLimits.remaining_images ?? 10));
      return Math.min(perPost, remTotal);
    }

    function remainingCooldownSec() {
      return Math.max(0, Math.ceil((feedbackCooldownUntilMs - Date.now()) / 1000));
    }

    function renderQuotaAndState() {
      const maxLen = Math.max(100, Number(feedbackLimits.max_text_len) || 2000);
      msgEl.maxLength = maxLen;
      counterEl.textContent = `${msgEl.value.length} / ${maxLen}`;

      const perPost = Math.max(0, Number(feedbackLimits.max_images_per_post) || 3);
      const maxTotal = Math.max(0, Number(feedbackLimits.max_images_total) || 10);
      const remTotal = Math.max(0, Number(feedbackLimits.remaining_images ?? maxTotal));
      const allowedHere = maxAttachableNow();

      imgQuotaEl.textContent = `${attachedImages.length} / ${perPost} attached · ${remTotal} total left`;
      const noSlotsLeft = remTotal <= 0 || attachedImages.length >= allowedHere;
      dropzoneEl.classList.toggle("disabled", noSlotsLeft);
      if (remTotal <= 0) {
        dropSubEl.textContent = `Image upload limit (${maxTotal} total) reached — text-only feedback still works.`;
      } else {
        dropSubEl.textContent = `Up to ${allowedHere} image${allowedHere === 1 ? "" : "s"} this post · ${remTotal}/${maxTotal} total left`;
      }

      const cd = remainingCooldownSec();
      if (cd > 0) {
        submitBtn.disabled = true;
        submitBtn.textContent = `Wait ${formatCountdown(cd)}`;
        setStatus("info", `Rate limit active — please wait ${formatCountdown(cd)} before sending another submission.`);
      } else {
        submitBtn.disabled = submitting;
        submitBtn.textContent = submitting ? "Sending..." : "Send Feedback";
        if (statusEl.classList.contains("info") && statusEl.textContent.startsWith("Rate limit active")) {
          setStatus("", "");
        }
      }
    }

    function renderThumbs() {
      if (!attachedImages.length) {
        thumbsEl.classList.add("hidden");
        thumbsEl.innerHTML = "";
        renderQuotaAndState();
        return;
      }
      thumbsEl.classList.remove("hidden");
      thumbsEl.innerHTML = attachedImages.map((img, i) => {
        const safeSrc = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(String(img.data_url || ""))
          ? img.data_url : "";
        return `
        <div class="fb-thumb">
          <img src="${escapeHtml(safeSrc)}" alt="${escapeHtml(img.name)}" />
          <button type="button" class="fb-thumb-rm" data-idx="${i}" aria-label="Remove image">&times;</button>
          <div class="fb-thumb-meta">${escapeHtml(img.name)} (${Math.max(1, Math.round(img.size / 1024))} KB)</div>
        </div>
      `;
      }).join("");
      thumbsEl.querySelectorAll(".fb-thumb-rm").forEach((btn) => {
        btn.addEventListener("click", () => {
          const i = Number(btn.dataset.idx);
          if (i >= 0 && i < attachedImages.length) {
            attachedImages.splice(i, 1);
            renderThumbs();
          }
        });
      });
      renderQuotaAndState();
    }

    async function addFiles(fileList) {
      if (!fileList || !fileList.length) return;
      const allowedHere = maxAttachableNow();
      if (allowedHere <= 0) {
        setStatus("err", "You've reached the maximum total image uploads across all feedback. You can still submit text-only feedback.");
        return;
      }
      setStatus("", "");
      const maxBytes = Number(feedbackLimits.max_image_bytes) || (2 * 1024 * 1024);
      for (const file of Array.from(fileList)) {
        if (attachedImages.length >= allowedHere) {
          setStatus("err", `You can attach up to ${allowedHere} image${allowedHere === 1 ? "" : "s"} right now.`);
          break;
        }
        try {
          const processed = await compressImageFile(file, maxBytes);
          attachedImages.push(processed);
        } catch (err) {
          setStatus("err", err && err.message ? err.message : "Could not attach image.");
        }
      }
      renderThumbs();
    }

    function applyLimits(lim) {
      if (!lim || typeof lim !== "object") return;
      feedbackLimits = Object.assign({}, feedbackLimits, lim);
      const retrySec = Number(lim.retry_after_sec) || 0;
      feedbackCooldownUntilMs = retrySec > 0 ? (Date.now() + retrySec * 1000) : 0;
      renderQuotaAndState();
    }

    backdrop.querySelectorAll(".fb-cat").forEach((btn) => {
      btn.addEventListener("click", () => {
        selectedCategory = btn.dataset.cat || "other";
        backdrop.querySelectorAll(".fb-cat").forEach((b) => b.classList.toggle("active", b === btn));
      });
    });

    msgEl.addEventListener("input", renderQuotaAndState);

    dropzoneEl.addEventListener("click", () => {
      if (dropzoneEl.classList.contains("disabled")) return;
      fileInputEl.click();
    });
    dropzoneEl.addEventListener("keydown", (ev) => {
      if ((ev.key === "Enter" || ev.key === " ") && !dropzoneEl.classList.contains("disabled")) {
        ev.preventDefault();
        fileInputEl.click();
      }
    });
    fileInputEl.addEventListener("change", () => {
      addFiles(fileInputEl.files);
      fileInputEl.value = "";
    });
    dropzoneEl.addEventListener("dragover", (ev) => {
      ev.preventDefault();
      if (!dropzoneEl.classList.contains("disabled")) dropzoneEl.classList.add("drag");
    });
    dropzoneEl.addEventListener("dragleave", () => dropzoneEl.classList.remove("drag"));
    dropzoneEl.addEventListener("drop", (ev) => {
      ev.preventDefault();
      dropzoneEl.classList.remove("drag");
      if (!dropzoneEl.classList.contains("disabled") && ev.dataTransfer && ev.dataTransfer.files) {
        addFiles(ev.dataTransfer.files);
      }
    });

    feedbackPasteHandler = (ev) => {
      if (!feedbackModalEl || !ev.clipboardData || !ev.clipboardData.items) return;
      const imgs = [];
      for (const item of Array.from(ev.clipboardData.items)) {
        if (item.kind === "file" && item.type && item.type.startsWith("image/")) {
          const f = item.getAsFile();
          if (f) imgs.push(f);
        }
      }
      if (imgs.length) {
        ev.preventDefault();
        addFiles(imgs);
      }
    };
    document.addEventListener("paste", feedbackPasteHandler, true);

    submitBtn.addEventListener("click", async () => {
      if (submitting || remainingCooldownSec() > 0) return;
      const text = msgEl.value.trim();
      if (text.length < 3) {
        setStatus("err", "Please write at least 3 characters before sending.");
        msgEl.focus();
        return;
      }
      submitting = true;
      setStatus("", "");
      renderQuotaAndState();
      try {
        const res = await fetch("/api/feedback", {
          method: "POST",
          credentials: "same-origin",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            category: selectedCategory,
            message: text,
            contact: contactEl.value.trim(),
            page: ctx.page,
            world: ctx.world,
            images: attachedImages.map((im) => ({ name: im.name, data_url: im.data_url })),
          }),
        });
        const data = await res.json().catch(() => ({ ok: false, error: `HTTP ${res.status}` }));
        if (data && data.limits) applyLimits(data.limits);
        if (!res.ok || !data.ok) {
          if (data && data.retry_after_sec > 0) {
            feedbackCooldownUntilMs = Date.now() + Number(data.retry_after_sec) * 1000;
          }
          setStatus("err", (data && data.error) || `Could not send feedback (HTTP ${res.status}).`);
          return;
        }
        formView.classList.add("hidden");
        doneView.classList.remove("hidden");
      } catch (err) {
        setStatus("err", "Network error while sending feedback. Please try again.");
      } finally {
        submitting = false;
        renderQuotaAndState();
      }
    });

    closeBtn.addEventListener("click", closeFeedback);
    cancelBtn.addEventListener("click", closeFeedback);
    doneCloseBtn.addEventListener("click", closeFeedback);
    backdrop.addEventListener("click", (ev) => {
      if (ev.target === backdrop) closeFeedback();
    });

    feedbackKeyHandler = (ev) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeFeedback();
      }
    };
    document.addEventListener("keydown", feedbackKeyHandler, true);

    feedbackCooldownTimer = setInterval(() => {
      if (!feedbackModalEl) return;
      if (feedbackCooldownUntilMs > 0) renderQuotaAndState();
    }, 1000);

    renderQuotaAndState();
    fetch("/api/feedback/limits", { credentials: "same-origin" })
      .then((r) => (r.ok ? r.json() : null))
      .then((lim) => { if (feedbackModalEl === backdrop && lim && lim.ok) applyLimits(lim); })
      .catch(() => {});

    requestAnimationFrame(() => {
      if (feedbackModalEl === backdrop) {
        backdrop.classList.add("open");
        try { msgEl.focus({ preventScroll: true }); } catch (_) {}
      }
    });
  }

  function mountFeedbackButton() {
    if (typeof document === "undefined" || !document.body) return;
    if (document.getElementById("mauveFeedbackFab")) return;
    const btn = document.createElement("button");
    btn.id = "mauveFeedbackFab";
    btn.type = "button";
    btn.className = "fb-fab";
    btn.setAttribute("aria-label", "Send feedback");
    btn.innerHTML = `${iconSvg("message")}<span>Feedback</span>`;
    btn.addEventListener("click", openFeedback);
    document.body.appendChild(btn);
  }

  if (typeof document !== "undefined") {
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", mountFeedbackButton, { once: true });
    } else {
      mountFeedbackButton();
    }
  }

  global.MauveUI = {
    iconSvg,
    doodleSvg,
    brandMarkSvg,
    escapeHtml,
    isSafeHttpUrl,
    makeQrSvg,
    isLightTheme,
    drawBrandCube,
    drawUnexploredFog,
    isFogAnimated,
    setFogAnimated,
    toggleFogAnimated,
    applyTheme,
    toggleColorTheme,
    initTheme,
    copyToClipboard,
    hasSeenOnboarding,
    markOnboardingSeen,
    openOnboarding,
    closeOnboarding,
    updateOnboardingMeta,
    initOnboarding,
    openFeedback,
    closeFeedback,
  };
  global.toggleColorTheme = toggleColorTheme;
})(window);
