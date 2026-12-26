import { NAMA_BARANG } from '@/lib/bangunan';
import { bisaDibuka, type Denah, type KamarDenah, type Pilihan } from '@/lib/denah';
import { WARNA } from '@/lib/hunian';
import { alas, type Letak } from '@/lib/tata';
import { Ikon } from './ikon';
import { KePilihan } from './ke-pilihan';

type Props = { denah: Denah; pilihan: Pilihan; letak: Letak[]; onPilih: (p: Pilihan) => void };

/** Pengganti bangunan 3D. Seperti gambar 3D, isinya sama dengan daftar di sampingnya. */
export function Denah2d({ denah, pilihan, letak, onPilih }: Props) {
  const kamar = denah.lantai.flatMap((l) => l.kamar).find((k) => k.id === pilihan.kamar);
  return (
    <div aria-hidden="true" className="size-full overflow-auto p-4">
      {kamar ? (
        <DenahKamar kamar={kamar} letak={letak} pilihan={pilihan} onPilih={onPilih} />
      ) : (
        <Tampak denah={denah} pilihan={pilihan} onPilih={onPilih} />
      )}
    </div>
  );
}

/** Bangunan dilihat dari depan, lantai teratas di atas. */
function Tampak({ denah, pilihan, onPilih }: Omit<Props, 'letak'>) {
  const lantai = denah.lantai.filter((l) => !pilihan.lantai || l.nomor === pilihan.lantai).toReversed();
  return (
    <div className="flex min-h-full w-max min-w-full flex-col justify-center gap-1.5">
      {lantai.map((l) => (
        <div key={l.nomor} className="flex min-h-16 gap-1.5 border-redam border-b-4 pb-0.5">
          {l.kamar.map((k) =>
            !bisaDibuka(k) ? (
              <div
                key={k.id}
                style={{ flexGrow: k.lebar, background: WARNA.lain.alas }}
                className="min-w-14 basis-0 rounded-t-md border border-garis"
              />
            ) : (
              <KePilihan
                key={k.id}
                pilihan={{ kamar: k.id }}
                onPilih={onPilih}
                tabIndex={-1}
                style={{ flexGrow: k.lebar, background: WARNA[k.warna].alas }}
                className="flex min-w-14 basis-0 items-center justify-center rounded-t-md border border-garis px-1 font-bold hover:border-aksen"
              >
                {k.nomor}
                {k.keluhan > 0 && (
                  <span className="ml-1 text-rusak">
                    <Ikon nama="kunciPas" />
                  </span>
                )}
              </KePilihan>
            ),
          )}
        </div>
      ))}
    </div>
  );
}

const TEPI = 0.15;

/** Kamar dilihat dari atas. Pintunya di atas kiri, sama seperti di tampilan 3D. */
function DenahKamar({
  kamar: k,
  letak,
  pilihan,
  onPilih,
}: {
  kamar: KamarDenah;
  letak: Letak[];
  pilihan: Pilihan;
  onPilih: (p: Pilihan) => void;
}) {
  const [x0, z0] = [-k.lebar / 2, -k.panjang / 2];
  return (
    <svg
      aria-hidden="true"
      viewBox={`${x0 - TEPI} ${z0 - TEPI} ${k.lebar + 2 * TEPI} ${k.panjang + 2 * TEPI}`}
      className="size-full"
    >
      <rect x={x0} y={z0} width={k.lebar} height={k.panjang} className="fill-kertas stroke-tinta" strokeWidth={0.08} />
      <path d={`M${x0 + 0.2} ${z0}h0.8`} className="stroke-lunas" strokeWidth={0.12} />
      {letak.map((l) => {
        const a = alas(l);
        const tengah = `${(a.x0 + a.x1) / 2} ${(a.z0 + a.z1) / 2}`;
        // Barang di dinding kiri sempit, jadi tulisannya ditegakkan.
        const menempel = l.jenis === 'ac' || l.jenis === 'kipas';
        const isi = (
          <>
            <rect
              x={a.x0}
              y={a.z0}
              width={a.x1 - a.x0}
              height={a.z1 - a.z0}
              rx={0.05}
              strokeWidth={0.02}
              className={`stroke-redam ${l.jenis === pilihan.barang ? 'fill-aksen' : 'fill-aksen-muda hover:fill-garis'}`}
            />
            <text
              x={(a.x0 + a.x1) / 2}
              y={(a.z0 + a.z1) / 2}
              fontSize={0.15}
              textAnchor="middle"
              dominantBaseline="central"
              transform={menempel ? `rotate(-90 ${tengah})` : undefined}
              className={`font-semibold ${l.jenis === pilihan.barang ? 'fill-white' : 'fill-tinta'}`}
            >
              {l.jenis === 'kamar_mandi' ? 'K. mandi' : NAMA_BARANG[l.jenis].split(' ')[0]}
            </text>
          </>
        );
        const kunci = `${l.bentuk}${l.pos}`;
        if (!k.barang.includes(l.jenis)) return <g key={kunci}>{isi}</g>;
        return (
          <KePilihan key={kunci} pilihan={{ kamar: k.id, barang: l.jenis }} onPilih={onPilih} tabIndex={-1}>
            {isi}
          </KePilihan>
        );
      })}
    </svg>
  );
}
