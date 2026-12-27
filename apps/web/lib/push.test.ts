import { expect, test } from 'vitest';
import { perangkatApple } from './push';

test('iPhone dan iPad dikenali, Mac tidak', () => {
  expect(perangkatApple('Mozilla/5.0 (iPhone; CPU iPhone OS 26_0 like Mac OS X)', 5)).toBe(true);
  expect(perangkatApple('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/26.0 Safari/605.1.15', 5)).toBe(true);
  expect(perangkatApple('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/26.0 Safari/605.1.15', 0)).toBe(false);
  expect(perangkatApple('Mozilla/5.0 (Linux; Android 16; Pixel 9) Chrome/143.0 Mobile', 5)).toBe(false);
});
