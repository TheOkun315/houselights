#pragma once
typedef CC_SHA256_CTX mbedtls_sha256_context;
inline void mbedtls_sha256_init(mbedtls_sha256_context *) {}
inline void mbedtls_sha256_free(mbedtls_sha256_context *) {}
inline void mbedtls_sha256_starts(mbedtls_sha256_context *c, int) { CC_SHA256_Init(c); }
inline void mbedtls_sha256_update(mbedtls_sha256_context *c, const uint8_t *d, size_t n) { CC_SHA256_Update(c, d, (CC_LONG)n); }
inline void mbedtls_sha256_finish(mbedtls_sha256_context *c, uint8_t *out) { CC_SHA256_Final(out, c); }
inline int mbedtls_sha256(const unsigned char *from, size_t size, unsigned char *to, int) { return CC_SHA256(from, size, to), 0; }
