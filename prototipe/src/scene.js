import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { box, cyl, gabung, geo, vertexMat, vertexMatPilih } from './furniture.js';

const RH = 2.8, SLAB = 0.22, FH = RH + SLAB, LORONG = 1.4;
export const WARNA = { lunas: '#2f9461', segera: '#e0a11b', menunggak: '#d2432f', kosong: '#97a1ad' };
const LANTAI = { lunas: '#b9dcc8', segera: '#f1dba6', menunggak: '#eeb9ae', kosong: '#d5dae0' };
const NETRAL = { strip: '#c3cad2', lantai: '#e1e5e9' };
const DINDING = '#f2f0ea';

/** Tampilan 3D. Tidak tahu soal uang: hanya menerima status, barang, dan pilihan. */
export function buatScene(host, { onKamar, onBarang }) {
  const renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, innerWidth < 768 ? 1.5 : 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFShadowMap;
  renderer.shadowMap.autoUpdate = false;
  const kanvas = renderer.domElement;
  kanvas.setAttribute('aria-hidden', 'true');
  host.prepend(kanvas);

  const scene = new THREE.Scene();
  scene.background = new THREE.Color('#dfe5ea');
  const camera = new THREE.PerspectiveCamera(34, 1, 0.1, 200);
  const controls = new OrbitControls(camera, kanvas);
  controls.enableDamping = true;
  controls.dampingFactor = 0.12;
  controls.enablePan = false;
  controls.maxPolarAngle = Math.PI / 2 - 0.04;

  scene.add(new THREE.HemisphereLight('#ffffff', '#a9b3bd', 2.1));
  const sun = new THREE.DirectionalLight('#fff4e0', 2.3);
  sun.position.set(9, 15, 17);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.bias = -0.0006;
  sun.shadow.normalBias = 0.03;
  scene.add(sun);

  const mesh = (g, parent, mat = vertexMat) => {
    const m = new THREE.Mesh(g, mat);
    m.castShadow = m.receiveShadow = true;
    parent.add(m);
    return m;
  };

  // ---- Bangunan: dibuat ulang setiap kali jumlah atau ukuran kamar berubah ----
  const matTak = new THREE.MeshBasicMaterial({ transparent: true, opacity: 0, depthWrite: false });
  const gKotak = box(1, 1, 1);
  let dunia = null, tanda = '', W = 15, D = 4, N = 2;
  let lantai = [], halaman = null, atap = null, kotakKamar = [], buangan = [];
  const kamar = new Map();

  function bangun(data, jumlahLantai) {
    if (dunia) {
      scene.remove(dunia);
      buangan.forEach((x) => x.dispose());
    }
    buangan = [];
    kamar.clear();
    kotakKamar = [];
    const simpanGeo = (g) => { buangan.push(g); return g; };
    const blok = (parts) => simpanGeo(gabung(parts));
    const tembolok = new Map();
    const sekali = (kunci, buat) => { if (!tembolok.has(kunci)) tembolok.set(kunci, buat()); return tembolok.get(kunci); };

    N = jumlahLantai;
    const isiLantai = Array.from({ length: N }, (_, f) => data.filter((d) => d.lantai === f));
    const lebarLantai = isiLantai.map((a) => a.reduce((t, d) => t + d.lebar, 0));
    W = Math.max(...lebarLantai);
    D = Math.max(...data.map((d) => d.panjang));
    const x0 = -W / 2, z0 = -D / 2;

    dunia = new THREE.Group();
    scene.add(dunia);
    halaman = new THREE.Group();
    dunia.add(halaman);
    mesh(blok([
      [box(W + 9.4, 0.4, D + 9), '#c9cfd3', [0.4, -0.42, 0.4]],
      [box(W + 8.8, 0.05, 3), '#b4bbc1', [0.4, -0.2, D / 2 + 3.1]],
      [box(1.7, 0.08, 4), '#8fae7c', [x0 - 3.1, -0.19, z0 - 0.8]],
      [cyl(0.12, 0.16, 1.9, 10), '#7a5b3d', [x0 - 3, 0.7, z0 - 1.4]],
      [new THREE.IcosahedronGeometry(1.1, 1), '#5f9360', [x0 - 3, 2.3, z0 - 1.4]],
      [new THREE.IcosahedronGeometry(0.75, 1), '#6fa36c', [x0 - 2.6, 3.1, z0 - 1]],
    ]), halaman);
    [['#c43d34', 0], ['#2f5fae', 0.95], ['#2d3440', 1.9]].forEach(([warna, i]) => {
      const m = mesh(blok([
        ...[-0.6, 0.6].map((z) => [new THREE.TorusGeometry(0.26, 0.08, 8, 22), '#20262e', [0, 0.3, z], [0, Math.PI / 2, 0]]),
        [box(0.22, 0.3, 0.8), warna, [0, 0.55, -0.15]], [box(0.26, 0.12, 0.7), '#20262e', [0, 0.77, -0.2]],
        [box(0.3, 0.55, 0.1), warna, [0, 0.62, 0.42], [-0.3, 0, 0]], [box(0.62, 0.05, 0.05), '#59636f', [0, 0.98, 0.42]],
      ]), halaman);
      m.position.set(W / 2 + 1.5 + i, -0.18, D / 2 - 0.6);
      m.rotation.y = 0.25;
    });

    lantai = isiLantai.map((isi, f) => {
      const g = new THREE.Group();
      g.position.y = f * FH;
      dunia.add(g);
      const zl = z0 - LORONG; // tepi luar lorong
      const parts = [[box(W + 0.24, SLAB, D + LORONG + 0.1), '#d3d7da', [0, -SLAB / 2, -LORONG / 2]]];
      if (f > 0) {
        parts.push([box(1.3, SLAB, LORONG), '#d3d7da', [x0 - 0.6, -SLAB / 2, z0 - LORONG / 2]]);
        parts.push([box(W + 1.4, 0.06, 0.06), '#59636f', [-0.6, 1.0, zl + 0.05]]);
        const n = Math.round((W + 1.2) / 0.75);
        for (let i = 0; i <= n; i++) parts.push([box(0.03, 1.0, 0.03), '#59636f', [x0 - 1.2 + (i * (W + 1.2)) / n, 0.5, zl + 0.05]]);
      }
      if (f < N - 1) { // tangga ke lantai berikutnya
        const anak = 15;
        for (let i = 0; i < anak; i++) {
          const h = ((i + 1) * FH) / anak, t = f ? 0.12 : h;
          parts.push([box(1.0, t, 0.29), i % 2 ? '#dcdedd' : '#d2d5d5', [x0 - 0.65, h - SLAB - t / 2, z0 + 3.7 - i * 0.29]]);
        }
      }
      if (lebarLantai[f] < W - 0.1) { // tiang penyangga di bagian tanpa kamar
        for (const z of [D / 2 - 0.1, z0]) parts.push([box(0.2, RH, 0.2), DINDING, [W / 2 - 0.1, RH / 2, z]]);
      }
      mesh(blok(parts), g);

      const sekat = [];
      const pasangSekat = (x, d) => {
        const m = mesh(sekali(`s${d}`, () => blok([[box(0.1, RH, d), DINDING, [0, RH / 2, 0]]])), g);
        m.position.set(x, 0, z0 + d / 2);
        sekat.push(m);
      };
      let x = x0;
      isi.forEach((d, i) => {
        pasangSekat(x, Math.max(d.panjang, isi[i - 1]?.panjang ?? 0));
        siapkanKamar(d, f, i, x + d.lebar / 2, z0 + d.panjang / 2, g, sekali, blok, simpanGeo);
        x += d.lebar;
      });
      pasangSekat(x, isi.at(-1).panjang);
      return { g, sekat };
    });

    atap = new THREE.Group();
    atap.position.y = N * FH;
    dunia.add(atap);
    const xt = Math.max(0, W / 2 - 2.3);
    const jemur = W >= 8 ? [x0 + 1.9, x0 + 4.9] : null;
    mesh(blok([
      [box(W + 0.7, SLAB, D + LORONG + 0.7), '#c2c8cd', [0, -SLAB / 2, -LORONG / 2]],
      ...[D / 2 + 0.3, z0 - LORONG - 0.3].map((z) => [box(W + 0.7, 0.32, 0.1), '#e6e4dd', [0, 0.16, z]]),
      ...[-1, 1].map((k) => [box(0.1, 0.32, D + LORONG + 0.7), '#e6e4dd', [k * (W / 2 + 0.3), 0.16, -LORONG / 2]]),
      ...[[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]].map(([a, b]) => [box(0.09, 0.8, 0.09), '#59636f', [xt + a, 0.4, -1 + b]]),
      [box(1.3, 0.08, 1.3), '#59636f', [xt, 0.82, -1]],
      [cyl(0.66, 0.66, 1.25, 28), '#e8742a', [xt, 1.48, -1]],
      [cyl(0.25, 0.66, 0.26, 28), '#e8742a', [xt, 2.23, -1]],
      [cyl(0.26, 0.26, 0.09, 20), '#b9551a', [xt, 2.4, -1]],
      ...(jemur ? [
        ...jemur.map((a) => [box(0.06, 1.5, 0.06), '#59636f', [a, 0.75, -1]]),
        [box(3, 0.02, 0.02), '#59636f', [jemur[0] + 1.5, 1.42, -1]],
        ...[['#4f6fa8', 0.6, 0.7], ['#f4f5f6', 1.4, 0.6], ['#d9a441', 2.2, 0.55]].map(([c, a, w]) => [box(w, 0.8, 0.02), c, [jemur[0] + a, 1.02, -1]]),
      ] : []),
    ]), atap);

    const jangkau = Math.max(W, D + 4, N * FH) / 2 + 7;
    Object.assign(sun.shadow.camera, { left: -jangkau, right: jangkau, top: jangkau, bottom: -jangkau, near: 1, far: 50 + W });
    sun.position.set(9, 15, 17).multiplyScalar(Math.max(1, jangkau / 15));
    sun.shadow.camera.updateProjectionMatrix();
  }

  function siapkanKamar(d, f, urut, x, z, induk, sekali, blok, simpanGeo) {
    const { lebar: w, panjang: p } = d;
    const isi = new THREE.Group();
    isi.position.set(x, 0, z);
    induk.add(isi);
    const kx = -w / 2;
    const belakang = mesh(sekali(`b${w}`, () => blok([
      [box(0.2, RH, 0.1), DINDING, [kx + 0.1, RH / 2, 0]],
      [box(w - 1, RH, 0.1), DINDING, [kx + 1 + (w - 1) / 2, RH / 2, 0]],
      [box(0.8, 0.7, 0.1), DINDING, [kx + 0.6, RH - 0.35, 0]],
      [box(0.78, 2.1, 0.05), '#3f6b63', [kx + 0.6, 1.05, 0]],
      [cyl(0.03, 0.03, 0.08, 10), '#d8b45a', [kx + 0.9, 1.0, 0.05], [Math.PI / 2, 0, 0]],
    ])), isi);
    belakang.position.z = -p / 2;
    const matLantai = new THREE.MeshStandardMaterial({ roughness: 0.9 });
    const matStrip = new THREE.MeshStandardMaterial({ roughness: 0.6 });
    buangan.push(matLantai, matStrip);
    const alas = mesh(sekali(`a${w},${p}`, () => simpanGeo(box(w - 0.1, 0.02, p))), isi, matLantai);
    alas.position.y = 0.01;
    alas.castShadow = false;
    // Kamar yang lebih pendek dari lantainya: garis status menempel di lantai, bukan di tepi plat.
    const tepi = p > D - 0.01;
    const strip = mesh(sekali(`p${w}${tepi}`, () => simpanGeo(box(w - 0.06, tepi ? SLAB + 0.03 : 0.06, 0.09))), isi, matStrip);
    strip.position.set(0, tepi ? -SLAB / 2 + 0.01 : 0.03, p / 2 + 0.07);
    const kotak = new THREE.Mesh(gKotak, matTak);
    kotak.scale.set(w, RH, p);
    kotak.position.y = RH / 2;
    kotak.userData.kamar = d.id;
    isi.add(kotak);
    kotakKamar.push(kotak);
    const perabot = new THREE.Group();
    isi.add(perabot);
    kamar.set(d.id, { id: d.id, f, urut, w, p, x, z, isi, belakang, matLantai, matStrip, perabot, kunci: '', kotak: [], barang: new Map() });
  }

  function isiPerabot(k, posisi) {
    const kunci = JSON.stringify(posisi);
    if (k.kunci === kunci) return;
    k.kunci = kunci;
    k.perabot.clear();
    k.kotak = [];
    k.barang.clear();
    for (const { nama, jenis, pos, rot } of posisi) {
      const m = mesh(geo(jenis), k.perabot);
      m.position.set(...pos);
      m.rotation.y = rot;
      const b = geo(jenis).boundingBox;
      const hit = new THREE.Mesh(gKotak, matTak);
      hit.scale.set(...b.getSize(new THREE.Vector3()).toArray().map((n) => Math.max(n, 0.35)));
      hit.position.copy(b.getCenter(new THREE.Vector3())).applyAxisAngle(m.up, rot).add(m.position);
      hit.userData.barang = nama;
      k.perabot.add(hit);
      k.kotak.push(hit);
      if (!k.barang.has(nama)) k.barang.set(nama, { mesh: [], atas: hit.position.clone().setY(hit.position.y + hit.scale.y / 2 + 0.06) });
      k.barang.get(nama).mesh.push(m);
    }
  }

  // ---- Label HTML (tombol sungguhan, bisa dipakai lewat keyboard) ----
  const lapis = document.createElement('div');
  lapis.className = 'labels';
  host.append(lapis);
  let label = [];

  // ---- Keadaan dan animasi ----
  let tampil = { lantai: 'all', kamar: null, barang: null };
  let anim = null, jadwal = 0, lebar = 1, tinggi = 1;
  const tenang = matchMedia('(prefers-reduced-motion: reduce)');
  const minta = () => { if (!jadwal) jadwal = requestAnimationFrame(gambar); };

  function tujuanKamera() {
    const aspek = lebar / tinggi;
    const tan = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
    const jarak = (w, h, extra) => Math.max(h / 2 / tan, w / 2 / (tan * aspek)) + extra;
    let t, az, el, r;
    if (tampil.kamar) {
      const k = kamar.get(tampil.kamar);
      t = new THREE.Vector3(k.x, k.f * FH + 1.05, k.z);
      [az, el, r] = [0.4, 0.5, jarak(k.w * 0.92 + k.p * 0.41, RH * 0.88 + k.p * 0.54, 1.2)];
    } else if (tampil.lantai === 'all') {
      t = new THREE.Vector3(aspek < 1 ? 0 : 0.4, (N * FH) / 2, 0);
      [az, el, r] = [0.3, 0.27, jarak(W + (aspek < 1.1 ? 1.5 : 6), N * FH + 4.5, D / 2 + 1)];
    } else {
      t = new THREE.Vector3(0, tampil.lantai * FH + 0.8, 0);
      [az, el, r] = [0.22, 0.62, jarak(W + 2, D + 3, 2.5)];
    }
    const p = new THREE.Vector3(Math.sin(az) * Math.cos(el), Math.sin(el), Math.cos(az) * Math.cos(el)).multiplyScalar(r).add(t);
    return { p, t, r };
  }

  function pindah(langsung) {
    const { p, t, r } = tujuanKamera();
    controls.minDistance = r * 0.35;
    controls.maxDistance = r * 1.5;
    const batas = tampil.kamar ? kamar.get(tampil.kamar).f : tampil.lantai === 'all' ? N : tampil.lantai;
    const grup = [...lantai.map((l) => l.g), atap];
    const y = grup.map((_, i) => i * FH + (i > batas ? 7 + i - batas : 0));
    grup.forEach((g, i) => { if (i <= batas) g.visible = true; });
    anim = {
      mulai: performance.now(), lama: langsung || tenang.matches ? 0 : 750, batas,
      p0: camera.position.clone(), p1: p, t0: controls.target.clone(), t1: t,
      y0: grup.map((g) => g.position.y), y1: y, grup,
    };
    controls.enabled = false;
    minta();
  }

  function gambar(now) {
    jadwal = 0;
    if (anim) {
      const k = anim.lama ? Math.min(1, Math.max(0, (now - anim.mulai) / anim.lama)) : 1;
      const e = 1 - (1 - k) ** 3;
      camera.position.lerpVectors(anim.p0, anim.p1, e);
      controls.target.lerpVectors(anim.t0, anim.t1, e);
      anim.grup.forEach((g, i) => { g.position.y = anim.y0[i] + (anim.y1[i] - anim.y0[i]) * e; });
      camera.lookAt(controls.target);
      renderer.shadowMap.needsUpdate = true;
      if (k === 1) {
        anim.grup.forEach((g, i) => { g.visible = i <= anim.batas; });
        anim = null;
        controls.enabled = true;
      }
      minta();
    } else if (controls.update()) minta();
    aturSekat();
    renderer.render(scene, camera);
    taruhLabel();
  }

  // Di dalam kamar: hanya kamar itu yang tampil, dan dinding di depan kamera dibuka.
  function aturSekat() {
    const pilih = tampil.kamar;
    let berubah = false;
    const set = (o, v) => { if (o.visible !== v) { o.visible = v; berubah = true; } };
    const p = pilih && kamar.get(pilih);
    set(halaman, !p?.f);
    if (p) lantai.forEach((l, f) => { if (f < p.f) set(l.g, false); });
    else lantai.forEach((l, f) => { if (!anim && (tampil.lantai === 'all' || f <= tampil.lantai)) set(l.g, true); });
    kamar.forEach((k) => {
      set(k.isi, !p || k === p || k.f !== p.f);
      set(k.belakang, k !== p || camera.position.z > k.z - k.p / 2);
    });
    lantai.forEach((l, f) => l.sekat.forEach((m, i) => {
      if (!p || f !== p.f) return set(m, true);
      const x = m.position.x;
      set(m, (i === p.urut && camera.position.x > x) || (i === p.urut + 1 && camera.position.x < x));
    }));
    if (berubah) renderer.shadowMap.needsUpdate = true;
  }

  const v = new THREE.Vector3();
  function taruhLabel() {
    for (const l of label) {
      l.titik(v);
      v.project(camera);
      const x = ((v.x + 1) / 2) * lebar, y = ((1 - v.y) / 2) * tinggi;
      const ok = v.z < 1 && !anim && x > 8 && x < lebar - 8 && y > 8 && y < tinggi - 8;
      l.el.style.visibility = ok ? '' : 'hidden';
      if (ok) l.el.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, ${l.geser})`;
    }
  }

  // ---- Klik ----
  const ray = new THREE.Raycaster();
  function sasaran(e) {
    if (anim) return null;
    const r = kanvas.getBoundingClientRect();
    ray.setFromCamera(new THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2), camera);
    if (tampil.kamar) return ray.intersectObjects(kamar.get(tampil.kamar).kotak)[0]?.object.userData ?? null;
    return ray.intersectObjects(kotakKamar.filter((k) => k.parent.parent.visible))[0]?.object.userData ?? null;
  }
  let turun = null;
  kanvas.addEventListener('pointerdown', (e) => { turun = [e.clientX, e.clientY]; });
  kanvas.addEventListener('pointerup', (e) => {
    if (!turun || Math.hypot(e.clientX - turun[0], e.clientY - turun[1]) > 6) return;
    const s = sasaran(e);
    if (s?.barang) onBarang(s.barang);
    else if (s?.kamar) onKamar(s.kamar);
  });
  kanvas.addEventListener('pointermove', (e) => {
    if (e.pointerType === 'mouse' && !e.buttons) kanvas.style.cursor = sasaran(e) ? 'pointer' : 'grab';
  });
  controls.addEventListener('change', minta);

  function ukur() {
    const w = host.clientWidth, h = host.clientHeight;
    if (!dunia || !w || !h || (w === lebar && h === tinggi)) return;
    [lebar, tinggi] = [w, h];
    renderer.setSize(w, h);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
    aturRapat();
    pindah(true);
  }
  const aturRapat = () => lapis.classList.toggle('rapat',
    !tampil.kamar && (lebar * 0.85) / Math.max(...lantai.map((l) => l.sekat.length - 1)) < 56);
  new ResizeObserver(ukur).observe(host);

  return {
    /** data: [{id, nomor, lantai, lebar, panjang, status, posisi:[...], rusak:[...]}], sorot: [id] | null */
    perbarui(data, jumlahLantai, pilihan, sorot, buatLabel) {
      const t = JSON.stringify([jumlahLantai, data.map((d) => [d.id, d.lantai, d.lebar, d.panjang])]);
      const baru = t !== tanda;
      if (baru) {
        tanda = t;
        bangun(data, jumlahLantai);
      }
      const pindahKamera = baru || pilihan.kamar !== tampil.kamar || pilihan.lantai !== tampil.lantai;
      tampil = { ...pilihan };
      label = [];
      lapis.textContent = '';
      for (const d of data) {
        const k = kamar.get(d.id);
        isiPerabot(k, d.posisi);
        const redup = sorot && !sorot.includes(d.id);
        k.matStrip.color.set(redup ? NETRAL.strip : WARNA[d.status]);
        k.matLantai.color.set(redup ? NETRAL.lantai : LANTAI[d.status]);
        k.barang.forEach((b, nama) => b.mesh.forEach((m) => {
          m.material = d.id === pilihan.kamar && nama === pilihan.barang ? vertexMatPilih : vertexMat;
        }));
        if (!pilihan.kamar && (pilihan.lantai === 'all' || pilihan.lantai === k.f)) {
          const el = buatLabel({ jenis: 'kamar', data: d, redup });
          lapis.append(el);
          label.push({ el, geser: '-50%', titik: (t) => t.set(k.x, k.f * FH - SLAB / 2, k.z + k.p / 2 + 0.15) });
        }
        if (pilihan.kamar === d.id) {
          k.barang.forEach((b, nama) => {
            const el = buatLabel({ jenis: 'barang', data: d, barang: nama, aktif: nama === pilihan.barang });
            lapis.append(el);
            label.push({ el, geser: '-100%', titik: (t) => t.copy(b.atas).add(v2.set(k.x, k.f * FH, k.z)) });
          });
        }
      }
      renderer.shadowMap.needsUpdate = true;
      ukur();
      aturRapat();
      if (pindahKamera) pindah(false);
      minta();
    },
  };
}
const v2 = new THREE.Vector3();
