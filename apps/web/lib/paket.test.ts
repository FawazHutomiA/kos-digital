import { expect, test } from 'vitest';
import { yangDibuka } from './paket';

test('catatan akses bantuan mudah dibaca owner', () => {
  expect(yangDibuka('GET /kontrak/{kontrak}')).toBe('melihat penghuni dan kontraknya');
  expect(yangDibuka('PUT /penghuni/{penghuni}')).toBe('mencoba mengubah /penghuni/{penghuni}, dan ditolak');
  expect(yangDibuka('GET /ekspor')).toBe('mencoba membuka /ekspor');
});
