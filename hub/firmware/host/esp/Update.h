#pragma once
#include "Arduino.h"
/** The new program goes into the file "update.bin". */
struct FakeUpdate {
  std::ofstream out;
  bool begin(size_t size) { out.open("update.bin", std::ios::binary | std::ios::trunc); return size < 3u << 20; }
  size_t write(uint8_t *d, size_t n) { out.write((char *)d, n); return n; }
  void abort() { out.close(), ::remove("update.bin"); }
  bool end(bool) { out.close(); return true; }
  const char *errorString() { return "?"; }
};
inline FakeUpdate Update;
