// A key that two sides agree on in the open, and that nobody who listened can work out afterwards (X25519, RFC 7748). After TweetNaCl's crypto_scalarmult by
// Bernstein, van Gastel, Janssen, Lange, Schwabe and Smetsers, which is in the public domain. Takes the same time whatever the key is.
// Tried with the numbers of the standard by hub/link/test_x25519.cpp, and against the page's and LightUsher's own by their tests.
#pragma once
#include <cstdint>
#include <cstring>

namespace x25519 {
typedef int64_t Field[16];

static void carry(Field o) {
  for (int i = 0; i < 16; i++) {
    o[i] += 65536;
    int64_t c = o[i] >> 16;
    o[(i + 1) * (i < 15)] += c - 1 + 37 * (c - 1) * (i == 15);
    o[i] -= c * 65536;
  }
}
static void swapIf(Field p, Field q, int b) {
  int64_t c = ~(int64_t(b) - 1);
  for (int i = 0; i < 16; i++) {
    int64_t t = c & (p[i] ^ q[i]);
    p[i] ^= t, q[i] ^= t;
  }
}
static void pack(uint8_t *o, const Field n) {
  Field m, t;
  for (int i = 0; i < 16; i++) t[i] = n[i];
  carry(t), carry(t), carry(t);
  for (int j = 0; j < 2; j++) {
    m[0] = t[0] - 0xffed;
    for (int i = 1; i < 15; i++) m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1), m[i - 1] &= 0xffff;
    m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
    int b = (m[15] >> 16) & 1;
    m[14] &= 0xffff;
    swapIf(t, m, 1 - b);
  }
  for (int i = 0; i < 16; i++) o[2 * i] = t[i] & 0xff, o[2 * i + 1] = t[i] >> 8;
}
static void add(Field o, const Field a, const Field b) { for (int i = 0; i < 16; i++) o[i] = a[i] + b[i]; }
static void sub(Field o, const Field a, const Field b) { for (int i = 0; i < 16; i++) o[i] = a[i] - b[i]; }
static void mul(Field o, const Field a, const Field b) {
  int64_t t[31] = {};
  for (int i = 0; i < 16; i++) for (int j = 0; j < 16; j++) t[i + j] += a[i] * b[j];
  for (int i = 0; i < 15; i++) t[i] += 38 * t[i + 16];
  for (int i = 0; i < 16; i++) o[i] = t[i];
  carry(o), carry(o);
}

/** `out` = `secret` times `point`; without a point, times the base: the public half of a secret. False for a point that gives away nothing but zero. */
static bool times(uint8_t out[32], const uint8_t secret[32], const uint8_t *point = nullptr) {
  static const uint8_t BASE[32] = {9};
  static const Field A24 = {0xDB41, 1};
  uint8_t z[32];
  memcpy(z, secret, 32);
  z[31] = (z[31] & 127) | 64, z[0] &= 248;
  if (!point) point = BASE;
  Field x, a = {1}, b, c = {}, d = {1}, e, f;
  for (int i = 0; i < 16; i++) x[i] = point[2 * i] + (int64_t(point[2 * i + 1]) << 8);
  x[15] &= 0x7fff;
  memcpy(b, x, sizeof b);
  for (int i = 254; i >= 0; i--) {
    int r = (z[i >> 3] >> (i & 7)) & 1;
    swapIf(a, b, r), swapIf(c, d, r);
    add(e, a, c), sub(a, a, c), add(c, b, d), sub(b, b, d);
    mul(d, e, e), mul(f, a, a), mul(a, c, a), mul(c, b, e);
    add(e, a, c), sub(a, a, c), mul(b, a, a), sub(c, d, f);
    mul(a, c, A24), add(a, a, d), mul(c, c, a), mul(a, d, f), mul(d, b, x), mul(b, e, e);
    swapIf(a, b, r), swapIf(c, d, r);
  }
  Field inverse;
  memcpy(inverse, c, sizeof inverse);
  for (int i = 253; i >= 0; i--) {
    mul(inverse, inverse, inverse);
    if (i != 2 && i != 4) mul(inverse, inverse, c);
  }
  mul(a, a, inverse);
  pack(out, a);
  uint8_t any = 0;
  for (int i = 0; i < 32; i++) any |= out[i];
  return any;
}
}  // namespace x25519
