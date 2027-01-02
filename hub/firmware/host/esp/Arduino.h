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
  void setRxBufferSize(size_t) {}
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
  template <class... T> void printf(const char *format, T... values) { ::printf(format, values...), fflush(stdout); }
  void flush() { fflush(stdout); }
};
inline FakeSerial Serial;
// What a restart leaves in memory but a power cut does not: the file "rtc", written only by a restart, and read once.
#define RTC_NOINIT_ATTR __attribute__((section("__DATA,rtc"), used))
extern char rtcFrom __asm("section$start$__DATA$rtc"), rtcTo __asm("section$end$__DATA$rtc");
__attribute__((no_sanitize("address"))) inline void rtcKeep(bool save) {
  static char bytes[256];
  size_t count = std::min<size_t>(&rtcTo - &rtcFrom, sizeof bytes);
  if (save) {
    for (size_t i = 0; i < count; i++) bytes[i] = (&rtcFrom)[i];
    std::ofstream("rtc", std::ios::binary).write(bytes, count);
  } else if (std::ifstream in("rtc", std::ios::binary); in) {
    in.read(bytes, count), ::remove("rtc");
    for (size_t i = 0; i < count; i++) (&rtcFrom)[i] = bytes[i];
  }
}
// The hub's own clock: setting it leaves this Mac's alone. It begins at 0, and goes on through a restart but not through a power cut.
inline time_t (*const realTime)(time_t *) = ::time;
RTC_NOINIT_ATTR inline time_t clockOffset = -realTime(nullptr);
struct FakeEsp {
  FakeEsp() { rtcKeep(false); }
  unsigned getFreeHeap() { return 160000; }
  unsigned getMinFreeHeap() { return 150000; }
  unsigned getMaxAllocHeap() { return 140000; }
  void restart() { rtcKeep(true), puts("#restart"), fflush(stdout), exit(7); }
};
inline FakeEsp ESP;
enum { ESP_OK };
inline int esp_reset_reason() { return 1; }

// The wires between a hub's two boards: a socket whose number is in WIRES. WIRES_BAD=<n>: about one byte in so many is lost or wrong.
struct FakeWires {
  int at = getenv("WIRES") ? atoi(getenv("WIRES")) : -1, bad = getenv("WIRES_BAD") ? atoi(getenv("WIRES_BAD")) : 0;
  void setRxBufferSize(size_t) {}
  void setTxBufferSize(size_t) {}
  // HUB_WIRED_AT=<tx>: the other board is at these pins, and on others there is nobody.
  bool wired = true;
  void begin(int, int, int, int tx) { wired = !getenv("HUB_WIRED_AT") || atoi(getenv("HUB_WIRED_AT")) == tx; if (at >= 0) fcntl(at, F_SETFL, O_NONBLOCK); }
  void end() {}
  int read() {
    unsigned char c;
    if (at < 0 || !wired || ::read(at, &c, 1) != 1) return -1;
    if (bad && !arc4random_uniform(bad)) return arc4random_uniform(2) ? read() : int(arc4random_uniform(256));
    return c;
  }
  size_t availableForWrite() { return at < 0 ? 0 : 4096; }
  size_t write(const uint8_t *d, size_t n) { return !wired ? n : ::write(at, d, n) > 0 ? n : 0; }
};
inline FakeWires Serial1;
enum { SERIAL_8N1, INPUT_PULLDOWN, INPUT_PULLUP };
inline void pinMode(int, int) {}
inline int digitalRead(int) { return access("button", F_OK) != 0; }  // a file "button": somebody holds it
inline void delayMicroseconds(int) {}
inline uint32_t esp_random() { return arc4random(); }
inline void configTime(int, int, const char *) {}

inline time_t hubTime(time_t *) { return time(nullptr) + clockOffset; }
inline int setHubTime(const timeval *to, void *) { return clockOffset = to->tv_sec - time(nullptr), 0; }
#define time(where) hubTime(where)
#define settimeofday(to, zone) setHubTime(to, zone)
/** This stand-in never reaches the internet's time: somebody has to tell it. */
inline void configTzTime(const char *, const char *) {}
