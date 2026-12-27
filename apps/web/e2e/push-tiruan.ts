import { createServer, type ServerResponse } from 'node:http';
import { bacaMidtrans, halamanBayar } from './midtrans-tiruan';

/** Pengganti layanan push, Gemini, dan Midtrans, supaya uji tidak mengirim apa pun keluar dan tidak memakai biaya. */
export default async function layananTiruan() {
  const server = createServer((minta, jawab) => {
    let isi = '';
    minta.setEncoding('utf8').on('data', (d) => {
      isi += d;
    });
    minta.on('end', () => {
      if (minta.url?.startsWith('/gemini')) gemini(isi, jawab);
      else if (minta.url?.startsWith('/midtrans/')) bacaMidtrans(minta, isi, jawab);
      else if (minta.url?.startsWith('/bayar/')) halamanBayar(minta.url, jawab);
      else jawab.writeHead(201).end();
    });
  });
  await new Promise<void>((siap) => server.listen(3199, '127.0.0.1', siap));
  return () => new Promise((selesai) => server.close(selesai));
}

/** Membuka tagihan, menyorot kamar 101, lalu menjawab dalam dua potong dengan jeda. */
function gemini(isi: string, jawab: ServerResponse) {
  const kirim = (data: { event_type: string } & Record<string, unknown>) =>
    jawab.write(`event: ${data.event_type}\ndata: ${JSON.stringify(data)}\n\n`);
  const tutup = (status: string) => {
    const usage = { total_input_tokens: 900, total_output_tokens: 60 };
    kirim({ event_type: 'interaction.completed', interaction: { status, usage } });
    jawab.end();
  };
  jawab.writeHead(200, { 'content-type': 'text/event-stream' });
  const hasil = isi.split('"function_result"').length - 1;
  const panggil = (name: string, isian: object) => {
    const step = { type: 'function_call', id: `p${hasil}`, name, arguments: isian };
    kirim({ event_type: 'step.start', index: 0, step });
    tutup('requires_action');
  };
  if (hasil === 0) return panggil('daftar_tagihan', { status: 'menunggak' });
  if (hasil === 1 && isi.includes('sorot_3d')) return panggil('sorot_3d', { kamar: ['101'] });
  const potong = (text: string) => kirim({ event_type: 'step.delta', index: 0, delta: { type: 'text', text } });
  kirim({ event_type: 'step.start', index: 0, step: { type: 'model_output' } });
  potong('Satu penghuni menunggak, ');
  setTimeout(() => {
    potong('yaitu penghuni kamar 101.');
    kirim({ event_type: 'step.stop', index: 0 });
    tutup('completed');
  }, 2500);
}
