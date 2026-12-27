// Scena 3D della pagina: 26 scatti che si staccano dalla sfera, tornano al loro posto
// e poi la telecamera entra nel panorama. WebGL2 puro, nessuna libreria esterna.
(() => {
  const scena = document.getElementById('scena');
  const palco = scena.querySelector('.palco');
  const canvas = document.getElementById('tela');
  const didascalie = [...scena.querySelectorAll('[data-da]')];
  const fermo = matchMedia('(prefers-reduced-motion: reduce)').matches;

  const lim = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
  const mix = (a, b, t) => a + (b - a) * t;
  const tratto = (x, a, b) => lim((x - a) / (b - a));
  const morbido = (t) => t * t * t * (t * (t * 6 - 15) + 10);

  const gl = canvas.getContext('webgl2', { alpha: true, antialias: true, premultipliedAlpha: true });
  if (!gl) { scena.classList.add('ferma', 'senza3d'); return; }
  if (fermo) scena.classList.add('ferma');

  // ---------- shader ----------
  const VERT = `#version 300 es
  precision highp float;
  layout(location=0) in vec2 aP;
  uniform bool uFoto; uniform vec2 uPosa; uniform float uRaggio, uUnione, uYaw, uPitch, uY, uDist, uTan, uAsp;
  uniform vec3 uCentro, uGiro; uniform float uScala;
  out vec3 vDir; out vec2 vLoc; out vec3 vN; out vec3 vP;
  mat3 rx(float a){float s=sin(a),c=cos(a);return mat3(1,0,0, 0,c,s, 0,-s,c);}
  mat3 ry(float a){float s=sin(a),c=cos(a);return mat3(c,0,-s, 0,1,0, s,0,c);}
  mat3 rz(float a){float s=sin(a),c=cos(a);return mat3(c,s,0, -s,c,0, 0,0,1);}
  void main(){
    vec3 d;
    if(uFoto){ d=normalize(vec3(aP.x*.75,aP.y*.5625,1.)); d=ry(uPosa.x)*rx(-uPosa.y)*d; }
    else { float lo=aP.x*3.14159265,la=aP.y*1.57079633; d=vec3(cos(la)*sin(lo),sin(la),cos(la)*cos(lo)); }
    vDir=d; vLoc=aP;
    // lo specchio su z fa sì che il panorama sia diritto visto dall'interno
    vec3 s=rx(uPitch)*ry(uYaw)*vec3(d.x,d.y,-d.z);
    vN=s; vec3 p=s*uRaggio+vec3(0.,uY,0.);
    if(uFoto){
      vec3 q=uCentro+ry(uGiro.y)*rx(uGiro.x)*rz(uGiro.z)*vec3(aP.x*.75*uScala,aP.y*.5625*uScala,0.);
      float arco=sin(uUnione*3.14159265);
      p=mix(q,p,uUnione); p+=normalize(p+vec3(0.,0.,.4))*arco*.35;
    }
    p.z-=uDist; vP=p;
    gl_Position=vec4(p.x/(uTan*uAsp),p.y/uTan,-p.z*1.002-.02,-p.z);
  }`;
  const FRAG = `#version 300 es
  precision highp float;
  in vec3 vDir; in vec2 vLoc; in vec3 vN; in vec3 vP; out vec4 o;
  uniform sampler2D uT; uniform bool uFoto; uniform float uUnione,uLuce,uCielo,uGuadagno,uAlfa;
  void main(){
    vec3 d=normalize(vDir);
    vec2 uv=vec2(atan(d.x,d.z)/6.2831853+.5,.5-asin(clamp(d.y,-1.,1.))/3.14159265);
    vec2 dx=dFdx(uv),dy=dFdy(uv); dx.x-=floor(dx.x+.5); dy.x-=floor(dy.x+.5);
    float bordo=0.;
    if(!uFoto){
      // il cielo si ricostruisce dall'orizzonte verso l'alto
      float lat=asin(clamp(d.y,-1.,1.)); float f=mix(.30,1.62,uCielo);
      f+=.035*sin(d.x*9.+d.z*4.)+.025*sin(d.z*17.-d.x*6.);
      if(uCielo<1.){ if(lat>f||lat<.12) discard; bordo=smoothstep(f-.10,f,lat); }
    }
    vec3 c=textureGrad(uT,uv,dx,dy).rgb;
    if(uFoto){
      c*=mix(uGuadagno,1.,uUnione);
      vec2 w=fwidth(vLoc); vec2 e=(1.-abs(vLoc))/max(w,1e-5);
      vec2 g=step(1.-abs(vLoc),vec2(.030,.040));
      c=mix(c,vec3(1.),max(g.x,g.y)*(1.-smoothstep(.55,.95,uUnione)));
      bordo=0.;
    }
    // vetro: bordo luminoso e riflesso, solo da fuori
    vec3 n=normalize(vN), v=normalize(-vP); float nv=dot(n,v);
    float fuori=uLuce*(uFoto?smoothstep(.8,1.,uUnione):1.)*step(0.,nv);
    float fr=pow(1.-clamp(nv,0.,1.),3.2);
    vec3 h=normalize(v+normalize(vec3(-.55,.85,.6)));
    c*=1.-fuori*.20*(1.-smoothstep(-.9,.5,dot(n,normalize(vec3(-.4,.8,.5)))));
    c=mix(c,mix(vec3(1.,.80,.66),vec3(.86,.92,1.),smoothstep(-.3,.6,n.y)),fuori*fr*.85);
    c+=fuori*(pow(max(dot(n,h),0.),160.)*.30+pow(max(dot(n,h),0.),14.)*.05);
    c=mix(c,vec3(1.,.93,.85),bordo*.85);
    o=vec4(c,1.)*uAlfa;
  }`;
  const compila = (tipo, src) => {
    const s = gl.createShader(tipo); gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    return s;
  };
  const prog = gl.createProgram();
  gl.attachShader(prog, compila(gl.VERTEX_SHADER, VERT));
  gl.attachShader(prog, compila(gl.FRAGMENT_SHADER, FRAG));
  gl.linkProgram(prog); gl.useProgram(prog);
  const U = new Proxy({}, { get: (c, k) => (k in c ? c[k] : (c[k] = gl.getUniformLocation(prog, k))) });

  // ---------- geometria ----------
  const griglia = (nx, ny) => {
    const v = [], ix = [];
    for (let j = 0; j <= ny; j++) for (let i = 0; i <= nx; i++) v.push((i / nx) * 2 - 1, (j / ny) * 2 - 1);
    for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) { const a = j * (nx + 1) + i, b = a + nx + 1; ix.push(a, a + 1, b, a + 1, b + 1, b); }
    const vao = gl.createVertexArray(); gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(ix), gl.STATIC_DRAW);
    return { vao, n: ix.length };
  };
  const gSfera = griglia(128, 64), gFoto = griglia(16, 12);

  // le pose reali della modalità Sfera: 8 scatti all'orizzonte, 8 a -35°, 8 a -65°, 2 verso il basso
  const caso = (i, k) => { const x = Math.sin(i * 127.1 + k * 311.7) * 43758.5453; return x - Math.floor(x); };
  const foto = [];
  [[0, 8, 0], [-35, 8, 22.5], [-65, 8, 0], [-90, 2, 0]].forEach(([p, n, o]) => {
    for (let i = 0; i < n; i++) foto.push({ yaw: (o + (i * 360) / n) * Math.PI / 180, pitch: p * Math.PI / 180, ordine: foto.length / 25 });
  });
  // mescola i posti nella nuvola, così scatti vicini non restano accanto
  const posti = foto.map((_, i) => i).sort((a, b) => caso(a, 9) - caso(b, 9));

  // ---------- stato ----------
  let L = 1, A = 1, asp = 1, pronta = false, visibile = true, giro = 2.4, prima = 0;
  let sguardoX = 0, sguardoY = 0, velX = 0, velY = 0, mouseX = 0, mouseY = 0, mx = 0, my = 0, p = 0, p0 = -1;
  const SOLE = 14.6 * Math.PI / 180;

  const misura = () => {
    const r = canvas.getBoundingClientRect(), dpr = Math.min(devicePixelRatio || 1, 2);
    L = Math.max(1, r.width); A = Math.max(1, r.height); asp = L / A;
    canvas.width = Math.round(L * dpr); canvas.height = Math.round(A * dpr);
  };
  const osservaMisura = new ResizeObserver(() => { misura(); if (fermo) disegna(0); });

  const avanzamento = () => {
    if (fermo) return 0;
    const r = scena.getBoundingClientRect();
    return lim(-r.top / Math.max(1, r.height - A));
  };

  const disegna = (t) => {
    if (!pronta) return;
    const unione = p < 0.3 ? 1 - tratto(p, 0.09, 0.26) : tratto(p, 0.36, 0.56);
    const cielo = p < 0.3 ? 1 - morbido(tratto(p, 0.05, 0.12)) : morbido(tratto(p, 0.55, 0.65));
    const volo = morbido(tratto(p, 0.67, 0.83));
    const stretto = asp < 0.8;
    const tan0 = 0.315, tan1 = stretto ? 0.95 : 0.66;
    const tan = mix(tan0, tan1, volo);
    const dEroe = Math.max(1 / (tan0 * 0.78), 1 / (tan0 * asp * 0.86));
    const dCentro = Math.max(1 / (tan0 * 0.60), 1 / (tan0 * asp * 0.80));
    const c1 = morbido(tratto(p, 0.02, 0.2));
    const dist = mix(mix(dEroe, dCentro, c1), 0, volo);
    // nell'apertura la sfera sta in basso sotto il titolo, poi sale al centro
    const alto = dEroe * tan0;
    const yEroe = stretto ? -alto * 0.44 : -alto * 0.84;
    const y = mix(mix(yEroe, stretto ? alto * 0.12 : 0.16, c1), 0, volo);
    // la rotazione libera si raccorda alla vista verso il sole quando si entra
    const rag = morbido(tratto(p, 0.5, 0.7));
    let g = ((giro - SOLE + Math.PI) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI) - Math.PI + SOLE;
    const yaw = mix(g, SOLE + 0.12, rag) + sguardoX * volo + mx * 0.12 * (1 - volo);
    const pitch = mix(0.16, 0.02, rag) + sguardoY * volo + my * 0.08 * (1 - volo);

    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.disable(gl.BLEND);
    gl.uniform1f(U.uYaw, yaw); gl.uniform1f(U.uPitch, pitch); gl.uniform1f(U.uY, y);
    gl.uniform1f(U.uDist, dist); gl.uniform1f(U.uTan, tan); gl.uniform1f(U.uAsp, asp);
    gl.uniform1f(U.uLuce, 1 - tratto(volo, 0, 0.45)); gl.uniform1f(U.uAlfa, 1); gl.uniform1i(U.uT, 0);

    if (cielo > 0.001) {
      gl.uniform1i(U.uFoto, 0); gl.uniform1f(U.uRaggio, 1); gl.uniform1f(U.uUnione, 1); gl.uniform1f(U.uCielo, cielo);
      gl.bindVertexArray(gSfera.vao); gl.drawElements(gl.TRIANGLES, gSfera.n, gl.UNSIGNED_SHORT, 0);
    }
    if (cielo >= 0.999) return;

    gl.uniform1i(U.uFoto, 1); gl.bindVertexArray(gFoto.vao);
    const col = stretto ? 4 : 7, righe = Math.ceil(26 / col);
    const mezzoY = dist * tan, mezzoX = mezzoY * asp;
    foto.forEach((f, i) => {
      const s = 0.45, m = morbido(lim((unione - f.ordine * s) / (1 - s)));
      const k = posti[i], cx = ((k % col) + 0.5) / col * 2 - 1, riga = Math.floor(k / col);
      const inRiga = riga === righe - 1 ? 26 - col * (righe - 1) : col;
      const sx = (cx + (col - inRiga) / col) * mezzoX * (stretto ? 0.94 : 0.95) + (caso(i, 1) - 0.5) * mezzoX * 0.10;
      const sy = mix(stretto ? 0.84 : 0.86, -0.42, (riga + 0.35) / righe) * mezzoY + (caso(i, 2) - 0.5) * mezzoY * 0.08;
      const sz = (caso(i, 3) - 0.5) * 1.1, onda = fermo ? 0 : Math.sin(t * 0.0006 + i * 1.7);
      gl.uniform2f(U.uPosa, f.yaw, f.pitch);
      gl.uniform3f(U.uCentro, sx + mx * sz * 0.35, sy + onda * 0.035 - my * sz * 0.25, sz);
      gl.uniform3f(U.uGiro, (caso(i, 4) - 0.5) * 0.5 + my * 0.25, (caso(i, 5) - 0.5) * 0.9 + mx * 0.4 + onda * 0.08, (caso(i, 6) - 0.5) * 0.24);
      gl.uniform1f(U.uScala, (stretto ? 0.27 : 0.235) * Math.min(mezzoX, mezzoY * 1.7) * (stretto ? 1.05 : 0.72));
      gl.uniform1f(U.uRaggio, 1 + 0.0009 * (26 - i)); gl.uniform1f(U.uUnione, m);
      gl.uniform1f(U.uGuadagno, 0.84 + caso(i, 7) * 0.34);
      gl.drawElements(gl.TRIANGLES, gFoto.n, gl.UNSIGNED_SHORT, 0);
    });
  };

  // ---------- testi legati allo scorrimento ----------
  const testi = () => {
    if (fermo || p === p0) return;
    p0 = p;
    for (const d of didascalie) {
      const da = +d.dataset.da, a = +d.dataset.a, orlo = 0.022;
      const e = da <= 0 ? 1 : tratto(p, da, da + orlo), u = a >= 1 ? 0 : tratto(p, a - orlo, a);
      const o = e * (1 - u);
      d.style.opacity = o; d.style.transform = `translate3d(0,${(1 - e) * 34 - u * 34}px,0)`;
      d.style.visibility = o < 0.01 ? 'hidden' : 'visible';
    }
    palco.classList.toggle('esplora', p > 0.82);
  };

  const ciclo = (t) => {
    if (!visibile) return;
    const dt = Math.min(50, t - prima || 16); prima = t;
    const meta = avanzamento();
    p += (meta - p) * (1 - Math.exp(-dt / 90)); if (Math.abs(meta - p) < 0.0002) p = meta;
    giro += dt * 0.00013;
    mx += (mouseX - mx) * 0.06; my += (mouseY - my) * 0.06;
    if (!presa) { sguardoX += velX * dt; sguardoY = lim(sguardoY + velY * dt, -1.3, 1.3); const f = Math.exp(-dt / 320); velX *= f; velY *= f; if (p > 0.82 && !toccata) sguardoX += dt * 0.00004; }
    testi(); disegna(t);
    requestAnimationFrame(ciclo);
  };

  // ---------- guardarsi intorno ----------
  let presa = null, toccata = false;
  const zona = document.getElementById('zona');
  const passo = () => (asp < 0.8 ? 1.9 : 1.32) / A;
  zona.addEventListener('pointerdown', (e) => { presa = { id: e.pointerId, x: e.clientX, y: e.clientY, t: e.timeStamp }; toccata = true; velX = velY = 0; zona.setPointerCapture(e.pointerId); palco.classList.add('preso'); });
  zona.addEventListener('pointermove', (e) => {
    if (!presa || e.pointerId !== presa.id) return;
    const k = passo(), dx = (e.clientX - presa.x) * k, dy = (e.clientY - presa.y) * k, dt = Math.max(1, e.timeStamp - presa.t);
    sguardoX += dx; sguardoY = lim(sguardoY + dy, -1.3, 1.3);
    velX = mix(velX, dx / dt, 0.5); velY = mix(velY, dy / dt, 0.5);
    presa.x = e.clientX; presa.y = e.clientY; presa.t = e.timeStamp;
  });
  const lascia = () => { presa = null; palco.classList.remove('preso'); };
  zona.addEventListener('pointerup', lascia); zona.addEventListener('pointercancel', lascia);
  zona.addEventListener('keydown', (e) => {
    const m = { ArrowLeft: [1, 0], ArrowRight: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
    if (!m) return;
    e.preventDefault(); toccata = true; velX += m[0] * 0.0009; velY += m[1] * 0.0007;
  });
  if (matchMedia('(hover: hover)').matches) addEventListener('pointermove', (e) => { mouseX = (e.clientX / innerWidth) * 2 - 1; mouseY = (e.clientY / innerHeight) * 2 - 1; }, { passive: true });

  // ---------- avvio ----------
  const carica = async () => {
    const im = new Image(); im.src = window.PANORAMA; await im.decode();
    const max = Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE), matchMedia('(pointer: coarse)').matches ? 4096 : 6144);
    let src = im;
    if (im.naturalWidth > max) { src = document.createElement('canvas'); src.width = max; src.height = max / 2; src.getContext('2d').drawImage(im, 0, 0, max, max / 2); }
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, src);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const an = gl.getExtension('EXT_texture_filter_anisotropic');
    if (an) gl.texParameterf(gl.TEXTURE_2D, an.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, gl.getParameter(an.MAX_TEXTURE_MAX_ANISOTROPY_EXT)));
    pronta = true; misura(); p = avanzamento(); canvas.classList.add('pronta');
    if (fermo) { disegna(0); return; }
    // fuori dallo schermo l'animazione si ferma e non consuma batteria
    let attivo = true;
    const osservaVista = new IntersectionObserver(([e]) => {
      visibile = e.isIntersecting;
      if (visibile && !attivo) { prima = 0; p = avanzamento(); requestAnimationFrame(ciclo); }
      attivo = visibile;
    });
    osservaVista.observe(palco);
    requestAnimationFrame(ciclo);
  };
  canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); visibile = false; scena.classList.add('senza3d'); });
  osservaMisura.observe(canvas); misura(); testi();
  carica().catch(() => scena.classList.add('ferma', 'senza3d'));
})();
