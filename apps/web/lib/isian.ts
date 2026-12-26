/** Isi formulir sebagai teks. Pemeriksaannya dilakukan API, supaya aturannya hanya satu. */
export function isian<K extends string>(formulir: HTMLFormElement, ...kolom: K[]): Record<K, string> {
  const data = new FormData(formulir);
  return Object.fromEntries(kolom.map((k) => [k, String(data.get(k) ?? '')])) as Record<K, string>;
}
