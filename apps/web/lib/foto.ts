const SISI = 1600;

/**
 * Foto dari ponsel bisa belasan MB dan menyimpan lokasi pengambilannya. Digambar
 * ulang supaya kecil dan hanya berisi gambarnya. Berkas lain dikirim apa adanya,
 * dan API yang menentukan boleh atau tidaknya.
 */
export async function kecilkan(berkas: File): Promise<Blob> {
  if (!berkas.type.startsWith('image/')) return berkas;
  let gambar: ImageBitmap;
  try {
    gambar = await createImageBitmap(berkas);
  } catch {
    return berkas;
  }
  const skala = Math.min(1, SISI / Math.max(gambar.width, gambar.height));
  const kanvas = document.createElement('canvas');
  kanvas.width = Math.max(1, Math.round(gambar.width * skala));
  kanvas.height = Math.max(1, Math.round(gambar.height * skala));
  const ctx = kanvas.getContext('2d');
  if (!ctx) return berkas;
  // JPEG tidak mengenal bening, dan tanpa ini latarnya menjadi hitam.
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, kanvas.width, kanvas.height);
  ctx.drawImage(gambar, 0, 0, kanvas.width, kanvas.height);
  gambar.close();
  return new Promise((beri) => kanvas.toBlob((b) => beri(b ?? berkas), 'image/jpeg', 0.8));
}
