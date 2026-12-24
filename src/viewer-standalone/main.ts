// Visualizzatore autonomo per i pacchetti HTML esportati: funziona aprendo index.html con un
// doppio clic (file://), senza Internet. Il panorama arriva da pano-data.js come data URL.
import { PanoViewer, type Crop, type View } from '../renderer/viewer/PanoViewer';

interface PanoData { title: string; src: string; crop: Crop; view?: View; generator?: string }

const CSS = `
.dss-root{position:absolute;inset:0;overflow:hidden;background:#000;font:14px/1.4 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif;color:#eef1f4;user-select:none}
.dss-bar{position:absolute;left:50%;bottom:20px;transform:translateX(-50%);display:flex;gap:6px;padding:6px;border-radius:14px;background:rgba(18,20,24,.72);backdrop-filter:blur(12px);-webkit-backdrop-filter:blur(12px);box-shadow:0 8px 30px rgba(0,0,0,.35)}
.dss-bar button{width:40px;height:40px;border:0;border-radius:10px;background:transparent;color:inherit;cursor:pointer;display:grid;place-items:center}
.dss-bar button:hover{background:rgba(255,255,255,.12)}
.dss-bar button.on{background:rgba(64,156,255,.35)}
.dss-bar svg{width:20px;height:20px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.dss-title{position:absolute;left:20px;top:16px;padding:8px 14px;border-radius:10px;background:rgba(18,20,24,.6);backdrop-filter:blur(10px);-webkit-backdrop-filter:blur(10px);font-weight:600}
.dss-hint{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);padding:12px 18px;border-radius:12px;background:rgba(18,20,24,.7);transition:opacity .6s;pointer-events:none;text-align:center}
.dss-msg{position:absolute;inset:0;display:grid;place-items:center;text-align:center;padding:24px}
`;

const ICON: Record<string, string> = {
  zoomIn: '<circle cx="11" cy="11" r="7"/><path d="M11 8v6M8 11h6M20 20l-4-4"/>',
  zoomOut: '<circle cx="11" cy="11" r="7"/><path d="M8 11h6M20 20l-4-4"/>',
  rotate: '<path d="M20 12a8 8 0 1 1-3-6.2"/><path d="M20 4v5h-5"/>',
  reset: '<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>',
  full: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
};

const it = (navigator.language || 'it').toLowerCase().startsWith('it');
const T = it
  ? { zoomIn: 'Ingrandisci', zoomOut: 'Riduci', rotate: 'Rotazione automatica', reset: 'Vista iniziale', full: 'Schermo intero', hint: 'Trascina per guardarti intorno · rotella o pizzico per lo zoom', webgl: 'Questo browser non supporta WebGL 2, necessario per la visualizzazione 360°.' }
  : { zoomIn: 'Zoom in', zoomOut: 'Zoom out', rotate: 'Auto-rotate', reset: 'Initial view', full: 'Full screen', hint: 'Drag to look around · scroll or pinch to zoom', webgl: 'This browser does not support WebGL 2, required for 360° viewing.' };

function mount(el: HTMLElement, data: PanoData) {
  const style = document.createElement('style');
  style.textContent = CSS;
  document.head.appendChild(style);
  const root = document.createElement('div');
  root.className = 'dss-root';
  el.appendChild(root);
  if (!document.createElement('canvas').getContext('webgl2')) {
    root.innerHTML = `<div class="dss-msg">${T.webgl}</div>`;
    return;
  }
  const stage = document.createElement('div');
  stage.style.cssText = 'position:absolute;inset:0';
  root.appendChild(stage);
  const viewer = new PanoViewer(stage, { autoRotateSpeed: 5 });
  viewer.setView(data.view ?? { yaw: 0, pitch: 0, fov: 90 }, true);
  viewer.load({ full: data.src }, data.crop);

  const title = document.createElement('div');
  title.className = 'dss-title';
  title.textContent = data.title;
  root.appendChild(title);
  const hint = document.createElement('div');
  hint.className = 'dss-hint';
  hint.textContent = T.hint;
  root.appendChild(hint);
  setTimeout(() => (hint.style.opacity = '0'), 3500);

  const bar = document.createElement('div');
  bar.className = 'dss-bar';
  const btn = (key: keyof typeof ICON, label: string, fn: (b: HTMLButtonElement) => void) => {
    const b = document.createElement('button');
    b.title = label;
    b.setAttribute('aria-label', label);
    b.innerHTML = `<svg viewBox="0 0 24 24">${ICON[key]}</svg>`;
    b.onclick = () => fn(b);
    bar.appendChild(b);
    return b;
  };
  btn('zoomIn', T.zoomIn, () => viewer.zoomBy(0.8));
  btn('zoomOut', T.zoomOut, () => viewer.zoomBy(1.25));
  const rot = btn('rotate', T.rotate, (b) => { viewer.setAutoRotate(!viewer.isAutoRotating()); b.classList.toggle('on', viewer.isAutoRotating()); });
  btn('reset', T.reset, () => viewer.resetView());
  const toggleFull = () => {
    const d: any = document;
    if (d.fullscreenElement || d.webkitFullscreenElement) (d.exitFullscreen || d.webkitExitFullscreen).call(d);
    else { const r: any = root; (r.requestFullscreen || r.webkitRequestFullscreen)?.call(r); }
  };
  btn('full', T.full, toggleFull);
  root.appendChild(bar);
  window.addEventListener('keydown', (e) => {
    if (e.key === 'f' || e.key === 'F') toggleFull();
    if (e.key === ' ') { e.preventDefault(); rot.click(); }
  });
}

(window as any).DSSViewer = { mount };
