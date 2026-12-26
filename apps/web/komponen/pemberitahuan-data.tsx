/**
 * Yang disetujui penghuni sebelum datanya disimpan. Setiap kali isinya berubah,
 * naikkan `VERSI_PERSETUJUAN` di `crates/domain/src/kontrak.rs`.
 */
export function PemberitahuanData({ kos }: { kos: string }) {
  return (
    <details className="rounded-lg bg-latar px-4">
      <summary className="flex min-h-11 cursor-pointer items-center font-semibold">Pemberitahuan data pribadi</summary>
      <ul className="list-disc space-y-1 pb-4 pl-5">
        <li>
          {kos} menyimpan nama, nomor HP, kamar, masa sewa, harga, dan uang jaminan. Untuk penghuni di bawah 18 tahun,
          nama dan nomor HP orang tua atau wali juga disimpan.
        </li>
        <li>Data dipakai untuk mengelola sewa dan menghubungi penghuni. KTP dan tanggal lahir tidak diminta.</li>
        <li>Yang bisa melihatnya hanya pemilik kos dan penjaga yang bertugas di properti ini.</li>
        <li>Setelah penghuni keluar, catatan sewanya tetap disimpan sebagai riwayat dan bukti kewajiban.</li>
        <li>Penghuni bisa meminta salinan, pembetulan, atau penghapusan datanya kepada pemilik kos.</li>
      </ul>
    </details>
  );
}
