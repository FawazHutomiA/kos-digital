'use client';

import { CaraPasangIphone } from '@/komponen/cara-pasang';
import { Memuat } from '@/komponen/halaman-kecil';
import { PesanGalat } from '@/komponen/pesan';
import { Tombol } from '@/komponen/tombol';
import { aturKabar, type Saya } from '@/lib/api';
import { api, pesanGalat } from '@/lib/klien';
import { coba, matikan, nyalakan, pesanKabar, useKabar, usePasang, useUbahKabar } from '@/lib/push';

export function Pemberitahuan({ saya }: { saya: Saya }) {
  const { data, error } = useKabar();
  const pasang = usePasang();
  if (error) return <PesanGalat>{pesanGalat(error)}</PesanGalat>;
  if (!data) return <Memuat teks="Memuat pengaturan" />;
  return (
    <div className="divide-y divide-garis rounded-xl border border-garis bg-kertas px-5">
      <PerangkatIni kabar={data} />
      {pasang && (
        <div className="flex flex-wrap items-center justify-between gap-3 py-4">
          <div>
            <p className="font-semibold">Aplikasi di layar utama</p>
            <p className="text-redam">Buka Tom Kos seperti aplikasi biasa, tanpa toko aplikasi.</p>
          </div>
          <Tombol onClick={pasang}>Pasang</Tombol>
        </div>
      )}
      {data.email_aktif && <LewatEmail email={saya.email} nyala={data.kabar_email} />}
    </div>
  );
}

function PerangkatIni({ kabar }: { kabar: NonNullable<ReturnType<typeof useKabar>['data']> }) {
  const hidup = useUbahKabar(() => nyalakan(kabar.kunci_push));
  const mati = useUbahKabar(matikan);
  const uji = useUbahKabar(coba);
  const galat = hidup.error ?? mati.error ?? uji.error;
  const mulai = (tindakan: { mutate: () => void }) => {
    for (const t of [hidup, mati, uji]) t.reset();
    tindakan.mutate();
  };
  return (
    <div className="grid gap-3 py-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="font-semibold">Pemberitahuan di perangkat ini</p>
          <p className="text-redam">{kabar.menyala ? 'Menyala' : KETERANGAN[kabar.dukungan]}</p>
        </div>
        {kabar.menyala ? (
          <div className="flex flex-wrap gap-3">
            <Tombol sibuk={uji.isPending} onClick={() => mulai(uji)}>
              Kirim percobaan
            </Tombol>
            <Tombol sibuk={mati.isPending} onClick={() => mulai(mati)}>
              Matikan
            </Tombol>
          </div>
        ) : (
          kabar.dukungan === 'bisa' && (
            <Tombol ragam="utama" sibuk={hidup.isPending} onClick={() => mulai(hidup)}>
              Nyalakan
            </Tombol>
          )
        )}
      </div>
      {!kabar.menyala && kabar.dukungan === 'pasang_dulu' && <CaraPasangIphone />}
      {galat && <PesanGalat>{pesanKabar(galat)}</PesanGalat>}
      <p role="status" className="font-semibold text-lunas empty:hidden">
        {uji.isSuccess && 'Percobaan terkirim. Pemberitahuannya muncul sebentar lagi.'}
      </p>
    </div>
  );
}

const KETERANGAN = {
  bisa: 'Belum menyala',
  pasang_dulu: 'Di iPhone dan iPad, pasang Tom Kos di layar utama dulu:',
  diblokir: 'Diblokir di browser ini. Izinkan lewat pengaturan situs, lalu muat ulang halaman.',
  tidak_didukung: 'Browser ini tidak mendukung pemberitahuan. Coba Chrome, Edge, Firefox, atau Safari.',
};

function LewatEmail({ email, nyala }: { email: string | null; nyala: boolean }) {
  const ubah = useUbahKabar(() => aturKabar({ ...api, body: { kabar_email: !nyala } }));
  return (
    <div className="grid gap-3 py-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="font-semibold">Email</p>
          <p className="text-redam">
            {email
              ? `${nyala ? 'Menyala' : 'Mati'}. Hanya dikirim bila pemberitahuan tidak sampai ke perangkat Anda.`
              : 'Akun ini tidak punya email.'}
          </p>
        </div>
        {email && (
          <Tombol sibuk={ubah.isPending} onClick={() => ubah.mutate()}>
            {nyala ? 'Matikan email' : 'Nyalakan email'}
          </Tombol>
        )}
      </div>
      {ubah.error && <PesanGalat>{pesanGalat(ubah.error)}</PesanGalat>}
    </div>
  );
}
