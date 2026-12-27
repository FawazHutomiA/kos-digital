import { createServer } from 'node:http';

/** Pengganti layanan push milik Google dan Apple, supaya uji tidak mengirim apa pun keluar. */
export default async function pushTiruan() {
  const server = createServer((minta, jawab) => {
    minta.resume();
    jawab.writeHead(201).end();
  });
  await new Promise<void>((siap) => server.listen(3199, '127.0.0.1', siap));
  return () => new Promise((selesai) => server.close(selesai));
}
