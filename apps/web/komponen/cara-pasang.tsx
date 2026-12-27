/** iPhone tidak mengizinkan aplikasi web menawarkan pemasangan sendiri. */
export function CaraPasangIphone() {
  return (
    <ol className="grid list-decimal gap-1 pl-5">
      <li>
        Ketuk tombol <strong>Bagikan</strong> di browser.
      </li>
      <li>
        Pilih <strong>Tambah ke Layar Utama</strong>, lalu <strong>Tambah</strong>.
      </li>
      <li>Buka Tom Kos dari ikon barunya, masuk lagi, lalu nyalakan pemberitahuan.</li>
    </ol>
  );
}
