export const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const IKON = {
  lunas: '<path d="M3 8.5l3.2 3.2L13 5"/>',
  segera: '<circle cx="8" cy="8" r="6"/><path d="M8 4.5V8l2.4 1.6"/>',
  menunggak: '<path d="M8 2.5v7M8 12.6v.4"/>',
  kosong: '<circle cx="8" cy="8" r="4.5"/>',
  rusak: '<path d="M13.5 4.2a3.6 3.6 0 0 1-4.9 4.3L4.4 13a1.6 1.6 0 0 1-2.3-2.3l4.4-4.2a3.6 3.6 0 0 1 4.3-4.9L8.7 3.8l.6 2 2 .6z"/>',
  kembali: '<path d="M10 3L5 8l5 5"/>',
};
export const ikon = (n) => `<svg class="ikon" viewBox="0 0 16 16" aria-hidden="true">${IKON[n]}</svg>`;
export const baris = (k, v, cls = '') => `<div class="baris ${cls}"><dt>${k}</dt><dd>${v}</dd></div>`;
