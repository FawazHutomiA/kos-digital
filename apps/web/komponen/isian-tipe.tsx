import type { Jenis, TipeKamar } from '@/lib/api';
import { bacaMeter, bacaRupiah, isianHarga, meter, NAMA_BARANG, SEMUA_BARANG } from '@/lib/bangunan';
import { isian } from '@/lib/isian';
import { galatKolom } from '@/lib/klien';
import { Kolom } from './kolom';

/** Ukuran, harga, dan barang satu tipe kamar. Dipakai panduan awal dan halaman tipe. */
export function IsianTipe({ awal, galat }: { awal?: TipeKamar; galat: unknown }) {
  const barang = awal?.barang ?? ['kasur', 'lemari', 'lampu'];
  return (
    <>
      <div className="grid grid-cols-2 gap-x-4">
        <Kolom
          label="Lebar (meter)"
          name="lebar"
          inputMode="decimal"
          autoComplete="off"
          defaultValue={awal ? meter(awal.lebar_cm) : '3'}
          bantuan="2,4 sampai 6"
          galat={galatKolom(galat, 'lebar_cm')}
        />
        <Kolom
          label="Panjang (meter)"
          name="panjang"
          inputMode="decimal"
          autoComplete="off"
          defaultValue={awal ? meter(awal.panjang_cm) : '3'}
          bantuan="2,4 sampai 7"
          galat={galatKolom(galat, 'panjang_cm')}
        />
      </div>
      <Kolom
        label="Harga sewa per bulan (rupiah)"
        name="harga"
        inputMode="numeric"
        autoComplete="off"
        defaultValue={isianHarga(awal?.harga)}
        bantuan="Contoh: 1.500.000"
        galat={galatKolom(galat, 'harga')}
      />
      <fieldset>
        <legend className="font-semibold">Barang di setiap kamar</legend>
        <div className="mt-1 grid grid-cols-2 gap-x-4">
          {SEMUA_BARANG.map((j) => (
            <label key={j} className="flex min-h-11 items-center gap-3">
              <input
                type="checkbox"
                name="barang"
                value={j}
                defaultChecked={barang.includes(j)}
                className="size-5 flex-none"
              />
              {NAMA_BARANG[j]}
            </label>
          ))}
        </div>
      </fieldset>
    </>
  );
}

export function bacaTipe(f: HTMLFormElement) {
  const { lebar, panjang, harga } = isian(f, 'lebar', 'panjang', 'harga');
  return {
    lebar_cm: bacaMeter(lebar),
    panjang_cm: bacaMeter(panjang),
    harga: bacaRupiah(harga),
    barang: new FormData(f).getAll('barang') as Jenis[],
  };
}
