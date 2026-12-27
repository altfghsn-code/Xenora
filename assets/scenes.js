// Scene bawaan. XenScene(nama)(ctx, lebar, tinggi, detik) menggambar satu frame.
window.XenScene = (() => {
  const rnd = (i) => { const v = Math.sin(i * 127.1 + 311.7) * 43758.5453; return v - Math.floor(v); };
  const fill = (c, w, h, stops) => {
    const g = c.createLinearGradient(0, 0, 0, h);
    stops.forEach(([o, col]) => g.addColorStop(o, col));
    c.fillStyle = g; c.fillRect(0, 0, w, h);
  };
  const puff = (c, x, y, r, rgb, a) => {
    const g = c.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, `rgba(${rgb},${a})`);
    g.addColorStop(0.6, `rgba(${rgb},${a * 0.7})`);
    g.addColorStop(1, `rgba(${rgb},0)`);
    c.fillStyle = g; c.beginPath(); c.arc(x, y, r, 0, 7); c.fill();
  };

  return (name) => ({
    ocean(c, w, h, t) {
      const sea = h * 0.54;
      fill(c, w, sea, [[0, '#0b37a6'], [0.6, '#3f86e0'], [1, '#bfeaff']]);
      // Awan besar di tengah
      const drift = Math.sin(t * 0.05) * w * 0.015;
      for (let i = 0; i < 90; i++) {
        const k = rnd(i), spread = 0.04 + (1 - k) * 0.14;
        const x = w * 0.42 + (rnd(i + 99) - 0.5) * w * spread * 2 + drift;
        const y = sea - k * h * 0.46;
        puff(c, x, y + Math.sin(t * 0.3 + i) * 2, w * (0.018 + rnd(i + 7) * 0.032), i % 4 ? '255,255,255' : '190,222,255', 0.85);
      }
      // Awan kecil bergerak
      for (let i = 0; i < 14; i++) {
        const x = ((rnd(i + 3) * 1.3 * w + t * w * (0.002 + rnd(i) * 0.004)) % (w * 1.3)) - w * 0.15;
        for (let j = 0; j < 7; j++)
          puff(c, x + j * w * 0.014, sea - h * (0.02 + rnd(i + 50) * 0.07) - rnd(i * 9 + j) * h * 0.025, w * 0.022, '240,250,255', 0.75);
      }
      c.save(); c.translate(0, sea);
      fill(c, w, h - sea, [[0, '#0a2f8c'], [0.35, '#1d69d6'], [1, '#8ff0ee']]);
      for (let i = 0; i < 260; i++) {
        const d = rnd(i + 11), len = w * (0.008 + d * 0.06);
        const x = ((rnd(i) * w + t * (6 + d * 30)) % (w + len)) - len;
        c.fillStyle = `rgba(220,248,255,${0.1 + 0.35 * Math.abs(Math.sin(t * 0.8 + i))})`;
        c.fillRect(x, d * (h - sea), len, 1 + d * 3);
      }
      c.restore();
    },
    aurora(c, w, h, t) {
      fill(c, w, h, [[0, '#02040f'], [1, '#0b1d33']]);
      for (let i = 0; i < 150; i++) {
        c.fillStyle = `rgba(255,255,255,${0.2 + 0.5 * Math.abs(Math.sin(t + i))})`;
        c.fillRect(rnd(i) * w, rnd(i + 5) * h * 0.7, 1.5, 1.5);
      }
      c.globalCompositeOperation = 'lighter';
      ['40,255,160', '60,170,255', '170,80,255'].forEach((rgb, b) => {
        for (let x = 0; x <= w; x += w / 110) {
          const p = x / w;
          const y = h * (0.28 + b * 0.09) + Math.sin(p * 5 + t * 0.25 + b * 2) * h * 0.09 + Math.sin(p * 13 - t * 0.4) * h * 0.03;
          const len = h * (0.2 + 0.1 * Math.sin(p * 21 + t * 0.6 + b));
          const g = c.createLinearGradient(0, y - len, 0, y + len * 0.25);
          g.addColorStop(0, `rgba(${rgb},0)`); g.addColorStop(0.8, `rgba(${rgb},0.16)`); g.addColorStop(1, `rgba(${rgb},0)`);
          c.fillStyle = g; c.fillRect(x, y - len, w / 90, len * 1.25);
        }
      });
      c.globalCompositeOperation = 'source-over';
      c.fillStyle = '#01030a'; c.beginPath(); c.moveTo(0, h);
      for (let i = 0; i <= 12; i++) c.lineTo(i * w / 12, h * (0.8 + rnd(i + 40) * 0.12));
      c.lineTo(w, h); c.fill();
    },
    smoke(c, w, h, t) {
      c.fillStyle = '#030304'; c.fillRect(0, 0, w, h);
      for (let i = 0; i < 70; i++) {
        const life = (rnd(i) + t * (0.015 + rnd(i + 1) * 0.02)) % 1;
        const x = w * (0.5 + (rnd(i + 2) - 0.5) * 0.5) + Math.sin(t * 0.3 + i) * w * 0.12 * life;
        puff(c, x, h * (1.1 - life * 1.2), w * (0.04 + life * 0.14), '165,170,185', Math.sin(life * Math.PI) * 0.14);
      }
    },
    stars(c, w, h, t) {
      fill(c, w, h, [[0, '#070718'], [1, '#1b1040']]);
      for (let i = 0; i < 320; i++) {
        const z = 0.2 + rnd(i) * 0.8;
        const x = (rnd(i + 1) * w + t * z * 14) % w, y = (rnd(i + 2) * h + t * z * 9) % h;
        c.fillStyle = `rgba(200,215,255,${z})`; c.fillRect(x, y, z * 2.4, z * 2.4);
      }
      for (let i = 0; i < 4; i++) {
        const p = (t * 0.22 + rnd(i + 8)) % 1.6;
        const x = w * (rnd(i + 20) - 0.2 + p * 0.6), y = h * (rnd(i + 30) * 0.5 + p * 0.35);
        const g = c.createLinearGradient(x - w * 0.08, y - w * 0.046, x, y);
        g.addColorStop(0, 'rgba(255,255,255,0)'); g.addColorStop(1, 'rgba(255,255,255,.9)');
        c.strokeStyle = g; c.lineWidth = 2; c.beginPath(); c.moveTo(x - w * 0.08, y - w * 0.046); c.lineTo(x, y); c.stroke();
      }
    },
    wave(c, w, h, t) {
      fill(c, w, h, [[0, '#04141c'], [1, '#0a2e38']]);
      for (let r = 0; r < 26; r++) {
        const d = r / 25;
        for (let i = 0; i <= 80; i++) {
          const x = i / 80 * w;
          const y = h * (0.38 + d * 0.5) + Math.sin(i * 0.17 + t * 0.9 + r * 0.33) * h * 0.11 * (0.4 + d) + Math.sin(i * 0.07 - t * 0.5) * h * 0.06;
          c.fillStyle = `rgba(90,230,225,${0.12 + d * 0.6})`;
          c.fillRect(x, y, 1 + d * w * 0.003, 1 + d * w * 0.003);
        }
      }
    },
    synth(c, w, h, t) {
      const hz = h * 0.6;
      fill(c, w, hz, [[0, '#12042b'], [0.7, '#5b1366'], [1, '#ff5e8a']]);
      const r = Math.min(w, h) * 0.22;
      const g = c.createLinearGradient(0, hz - r * 1.6, 0, hz);
      g.addColorStop(0, '#ffe45e'); g.addColorStop(1, '#ff2d95');
      c.fillStyle = g; c.beginPath(); c.arc(w / 2, hz - r * 0.55, r, 0, 7); c.fill();
      c.fillStyle = '#0d0221'; c.fillRect(0, hz, w, h - hz);
      c.strokeStyle = '#2de2e6'; c.lineWidth = Math.max(1, w / 900); c.beginPath();
      for (let i = -14; i <= 14; i++) { c.moveTo(w / 2 + i * w * 0.025, hz); c.lineTo(w / 2 + i * w * 0.18, h); }
      for (let i = 0; i < 12; i++) { const p = ((i + t * 0.8) % 12) / 12; const y = hz + p * p * (h - hz); c.moveTo(0, y); c.lineTo(w, y); }
      c.stroke();
    },
    matrix(c, w, h, t) {
      c.fillStyle = '#020a04'; c.fillRect(0, 0, w, h);
      const s = Math.max(8, w / 64);
      c.font = `${s}px monospace`;
      for (let i = 0; i * s < w; i++) {
        const head = (t * (3 + rnd(i) * 8) + rnd(i + 4) * 60) % (h / s + 18);
        for (let j = 0; j < 16; j++) {
          const row = Math.floor(head) - j;
          c.fillStyle = j ? `rgba(40,220,100,${1 - j / 16})` : '#dfffe8';
          c.fillText(String.fromCharCode(0x30a0 + Math.floor(rnd(i * 31 + row) * 96)), i * s, row * s);
        }
      }
    },
    hexes(c, w, h, t) {
      c.fillStyle = '#121316'; c.fillRect(0, 0, w, h);
      const r = Math.max(10, w / 26), dx = r * Math.sqrt(3), dy = r * 1.5;
      for (let y = 0; y * dy < h + r; y++) for (let x = 0; x * dx < w + dx; x++) {
        const cx = x * dx + (y % 2) * dx / 2, cy = y * dy;
        const v = 34 + 26 * Math.max(0, Math.sin(cx / w * 6 + cy / h * 4 - t));
        c.fillStyle = `rgb(${v},${v + 2},${v + 8})`; c.beginPath();
        for (let k = 0; k < 6; k++) { const a = Math.PI / 3 * k + Math.PI / 6; c.lineTo(cx + Math.cos(a) * r * 0.92, cy + Math.sin(a) * r * 0.92); }
        c.fill();
      }
    },
  })[name];
})();
