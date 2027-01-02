#pragma once
#include "Arduino.h"
inline int mbedtls_sha1(const unsigned char *d, size_t n, unsigned char *out) { return CC_SHA1(d, CC_LONG(n), out), 0; }
