// Schede dell'app, finestra in prospettiva e link di download.
(() => {
  const fermo = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const finestra = document.getElementById('schermo');
  const img = finestra.querySelector('img');
  const schede = [...document.querySelectorAll('[role=tab]')];

  const scegli = (s) => {
    if (s.getAttribute('aria-selected') === 'true') return;
    schede.forEach((x) => { x.setAttribute('aria-selected', x === s); x.tabIndex = x === s ? 0 : -1; });
    finestra.setAttribute('aria-labelledby', s.id);
    const cambia = () => { img.src = s.dataset.img; img.alt = s.dataset.alt; };
    if (fermo || !img.animate) { cambia(); return; }
    img.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 140 }).finished.then(async () => {
      cambia(); await img.decode().catch(() => {});
      img.animate([{ opacity: 0, transform: 'scale(1.025)' }, { opacity: 1, transform: 'none' }], { duration: 380, easing: 'cubic-bezier(.2,.7,.2,1)' });
    });
  };
  schede.forEach((s, i) => {
    s.addEventListener('click', () => scegli(s));
    s.addEventListener('keydown', (e) => {
      const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (!d) return;
      e.preventDefault(); const n = schede[(i + d + schede.length) % schede.length]; n.focus(); scegli(n);
    });
  });
  addEventListener('load', () => schede.forEach((s) => { new Image().src = s.dataset.img; }));

  // la finestra si raddrizza mentre entra nello schermo
  if (!fermo) {
    const base = finestra.parentElement; let atteso = false;
    const inclina = () => { atteso = false; const r = base.getBoundingClientRect(); const k = Math.min(1, Math.max(0, (r.top - innerHeight * 0.32) / (innerHeight * 0.62))); finestra.style.setProperty('--k', k.toFixed(4)); };
    addEventListener('scroll', () => { if (!atteso) { atteso = true; requestAnimationFrame(inclina); } }, { passive: true });
    addEventListener('resize', inclina); inclina();
  }

  // Collega i pulsanti ai file dell'ultima versione. Se non riesce, restano i link alla pagina delle release.
  (async () => {
    if (/Windows/.test(navigator.userAgent)) { const b = document.querySelector('.scelte'); b.prepend(...b.querySelectorAll('[data-os=win]')); }
    try {
      const res = await fetch('https://api.github.com/repos/sim40702-debug/360/releases/latest');
      if (res.status === 404) document.getElementById('versione').textContent = 'I file da scaricare non sono ancora disponibili: arriveranno con la prima versione pubblica, gratis.';
      if (!res.ok) return;
      const rel = await res.json();
      for (const a of document.querySelectorAll('[data-file]')) {
        const f = rel.assets.find((x) => x.name.endsWith(a.dataset.file));
        if (!f) continue;
        a.href = f.browser_download_url;
        a.querySelector('span').append(` · ${Math.round(f.size / 1e6)} MB`);
      }
      const data = new Date(rel.published_at).toLocaleDateString('it-IT', { day: 'numeric', month: 'long', year: 'numeric' });
      document.getElementById('versione').textContent = `È gratis. Versione ${rel.tag_name.replace(/^v/, '')} del ${data}.`;
    } catch { /* restano i link di riserva */ }
  })();
})();
