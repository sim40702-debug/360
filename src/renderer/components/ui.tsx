// Componenti di base dell'interfaccia.
import { ReactNode, useEffect } from 'react';
import { Icon } from './icons';

export function Toggle({ checked, onChange, label, hint, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; hint?: string; disabled?: boolean }) {
  return (
    <label className="toggle" style={disabled ? { opacity: 0.5, pointerEvents: 'none' } : undefined}>
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} disabled={disabled} />
      <span className="sw" />
      <span className="t"><b>{label}</b>{hint && <span>{hint}</span>}</span>
    </label>
  );
}

export function Slider({ label, value, min, max, step, onChange, format, onCommit }: { label: string; value: number; min: number; max: number; step: number; onChange: (v: number) => void; format?: (v: number) => string; onCommit?: () => void }) {
  return (
    <div className="slider">
      <label>{label}</label>
      <output>{format ? format(value) : value}</output>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} onPointerUp={onCommit} onDoubleClick={() => onChange(0 >= min && 0 <= max ? 0 : min)} />
    </div>
  );
}

export function Progress({ value, indeterminate }: { value: number; indeterminate?: boolean }) {
  return <div className={`progress${indeterminate ? ' indeterminate' : ''}`}><div style={{ width: `${Math.round(value * 100)}%` }} /></div>;
}

export function Modal({ title, children, onClose, actions }: { title: string; children: ReactNode; onClose: () => void; actions: ReactNode }) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, [onClose]);
  return (
    <div className="modal-back" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal" role="dialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        {children}
        <div className="actions">{actions}</div>
      </div>
    </div>
  );
}

export function Alert({ kind, children }: { kind: 'ok' | 'warn' | 'err'; children: ReactNode }) {
  return <div className={`alert ${kind}`}><Icon name={kind === 'ok' ? 'ok' : kind === 'warn' ? 'alert' : 'alert'} /><div>{children}</div></div>;
}

export function Seg<T extends string | number>({ value, options, onChange }: { value: T; options: { value: T; label: string; disabled?: boolean }[]; onChange: (v: T) => void }) {
  return (
    <div className="seg">
      {options.map((o) => (
        <button key={String(o.value)} className={o.value === value ? 'on' : ''} disabled={o.disabled} onClick={() => onChange(o.value)} type="button">{o.label}</button>
      ))}
    </div>
  );
}

export function Empty({ icon, children }: { icon: string; children: ReactNode }) {
  return <div className="empty"><Icon name={icon} /><div>{children}</div></div>;
}
