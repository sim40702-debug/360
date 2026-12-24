// Visualizzatore sferico 360° basato su Three.js (WebGL2).
// Un quad a schermo intero proietta ogni pixel sulla sfera nello shader: proiezione esatta,
// nessuna distorsione ai poli, supporto ai panorami ritagliati (GPano) e alle immagini oltre il
// limite delle texture (suddivise in riquadri). Usato sia nell'app sia nel pacchetto HTML offline.
import * as THREE from 'three';
import { FRAGMENT, VERTEX, MAX_TILES } from './shader';

export interface Crop { fullW: number; fullH: number; cropW: number; cropH: number; left: number; top: number }
export interface Edits { yaw: number; pitch: number; roll: number; exposure: number; contrast: number; saturation: number }
export interface View { yaw: number; pitch: number; fov: number }

export interface ViewerOptions {
  sensitivity?: number;
  invertDrag?: boolean;
  autoRotateSpeed?: number; // gradi/secondo
  onViewChange?: (v: View) => void;
  onLoadState?: (s: 'loading' | 'preview' | 'full' | 'error', info?: string) => void;
}

const MIN_FOV = 25;
const MAX_FOV = 120;
const DEG = Math.PI / 180;
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const wrap180 = (a: number) => ((((a + 180) % 360) + 360) % 360) - 180;

/** Matrice M (sorgente = M · vista) identica a equirect::rotation_matrix in Rust. */
export function rotationMatrix(e: Edits): THREE.Matrix3 {
  const [sy, cy] = [Math.sin(e.yaw * DEG), Math.cos(e.yaw * DEG)];
  const [sp, cp] = [Math.sin(e.pitch * DEG), Math.cos(e.pitch * DEG)];
  const [sr, cr] = [Math.sin(e.roll * DEG), Math.cos(e.roll * DEG)];
  const ry = new THREE.Matrix3().set(cy, 0, sy, 0, 1, 0, -sy, 0, cy);
  const rx = new THREE.Matrix3().set(1, 0, 0, 0, cp, -sp, 0, sp, cp);
  const rz = new THREE.Matrix3().set(cr, -sr, 0, sr, cr, 0, 0, 0, 1);
  return ry.multiply(rx).multiply(rz);
}

export class PanoViewer {
  readonly el: HTMLElement;
  private renderer: THREE.WebGLRenderer;
  private scene = new THREE.Scene();
  private camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  private material: THREE.RawShaderMaterial;
  private textures: THREE.Texture[] = [];
  private placeholder: THREE.DataTexture;
  private view: View = { yaw: 0, pitch: 0, fov: 90 };
  private initial: View = { yaw: 0, pitch: 0, fov: 90 };
  private vel = { yaw: 0, pitch: 0 };
  private dragging = false;
  private pointers = new Map<number, { x: number; y: number }>();
  private pinchDist = 0;
  private lastInteraction = 0;
  private autoRotate = false;
  private dirty = true;
  private raf = 0;
  private lastT = 0;
  private loadToken = 0;
  private disposed = false;
  private ro: ResizeObserver;
  opts: Required<Omit<ViewerOptions, 'onViewChange' | 'onLoadState'>> & ViewerOptions;

  constructor(container: HTMLElement, opts: ViewerOptions = {}) {
    this.el = container;
    this.opts = { sensitivity: 1, invertDrag: false, autoRotateSpeed: 6, ...opts };
    this.renderer = new THREE.WebGLRenderer({ antialias: false, alpha: false, powerPreference: 'high-performance', preserveDrawingBuffer: false });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.renderer.outputColorSpace = THREE.LinearSRGBColorSpace; // i valori passano invariati: regolazioni come in Rust
    this.renderer.setClearColor(0x000000, 1);
    const canvas = this.renderer.domElement;
    canvas.style.cssText = 'display:block;width:100%;height:100%;touch-action:none;outline:none;cursor:grab';
    canvas.tabIndex = 0;
    container.appendChild(canvas);
    this.placeholder = new THREE.DataTexture(new Uint8Array([12, 14, 18, 255]), 1, 1);
    this.placeholder.needsUpdate = true;
    const uniforms: Record<string, THREE.IUniform> = {
      uYaw: { value: 0 }, uPitch: { value: 0 }, uTanHalf: { value: 1 }, uAspect: { value: 1 },
      uRot: { value: new THREE.Matrix3() },
      uCrop: { value: new THREE.Vector4(0, 0, 1, 1) }, uWrap: { value: 1 },
      uGrid: { value: new THREE.Vector2(1, 1) },
      uExposure: { value: 0 }, uContrast: { value: 0 }, uSaturation: { value: 0 }, uHasImage: { value: 0 },
    };
    for (let i = 0; i < MAX_TILES; i++) uniforms['uTex' + i] = { value: this.placeholder };
    this.material = new THREE.RawShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: VERTEX, fragmentShader: FRAGMENT, uniforms, depthTest: false, depthWrite: false });
    this.scene.add(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), this.material));
    this.bindEvents(canvas);
    this.ro = new ResizeObserver(() => this.resize());
    this.ro.observe(container);
    this.resize();
    this.raf = requestAnimationFrame(this.loop);
  }

  // ------------------------------------------------------------------ caricamento progressivo

  /** Carica prima l'anteprima (rapida), poi l'immagine a piena risoluzione. */
  async load(sources: { preview?: string; full: string }, crop: Crop): Promise<void> {
    const token = ++this.loadToken;
    this.opts.onLoadState?.('loading');
    this.setCrop(crop);
    try {
      if (sources.preview) {
        const b = await this.decode(sources.preview);
        if (token !== this.loadToken) return b.close();
        this.setImage([b], 1, 1);
        this.opts.onLoadState?.('preview');
      }
      const full = await this.decode(sources.full);
      if (token !== this.loadToken) return full.close();
      await this.setTiled(full, token);
      this.opts.onLoadState?.('full');
    } catch (e) {
      if (token === this.loadToken) this.opts.onLoadState?.('error', String(e));
    }
  }

  private async decode(url: string): Promise<ImageBitmap> {
    if (url.startsWith('data:')) {
      const img = new Image();
      img.decoding = 'async';
      img.src = url;
      await img.decode();
      return createImageBitmap(img);
    }
    const r = await fetch(url);
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    return createImageBitmap(await r.blob());
  }

  private async setTiled(bmp: ImageBitmap, token: number) {
    const gl = this.renderer.getContext();
    const maxTex = Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE) as number, 8192);
    const cols = Math.ceil(bmp.width / maxTex);
    const rows = Math.ceil(bmp.height / maxTex);
    if (cols * rows > MAX_TILES) throw new Error('Immagine troppo grande per questa GPU');
    if (cols * rows === 1) return this.setImage([bmp], 1, 1);
    const tw = Math.ceil(bmp.width / cols), th = Math.ceil(bmp.height / rows);
    const tiles: ImageBitmap[] = [];
    for (let r = 0; r < rows; r++)
      for (let c = 0; c < cols; c++)
        tiles.push(await createImageBitmap(bmp, c * tw, r * th, Math.min(tw, bmp.width - c * tw), Math.min(th, bmp.height - r * th)));
    bmp.close();
    if (token !== this.loadToken) return tiles.forEach((t) => t.close());
    this.setImage(tiles, cols, rows);
  }

  private setImage(bitmaps: ImageBitmap[], cols: number, rows: number) {
    this.textures.forEach((t) => { t.dispose(); (t.image as ImageBitmap)?.close?.(); });
    const aniso = this.renderer.capabilities.getMaxAnisotropy();
    this.textures = bitmaps.map((b) => {
      const t = new THREE.Texture(b as any);
      t.flipY = false;
      t.colorSpace = THREE.NoColorSpace;
      t.generateMipmaps = true;
      t.minFilter = THREE.LinearMipmapLinearFilter;
      t.magFilter = THREE.LinearFilter;
      t.wrapS = THREE.ClampToEdgeWrapping;
      t.wrapT = THREE.ClampToEdgeWrapping;
      t.anisotropy = aniso;
      t.needsUpdate = true;
      return t;
    });
    const u = this.material.uniforms;
    for (let i = 0; i < MAX_TILES; i++) u['uTex' + i].value = this.textures[i] ?? this.placeholder;
    u.uGrid.value.set(cols, rows);
    u.uHasImage.value = 1;
    this.dirty = true;
  }

  setCrop(c: Crop) {
    this.material.uniforms.uCrop.value.set(c.left / c.fullW, c.top / c.fullH, c.cropW / c.fullW, c.cropH / c.fullH);
    this.material.uniforms.uWrap.value = c.cropW >= c.fullW ? 1 : 0;
    this.dirty = true;
  }

  // ------------------------------------------------------------------ vista e regolazioni

  setEdits(e: Edits) {
    const u = this.material.uniforms;
    u.uRot.value = rotationMatrix(e);
    u.uExposure.value = e.exposure;
    u.uContrast.value = e.contrast;
    u.uSaturation.value = e.saturation;
    this.dirty = true;
  }

  setView(v: View, asInitial = false) {
    this.view = { yaw: wrap180(v.yaw), pitch: clamp(v.pitch, -90, 90), fov: clamp(v.fov, MIN_FOV, MAX_FOV) };
    if (asInitial) this.initial = { ...this.view };
    this.vel = { yaw: 0, pitch: 0 };
    this.dirty = true;
    this.emitView();
  }
  getView(): View { return { ...this.view }; }
  resetView() { this.setView(this.initial); }
  setAutoRotate(on: boolean) { this.autoRotate = on; this.lastInteraction = 0; this.dirty = true; }
  isAutoRotating() { return this.autoRotate; }
  zoomBy(factor: number) { this.view.fov = clamp(this.view.fov * factor, MIN_FOV, MAX_FOV); this.dirty = true; this.emitView(); }
  pan(dyaw: number, dpitch: number) {
    this.view.yaw = wrap180(this.view.yaw + dyaw);
    this.view.pitch = clamp(this.view.pitch + dpitch, -90, 90);
    this.dirty = true;
    this.emitView();
  }

  private viewTimer = 0;
  private emitView() {
    if (!this.opts.onViewChange || this.viewTimer) return;
    this.viewTimer = window.setTimeout(() => { this.viewTimer = 0; this.opts.onViewChange?.(this.getView()); }, 60);
  }

  // ------------------------------------------------------------------ input

  private bindEvents(c: HTMLCanvasElement) {
    const degPerPx = () => (this.view.fov / Math.max(1, this.el.clientHeight)) * this.opts.sensitivity;
    c.addEventListener('pointerdown', (e) => {
      c.setPointerCapture(e.pointerId);
      this.pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
      this.dragging = true;
      this.vel = { yaw: 0, pitch: 0 };
      this.lastInteraction = performance.now();
      c.style.cursor = 'grabbing';
      c.focus();
      if (this.pointers.size === 2) this.pinchDist = this.pointerDistance();
    });
    c.addEventListener('pointermove', (e) => {
      const p = this.pointers.get(e.pointerId);
      if (!p) return;
      const dx = e.clientX - p.x, dy = e.clientY - p.y;
      p.x = e.clientX; p.y = e.clientY;
      if (this.pointers.size === 2) {
        const d = this.pointerDistance();
        if (this.pinchDist > 0 && d > 0) this.zoomBy(this.pinchDist / d);
        this.pinchDist = d;
        return;
      }
      const s = degPerPx() * (this.opts.invertDrag ? -1 : 1);
      this.pan(-dx * s, dy * s);
      this.vel = { yaw: -dx * s * 60, pitch: dy * s * 60 };
      this.lastInteraction = performance.now();
    });
    const up = (e: PointerEvent) => {
      this.pointers.delete(e.pointerId);
      if (this.pointers.size < 2) this.pinchDist = 0;
      if (this.pointers.size === 0) { this.dragging = false; c.style.cursor = 'grab'; }
    };
    c.addEventListener('pointerup', up);
    c.addEventListener('pointercancel', up);
    c.addEventListener('wheel', (e) => {
      e.preventDefault();
      this.lastInteraction = performance.now();
      const pixel = e.deltaMode === 0;
      const trackpadPan = !e.ctrlKey && pixel && (Math.abs(e.deltaX) > 0.5 || (Math.abs(e.deltaY) < 40 && !Number.isInteger(e.deltaY)));
      if (trackpadPan) {
        const s = degPerPx() * (this.opts.invertDrag ? -1 : 1);
        this.pan(e.deltaX * s, -e.deltaY * s);
      } else {
        const d = pixel ? e.deltaY : e.deltaY * 33;
        this.zoomBy(Math.exp(clamp(d, -200, 200) * (e.ctrlKey ? 0.01 : 0.0015)));
      }
    }, { passive: false });
    // pizzico su trackpad in Safari/WKWebView
    let gestureFov = 0;
    c.addEventListener('gesturestart', (e: any) => { e.preventDefault(); gestureFov = this.view.fov; });
    c.addEventListener('gesturechange', (e: any) => { e.preventDefault(); this.view.fov = clamp(gestureFov / e.scale, MIN_FOV, MAX_FOV); this.dirty = true; this.emitView(); });
    c.addEventListener('keydown', (e) => {
      const step = 5;
      const k = e.key;
      if (k === 'ArrowLeft') this.pan(-step, 0);
      else if (k === 'ArrowRight') this.pan(step, 0);
      else if (k === 'ArrowUp') this.pan(0, step);
      else if (k === 'ArrowDown') this.pan(0, -step);
      else if (k === '+' || k === '=') this.zoomBy(0.9);
      else if (k === '-' || k === '_') this.zoomBy(1.1);
      else if (k === '0') this.resetView();
      else return;
      e.preventDefault();
      this.lastInteraction = performance.now();
    });
  }

  private pointerDistance() {
    const [a, b] = [...this.pointers.values()];
    return a && b ? Math.hypot(a.x - b.x, a.y - b.y) : 0;
  }

  // ------------------------------------------------------------------ rendering

  private resize() {
    const w = Math.max(1, this.el.clientWidth), h = Math.max(1, this.el.clientHeight);
    this.renderer.setSize(w, h, false);
    this.dirty = true;
  }

  private loop = (t: number) => {
    if (this.disposed) return;
    const dt = this.lastT ? Math.min(0.1, (t - this.lastT) / 1000) : 0;
    this.lastT = t;
    if (!this.dragging && (Math.abs(this.vel.yaw) > 0.01 || Math.abs(this.vel.pitch) > 0.01)) {
      this.pan(this.vel.yaw * dt, this.vel.pitch * dt);
      const decay = Math.pow(0.04, dt);
      this.vel.yaw *= decay; this.vel.pitch *= decay;
    }
    if (this.autoRotate && !this.dragging && t - this.lastInteraction > 1500) {
      this.view.yaw = wrap180(this.view.yaw + this.opts.autoRotateSpeed * dt);
      this.dirty = true;
      this.emitView();
    }
    if (this.dirty) {
      this.dirty = false;
      const u = this.material.uniforms;
      const w = this.el.clientWidth || 1, h = this.el.clientHeight || 1;
      u.uYaw.value = this.view.yaw * DEG;
      u.uPitch.value = this.view.pitch * DEG;
      u.uTanHalf.value = Math.tan((this.view.fov * DEG) / 2);
      u.uAspect.value = w / h;
      this.renderer.render(this.scene, this.camera);
    }
    this.raf = requestAnimationFrame(this.loop);
  };

  /** Fotogramma corrente come PNG (per verifiche e anteprime). */
  snapshot(): string {
    this.renderer.render(this.scene, this.camera);
    return this.renderer.domElement.toDataURL('image/png');
  }

  dispose() {
    this.disposed = true;
    cancelAnimationFrame(this.raf);
    this.ro.disconnect();
    this.textures.forEach((t) => { t.dispose(); (t.image as ImageBitmap)?.close?.(); });
    this.placeholder.dispose();
    this.material.dispose();
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
