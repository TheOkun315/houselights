#pragma once
#include "Arduino.h"
struct Preferences {
  std::map<std::string, std::string> kept;
  // HUB_KEEP=1: kept in the file "memory" over a restart.
  void begin(const char *) {
    std::ifstream in("memory");
    std::string k, hex;
    while (getenv("HUB_KEEP") && in >> k >> hex)
      for (size_t i = 1; i + 1 < hex.size(); i += 2) kept[k] += (char)strtol(hex.substr(i, 2).c_str(), nullptr, 16);
  }
  void save() {
    if (!getenv("HUB_KEEP")) return;
    std::ofstream out("memory");
    for (auto &[k, v] : kept) {
      out << k << " x";
      char two[3];
      for (unsigned char c : v) snprintf(two, 3, "%02x", c), out << two;
      out << "\n";
    }
  }
  // A file "full": nothing new of bytes fits, and what was there stays. Like the real one, it takes nothing of no length.
  size_t putBytes(const char *k, const void *d, size_t n) {
    if (!n || std::ifstream("full")) return 0;
    return kept[k].assign((const char *)d, n), save(), n;
  }
  bool isKey(const char *k) { return kept.count(k); }
  size_t getBytesLength(const char *k) { return kept.count(k) ? kept[k].size() : 0; }
  size_t getBytes(const char *k, void *d, size_t n) { memcpy(d, kept[k].data(), std::min(n, kept[k].size())); return n; }
  void putString(const char *k, const char *v) { kept[k] = v, save(); }
  String getString(const char *k, const char *other) { return kept.count(k) ? String(kept[k]) : String(other); }
  size_t putBool(const char *k, bool v) { return kept[k] = v ? "1" : "0", save(), 1; }
  bool getBool(const char *k, bool other) { return kept.count(k) ? kept[k] == "1" : other; }
  void putLong64(const char *k, int64_t v) { putString(k, std::to_string(v).c_str()); }
  int64_t getLong64(const char *k, int64_t other) { return kept.count(k) ? atoll(kept[k].c_str()) : other; }
  void clear() { kept.clear(), save(); }
  bool remove(const char *k) { bool was = kept.erase(k); return save(), was; }
};
