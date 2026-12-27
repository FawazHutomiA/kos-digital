import { createHash } from 'node:crypto';
import type { IncomingMessage, ServerResponse } from 'node:http';

type Pesanan = {
  jumlah: number;
  kunci: string;
  kabar: string;
  kembali: string;
  keadaan?: Record<string, unknown>;
};

const pesanan = new Map<string, Pesanan>();

/** Kunci yang ada di Midtrans tiruan ini. Selain itu ditolak. */
const dikenal = (kunci: string, uji: boolean) => kunci.startsWith(uji ? 'SB-Mid-server-' : 'Mid-server-');

/** API Midtrans yang dipakai Tom Kos: membuat halaman bayar, membaca keadaan, dan mengembalikan uang. */
export function bacaMidtrans(minta: IncomingMessage, isi: string, jawab: ServerResponse) {
  const balas = (kode: number, data: object) =>
    jawab.writeHead(kode, { 'content-type': 'application/json' }).end(JSON.stringify(data));
  const path = minta.url ?? '';
  const masuk = Buffer.from((minta.headers.authorization ?? '').replace('Basic ', ''), 'base64').toString();
  const kunci = masuk.replace(/:$/, '');
  if (!dikenal(kunci, path.includes('/sandbox.'))) return balas(401, { status_code: '401' });
  if (path.endsWith('/snap/v1/transactions')) {
    const { transaction_details: t, callbacks } = JSON.parse(isi);
    const kabar = String(minta.headers['x-override-notification']);
    // Uji tidak boleh mengirim apa pun ke production.
    if (!kabar.startsWith('http://localhost:3100/'))
      return balas(400, { error_messages: [`bukan server uji: ${kabar}`] });
    pesanan.set(t.order_id, { jumlah: t.gross_amount, kunci, kabar, kembali: callbacks.finish });
    return balas(201, { redirect_url: `http://127.0.0.1:3199/bayar/${t.order_id}` });
  }
  const [id = '', apa] = path.split('/').slice(-2);
  const p = pesanan.get(id);
  if (!p?.keadaan) return balas(200, { status_code: '404' });
  if (apa === 'refund') {
    const { refund_key, amount } = JSON.parse(isi);
    const refunds = [{ refund_key, refund_amount: `${amount}.00`, created_at: waktu() }];
    p.keadaan = { ...p.keadaan, transaction_status: 'partial_refund', refunds };
  }
  return balas(200, p.keadaan);
}

const waktu = () => new Date(Date.now() + 7 * 3_600_000).toISOString().slice(0, 19).replace('T', ' ');

/** Halaman bayar tiruan. Yang kurang bayar tidak pernah terjadi di Midtrans, dan itulah yang diuji. */
export function halamanBayar(url: string, jawab: ServerResponse) {
  const [, , id = '', apa] = url.split('/');
  const p = pesanan.get(id);
  if (!p) return jawab.writeHead(404).end();
  if (!apa) {
    jawab.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    const tautan = [
      ['qris', 'Bayar dengan QRIS'],
      ['va', 'Pakai virtual account'],
      ['kurang', 'Bayar separuh'],
    ];
    return jawab.end(
      `<!doctype html><title>Midtrans tiruan</title><h1>Total Rp${p.jumlah}</h1>${tautan
        .map(([ke, teks]) => `<p><a href="/bayar/${id}/${ke}">${teks}</a></p>`)
        .join('')}`,
    );
  }
  const status = apa === 'va' ? 'pending' : 'settlement';
  const jumlah = `${apa === 'kurang' ? p.jumlah / 2 : p.jumlah}.00`;
  const kode = apa === 'va' ? '201' : '200';
  p.keadaan = {
    order_id: id,
    status_code: kode,
    transaction_status: status,
    fraud_status: 'accept',
    currency: 'IDR',
    gross_amount: jumlah,
    payment_type: apa === 'va' ? 'bank_transfer' : 'qris',
    settlement_time: waktu(),
  };
  const signature_key = createHash('sha512').update(`${id}${kode}${jumlah}${p.kunci}`).digest('hex');
  const body = JSON.stringify({ ...p.keadaan, signature_key });
  fetch(p.kabar, { method: 'POST', headers: { 'content-type': 'application/json' }, body }).catch(() => {});
  const cari = new URLSearchParams({ order_id: id, status_code: kode, transaction_status: status });
  return jawab.writeHead(302, { location: `${p.kembali}?${cari}` }).end();
}
