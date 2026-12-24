// Mappa equirettangolare della copertura: impronte degli scatti, zone mancanti, cielo da ricostruire.
import { useEffect, useRef } from 'react';
import type { Coverage, Footprint } from '../types';

export function CoverageMap({ footprints, coverage, highlight }: { footprints: Footprint[]; coverage?: Coverage; highlight?: string | null }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const dpr = window.devicePixelRatio || 1;
    const W = c.clientWidth * dpr, H = W / 2;
    c.width = W; c.height = H;
    const g = c.getContext('2d')!;
    const X = (lon: number) => ((lon + 180) / 360) * W;
    const Y = (lat: number) => ((90 - lat) / 180) * H;
    g.fillStyle = '#0b0d10'; g.fillRect(0, 0, W, H);
    // griglia
    g.strokeStyle = 'rgba(255,255,255,0.06)'; g.lineWidth = 1;
    for (let lon = -180; lon <= 180; lon += 45) { g.beginPath(); g.moveTo(X(lon), 0); g.lineTo(X(lon), H); g.stroke(); }
    for (let lat = -60; lat <= 60; lat += 30) { g.beginPath(); g.moveTo(0, Y(lat)); g.lineTo(W, Y(lat)); g.stroke(); }
    g.strokeStyle = 'rgba(255,255,255,0.18)'; g.beginPath(); g.moveTo(0, Y(0)); g.lineTo(W, Y(0)); g.stroke();
    if (coverage?.skyFillFrom != null) {
      g.fillStyle = 'rgba(124,192,255,0.10)'; g.fillRect(0, 0, W, Y(coverage.skyFillFrom));
    }
    // impronte (spezzate quando attraversano ±180°)
    footprints.forEach((f, i) => {
      const hue = (i * 47) % 360;
      const hi = highlight === f.file;
      g.fillStyle = `hsla(${hue},70%,60%,${hi ? 0.45 : 0.16})`;
      g.strokeStyle = `hsla(${hue},80%,70%,${hi ? 1 : 0.65})`;
      g.lineWidth = (hi ? 2.5 : 1.2) * dpr;
      for (const shift of [-360, 0, 360]) {
        g.beginPath();
        let prev: number | null = null, off = 0;
        f.outline.forEach(([lon, lat], k) => {
          if (prev !== null && Math.abs(lon - prev) > 180) off += lon < prev ? 360 : -360;
          prev = lon;
          const x = X(lon + off + shift), y = Y(lat);
          k ? g.lineTo(x, y) : g.moveTo(x, y);
        });
        g.closePath(); g.fill(); g.stroke();
      }
    });
    // lacune
    coverage?.gaps.forEach((gap) => {
      const r = Math.max(8 * dpr, Math.sqrt(gap.areaDeg2) / 360 * W);
      g.strokeStyle = '#ff6b6b'; g.lineWidth = 2 * dpr; g.setLineDash([5 * dpr, 4 * dpr]);
      g.beginPath(); g.arc(X(gap.yaw), Y(gap.pitch), r, 0, Math.PI * 2); g.stroke(); g.setLineDash([]);
    });
    g.fillStyle = 'rgba(255,255,255,0.4)'; g.font = `${10 * dpr}px system-ui`;
    g.fillText('N', X(0) + 3 * dpr, 12 * dpr); g.fillText('E', X(90) + 3 * dpr, 12 * dpr); g.fillText('S', X(180) - 10 * dpr, 12 * dpr); g.fillText('W', X(-90) + 3 * dpr, 12 * dpr);
  }, [footprints, coverage, highlight]);
  return <canvas ref={ref} className="coverage-map" />;
}
