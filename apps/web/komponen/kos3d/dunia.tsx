import { type ThreeEvent, useFrame, useThree } from '@react-three/fiber';
import { type RefObject, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import * as THREE from 'three';
import { bisaDibuka, type Denah, type KamarDenah, type LantaiDenah, type Pilihan } from '@/lib/denah';
import type { Bentuk, Letak } from '@/lib/tata';
import { BAHAN, BAHAN_PILIH, bentukPerabot } from './bentuk';
import { Gerak, type Panggung } from './gerak';
import { atap, bagianKamar, dindingLantai, halaman, PELAT, RUANG, rangka, TINGKAT } from './struktur';

/** Menggeser kamera juga berakhir sebagai klik. Gerakan sejauh ini bukan lagi klik. */
const GESER = 6;
const BAYANGAN_SOROT = new THREE.MeshBasicMaterial({
  color: '#3d5bd9',
  transparent: true,
  opacity: 0.16,
  depthWrite: false,
});
const KOTAK = new THREE.BoxGeometry(1, 1, 1);

type Props = {
  denah: Denah;
  pilihan: Pilihan;
  kamar?: KamarDenah;
  /** Isi kamar yang dibuka. Bisa berbeda dari tipenya saat simulasi. */
  letak: Letak[];
  panggung: Panggung;
  bayangan: boolean;
  ulang: number;
  onPilih: (p: Pilihan) => void;
  onLambat: () => void;
};

export function Dunia({ denah, pilihan, kamar, letak, panggung, bayangan, ulang, onPilih, onLambat }: Props) {
  const gl = useThree((s) => s.gl);
  const invalidate = useThree((s) => s.invalidate);
  const tanah = useGeometri(() => halaman(denah), [denah]);
  const penutup = useGeometri(() => atap(denah), [denah]);
  const { grup } = panggung;
  const jumlah = denah.lantai.length;

  useLayoutEffect(() => {
    grup.current.length = jumlah + 1;
  }, [grup, jumlah]);
  // Bayangan hanya dihitung ulang saat ada yang berubah, bukan di setiap gambar.
  useLayoutEffect(() => {
    gl.shadowMap.autoUpdate = false;
    gl.shadowMap.needsUpdate = true;
    invalidate();
  });

  return (
    <>
      <color attach="background" args={['#dfe5ea']} />
      <hemisphereLight args={['#ffffff', '#a9b3bd', 2.1]} />
      <Matahari denah={denah} bayangan={bayangan} />
      <mesh geometry={tanah} material={BAHAN} castShadow receiveShadow visible={!kamar || kamar.lantai === 1} />
      {denah.lantai.map((l, i) => (
        <group
          key={l.nomor}
          ref={(g) => {
            grup.current[i] = g;
          }}
        >
          <Lantai
            lantai={l}
            denah={denah}
            sepi={kamar?.lantai === l.nomor}
            bisaKlik={!kamar && (!pilihan.lantai || pilihan.lantai === l.nomor)}
            bergerak={panggung.bergerak}
            onKamar={(id) => onPilih({ kamar: id })}
          />
          {kamar?.lantai === l.nomor && (
            <KamarTerbuka
              key={kamar.id}
              kamar={kamar}
              denah={denah}
              letak={letak}
              barang={pilihan.barang}
              bergerak={panggung.bergerak}
              onPilih={onPilih}
            />
          )}
        </group>
      ))}
      <group
        ref={(g) => {
          grup.current[jumlah] = g;
        }}
      >
        <mesh geometry={penutup} material={BAHAN} castShadow receiveShadow />
      </group>
      <Gerak denah={denah} pilihan={pilihan} kamar={kamar} {...panggung} ulang={ulang} onLambat={onLambat} />
    </>
  );
}

/** Geometri yang dilepas dari kartu grafis saat tidak dipakai lagi. */
function useGeometri<T extends THREE.BufferGeometry | null>(buat: () => T, kunci: unknown[]): T {
  // biome-ignore lint/correctness/useExhaustiveDependencies: kuncinya ditentukan pemanggil.
  const g = useMemo(buat, kunci);
  useEffect(() => () => g?.dispose(), [g]);
  return g;
}

function Matahari({ denah, bayangan }: { denah: Denah; bayangan: boolean }) {
  const lampu = useRef<THREE.DirectionalLight>(null);
  const jangkau = Math.max(denah.lebar, denah.panjang + 4, denah.lantai.length * TINGKAT) / 2 + 7;
  const skala = Math.max(1, jangkau / 15);
  useLayoutEffect(() => {
    const kamera = lampu.current?.shadow.camera;
    if (!kamera) return;
    Object.assign(kamera, { left: -jangkau, right: jangkau, top: jangkau, bottom: -jangkau, near: 1 });
    kamera.far = 50 * skala;
    kamera.updateProjectionMatrix();
  }, [jangkau, skala]);
  return (
    <directionalLight
      ref={lampu}
      color="#fff4e0"
      intensity={2.3}
      position={[9 * skala, 15 * skala, 17 * skala]}
      castShadow={bayangan}
      shadow-mapSize={[2048, 2048]}
      shadow-bias={-0.0006}
      shadow-normalBias={0.03}
    />
  );
}

function Lantai({
  lantai: l,
  denah,
  sepi,
  bisaKlik,
  bergerak,
  onKamar,
}: {
  lantai: LantaiDenah;
  denah: Denah;
  sepi: boolean;
  bisaKlik: boolean;
  bergerak: RefObject<boolean>;
  onKamar: (id: string) => void;
}) {
  const tulang = useGeometri(() => rangka(l, denah), [l, denah]);
  const dinding = useGeometri(() => dindingLantai(l, denah), [l, denah]);
  const perBentuk = useMemo(() => {
    const isi = new Map<Bentuk, THREE.Matrix4[]>();
    for (const k of l.kamar) {
      for (const { bentuk, pos, rot } of k.letak) {
        const m = new THREE.Matrix4().makeRotationY(rot).setPosition(k.x + pos[0], pos[1], k.z + pos[2]);
        isi.set(bentuk, [...(isi.get(bentuk) ?? []), m]);
      }
    }
    return [...isi];
  }, [l]);
  const terbuka = useMemo(() => l.kamar.filter(bisaDibuka), [l]);
  return (
    <>
      <mesh geometry={tulang} material={BAHAN} castShadow receiveShadow />
      <group visible={!sepi}>
        {dinding && <mesh geometry={dinding} material={BAHAN} castShadow receiveShadow />}
        {perBentuk.map(([bentuk, letak]) => (
          <Kumpulan key={`${bentuk}${letak.length}`} bentuk={bentuk} letak={letak} />
        ))}
      </group>
      {bisaKlik && terbuka.length > 0 && (
        <Sasaran key={terbuka.length} kamar={terbuka} bergerak={bergerak} onKamar={onKamar} />
      )}
    </>
  );
}

/** Semua perabot sejenis di satu lantai digambar dengan satu perintah. */
function Kumpulan({ bentuk, letak }: { bentuk: Bentuk; letak: THREE.Matrix4[] }) {
  const mesh = useRef<THREE.InstancedMesh>(null);
  useLayoutEffect(() => {
    const m = mesh.current;
    if (!m) return;
    letak.forEach((l, i) => {
      m.setMatrixAt(i, l);
    });
    m.instanceMatrix.needsUpdate = true;
    m.computeBoundingSphere();
  }, [letak]);
  return <instancedMesh ref={mesh} args={[bentukPerabot(bentuk), BAHAN, letak.length]} castShadow receiveShadow />;
}

/** Kotak tak terlihat seukuran kamar, termasuk pelatnya, untuk menerima klik. */
function Sasaran({
  kamar,
  bergerak,
  onKamar,
}: {
  kamar: KamarDenah[];
  bergerak: RefObject<boolean>;
  onKamar: (id: string) => void;
}) {
  const mesh = useRef<THREE.InstancedMesh>(null);
  const [sorot, setSorot] = useState<number | null>(null);
  useKursor(sorot !== null);
  useLayoutEffect(() => {
    const m = mesh.current;
    if (!m) return;
    const isi = new THREE.Matrix4();
    kamar.forEach((k, i) => {
      m.setMatrixAt(i, isi.makeScale(k.lebar, TINGKAT, k.panjang).setPosition(k.x, TINGKAT / 2 - PELAT, k.z));
    });
    m.computeBoundingSphere();
  }, [kamar]);
  const disorot = sorot === null ? undefined : kamar[sorot];
  return (
    <>
      <instancedMesh
        ref={mesh}
        args={[KOTAK, BAYANGAN_SOROT, kamar.length]}
        visible={false}
        onClick={(e) => {
          e.stopPropagation();
          const k = kamar[e.instanceId ?? -1];
          if (k && e.delta <= GESER && !bergerak.current) onKamar(k.id);
        }}
        onPointerMove={(e) => {
          e.stopPropagation();
          if (e.pointerType === 'mouse' && !e.buttons) setSorot(e.instanceId ?? null);
        }}
        onPointerOut={() => setSorot(null)}
      />
      {disorot && (
        <mesh
          geometry={KOTAK}
          material={BAYANGAN_SOROT}
          position={[disorot.x, RUANG / 2, disorot.z]}
          scale={[disorot.lebar, RUANG, disorot.panjang]}
        />
      )}
    </>
  );
}

function useKursor(aktif: boolean) {
  const kanvas = useThree((s) => s.gl.domElement);
  useEffect(() => {
    if (!aktif) return;
    kanvas.style.cursor = 'pointer';
    return () => {
      kanvas.style.cursor = '';
    };
  }, [aktif, kanvas]);
}

function KamarTerbuka({
  kamar: k,
  denah,
  letak,
  barang,
  bergerak,
  onPilih,
}: {
  kamar: KamarDenah;
  denah: Denah;
  letak: Letak[];
  barang: Pilihan['barang'];
  bergerak: RefObject<boolean>;
  onPilih: (p: Pilihan) => void;
}) {
  const { alas, sekat, belakang } = useMemo(() => bagianKamar(k, denah), [k, denah]);
  useEffect(
    () => () => {
      for (const g of [alas, sekat, belakang]) g.dispose();
    },
    [alas, sekat, belakang],
  );
  const kiri = useRef<THREE.Mesh>(null);
  const kanan = useRef<THREE.Mesh>(null);
  const pintu = useRef<THREE.Mesh>(null);
  const [sorot, setSorot] = useState(false);
  useKursor(sorot);

  // Dinding yang berada di antara kamera dan isi kamar dibuka.
  useFrame(({ camera, gl, invalidate }) => {
    const { x, z } = camera.position;
    const terlihat: [THREE.Mesh | null, boolean][] = [
      [kiri.current, x > k.x - k.lebar / 2],
      [kanan.current, x < k.x + k.lebar / 2],
      [pintu.current, z > k.z - k.panjang / 2],
    ];
    for (const [m, ya] of terlihat) {
      if (!m || m.visible === ya) continue;
      m.visible = ya;
      gl.shadowMap.needsUpdate = true;
      invalidate();
    }
  });

  return (
    <group position={[k.x, 0, k.z]}>
      <mesh geometry={alas} material={BAHAN} receiveShadow />
      <mesh ref={kiri} geometry={sekat} material={BAHAN} position-x={-k.lebar / 2} castShadow receiveShadow />
      <mesh ref={kanan} geometry={sekat} material={BAHAN} position-x={k.lebar / 2} castShadow receiveShadow />
      <mesh ref={pintu} geometry={belakang} material={BAHAN} position-z={-k.panjang / 2} castShadow receiveShadow />
      {letak.map((l) => {
        const { pusat, ukuran } = kotakSentuh(l.bentuk);
        const pilih = (e: ThreeEvent<MouseEvent>) => {
          e.stopPropagation();
          // Perabot simulasi belum ada, jadi tidak punya riwayat untuk dibuka.
          if (e.delta <= GESER && !bergerak.current && k.barang.includes(l.jenis)) {
            onPilih({ kamar: k.id, barang: l.jenis });
          }
        };
        return (
          <group key={`${l.bentuk}${l.pos}`} position={l.pos} rotation-y={l.rot}>
            <mesh
              geometry={bentukPerabot(l.bentuk)}
              material={l.jenis === barang ? BAHAN_PILIH : BAHAN}
              castShadow
              receiveShadow
            />
            <mesh
              geometry={KOTAK}
              visible={false}
              position={pusat}
              scale={ukuran}
              onClick={pilih}
              onPointerOver={(e) => {
                e.stopPropagation();
                setSorot(e.pointerType === 'mouse');
              }}
              onPointerOut={() => setSorot(false)}
            />
          </group>
        );
      })}
    </group>
  );
}

/** Barang kecil diberi sasaran lebih besar, supaya bisa disentuh jari. */
export function kotakSentuh(b: Bentuk) {
  const batas = bentukPerabot(b).boundingBox ?? new THREE.Box3();
  const ukuran = batas.getSize(new THREE.Vector3());
  return {
    pusat: batas.getCenter(new THREE.Vector3()),
    ukuran: ukuran.set(Math.max(ukuran.x, 0.35), Math.max(ukuran.y, 0.35), Math.max(ukuran.z, 0.35)),
  };
}
