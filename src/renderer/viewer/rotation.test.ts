import { describe, expect, it } from 'vitest';
import { rotationMatrix } from './PanoViewer';

const mul = (m: number[], v: number[]) => [0, 1, 2].map((r) => m[r * 3] * v[0] + m[r * 3 + 1] * v[1] + m[r * 3 + 2] * v[2]);
const E = { yaw: 0, pitch: 0, roll: 0, exposure: 0, contrast: 0, saturation: 0 };

describe('rotationMatrix (deve coincidere con equirect.rs)', () => {
  it('identità senza rotazioni', () => {
    const m = Array.from(rotationMatrix(E).transpose().elements);
    [1, 0, 0, 0, 1, 0, 0, 0, 1].forEach((v, i) => expect(m[i]).toBeCloseTo(v, 9));
  });
  it('è ortonormale', () => {
    const m = Array.from(rotationMatrix({ ...E, yaw: 37, pitch: -12, roll: 5 }).transpose().elements);
    for (let a = 0; a < 3; a++) for (let b = 0; b < 3; b++) {
      const d = m[a * 3] * m[b * 3] + m[a * 3 + 1] * m[b * 3 + 1] + m[a * 3 + 2] * m[b * 3 + 2];
      expect(d).toBeCloseTo(a === b ? 1 : 0, 9);
    }
  });
  it('yaw 90° porta il nord (z) verso est (x)', () => {
    const v = mul(Array.from(rotationMatrix({ ...E, yaw: 90 }).transpose().elements), [0, 0, 1]);
    expect(v[0]).toBeCloseTo(1, 6);
    expect(v[1]).toBeCloseTo(0, 6);
  });
});
