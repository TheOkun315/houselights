#pragma once
enum { MBEDTLS_MD_SHA256 };
inline int mbedtls_md_info_from_type(int t) { return t; }
inline void mbedtls_md_hmac(int, const uint8_t *k, size_t kn, const uint8_t *t, size_t tn, uint8_t *out) { CCHmac(kCCHmacAlgSHA256, k, kn, t, tn, out); }
