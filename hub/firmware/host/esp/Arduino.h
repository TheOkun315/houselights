// The little of the ESP32 that the hub program uses, on a Mac, so the real main.cpp can be tried without a board. Zigbee is a
// list of made-up lights that do as they are told; Wi-Fi is this Mac's own network. See ../run.sh.
#pragma once
#include <CommonCrypto/CommonDigest.h>
#include <CommonCrypto/CommonHMAC.h>
#include <arpa/inet.h>
#include <cstdarg>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <errno.h>
#include <fcntl.h>
#include <fstream>
#include <functional>
#include <initializer_list>
#include <map>
#include <mutex>
#include <netinet/tcp.h>
#include <string>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
#include <vector>

inline uint32_t millis() {
  static timespec start = [] { timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t; }();
  timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return (t.tv_sec - start.tv_sec) * 1000 + (t.tv_nsec - start.tv_nsec) / 1000000;
}
inline void delay(uint32_t ms) { usleep(ms * 1000); }
template <class T> T constrain(T v, T low, T high) { return v < low ? low : v > high ? high : v; }
inline void esp_fill_random(void *to, size_t count) { arc4random_buf(to, count); }

struct String : std::string {
  using std::string::string;
  String(const std::string &s) : std::string(s) {}
};

// "USB" is this terminal.
struct FakeSerial {
  void setTxTimeoutMs(int) {}
  void begin(int) { fcntl(0, F_SETFL, O_NONBLOCK); }
  int next = -1;
  int available() {
    unsigned char c;
    if (next < 0 && ::read(0, &c, 1) == 1) next = c;
    return next >= 0;
  }
  int read() { int c = next; next = -1; return c; }
  void print(const char *text) { fputs(text, stdout), fflush(stdout); }
  void println(const char *text) { puts(text), fflush(stdout); }
  void flush() { fflush(stdout); }
};
inline FakeSerial Serial;
struct FakeEsp {
  uint64_t getEfuseMac() { return 0xF6E5D4C3B2A1ULL; }
  unsigned getFreeHeap() { return 160000; }
  unsigned getMinFreeHeap() { return 150000; }
  unsigned getMaxAllocHeap() { return 140000; }
  void restart() { puts("#restart"), fflush(stdout), exit(7); }
};
inline FakeEsp ESP;
inline int esp_reset_reason() { return 1; }

// The hub's own clock: setting it leaves this Mac's alone.
inline time_t clockOffset;
inline time_t hubTime(time_t *) { return time(nullptr) + clockOffset; }
inline int setHubTime(const timeval *to, void *) { return clockOffset = to->tv_sec - time(nullptr), 0; }
#define time(where) hubTime(where)
#define settimeofday(to, zone) setHubTime(to, zone)
/** This stand-in never reaches the internet's time: somebody has to tell it. */
inline void configTzTime(const char *, const char *) {}
