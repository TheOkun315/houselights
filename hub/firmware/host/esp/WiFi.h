#pragma once
#include "Arduino.h"
enum { WIFI_REASON_NO_AP_FOUND = 201, WIFI_REASON_AUTH_FAIL = 202, WIFI_REASON_4WAY_HANDSHAKE_TIMEOUT = 15, WIFI_REASON_HANDSHAKE_TIMEOUT = 204 };
enum { WIFI_POWER_8_5dBm = 34 };
enum { WIFI_AUTH_OPEN = 0 };
enum { WIFI_OFF, WIFI_STA, WIFI_AP, WIFI_AP_STA, WIFI_PS_MIN_MODEM, WIFI_ALL_CHANNEL_SCAN, WIFI_FAST_SCAN, ARDUINO_EVENT_WIFI_STA_DISCONNECTED, ARDUINO_EVENT_WIFI_STA_GOT_IP, WIFI_SCAN_RUNNING = -1 };
typedef int WiFiEvent_t;
struct WiFiEventInfo_t { struct { uint8_t reason; } wifi_sta_disconnected; };
struct IPAddress {
  std::string text;
  String toString() const { return text; }
};
/** The network "Church" is there and its password is "long enough"; no other is. */
struct FakeWiFi {
  std::function<void(WiFiEvent_t, WiFiEventInfo_t)> lost;
  bool on = false;
  bool isConnected() { return on; }
  // HUB_ADDRESS: this Mac's own address, for real panels on the network; else only this Mac reaches it.
  IPAddress localIP() { return {getenv("HUB_ADDRESS") ? getenv("HUB_ADDRESS") : "127.0.0.1"}; }
  IPAddress broadcastIP() { return {getenv("HUB_ADDRESS") ? "255.255.255.255" : "127.0.0.1"}; }
  int RSSI() { return -58; }
  void disconnect(bool = false) { on = false; }
  bool mode(int) { return true; }
  void persistent(bool) {}
  void setHostname(const char *) {}
  void setSleep(int) {}
  void setTxPower(int) {}
  void setScanMethod(int) {}
  void setAutoReconnect(bool) {}
  void onEvent(std::function<void(WiFiEvent_t, WiFiEventInfo_t)> f, int event) { if (event == ARDUINO_EVENT_WIFI_STA_DISCONNECTED) lost = f; }
  // HUB_MOVED: the network is no longer where the hub knew it, and not anywhere else. Each try is written to "tries", a line each.
  uint8_t place[6] = {2, 1, 2, 3, 4, 5};
  uint8_t *BSSID() { return on ? place : nullptr; }
  int channel() { return on ? 6 : 0; }
  // A look at one channel takes a moment.
  uint32_t lookAt = 0;
  int scanNetworks(bool, bool, bool, uint32_t, uint8_t, const char *, const uint8_t *) {
    std::ofstream("tries", std::ios::app) << "look\n";
    lookAt = millis();
    return WIFI_SCAN_RUNNING;
  }
  int scanComplete() { return millis() - lookAt < 100 ? WIFI_SCAN_RUNNING : around ? around = 0, 3 : getenv("HUB_MOVED") ? 0 : 1; }
  void scanDelete() {}
  // A look around finds three networks, one of them open.
  int around = 0;
  int scanNetworks(bool) { return lookAt = millis(), around = 1, WIFI_SCAN_RUNNING; }
  String SSID() { return std::string(on ? "Church" : ""); }
  String SSID(int i) { return std::string(i ? i > 1 ? "Café" : "Elsewhere" : "Church"); }
  int RSSI(int i) { return -50 - 15 * i; }
  int encryptionType(int i) { return i == 2 ? 0 : 3; }
  // The hub's own network, which here is this Mac: "own" says what it is called and its password.
  bool softAP(const char *name, const char *password) { return std::ofstream("own") << name << "\t" << password << "\n", true; }
  bool softAPdisconnect(bool) { return ::remove("own"), true; }
  IPAddress softAPIP() { return {"127.0.0.1"}; }
  void begin(const char *name, const char *password, int channel = 0, const uint8_t * = nullptr) {
    std::ofstream("tries", std::ios::app) << (channel ? "join\n" : "search\n");
    if (getenv("HUB_MOVED")) return;
    int why = strcmp(name, "Church") ? WIFI_REASON_NO_AP_FOUND : strcmp(password, "long enough") ? WIFI_REASON_AUTH_FAIL : 0;
    on = !why;
    if (why && lost) lost(0, {{(uint8_t)why}});
  }
};
inline FakeWiFi WiFi;
struct NetworkClient {
  int at = -1;
  int fd() const { return at; }
  void clear() {}
  void stop() { if (at >= 0) close(at); at = -1; }
  explicit operator bool() const { return at >= 0; }
};
struct NetworkServer {
  uint16_t port;
  int at = -1;
  NetworkServer(uint16_t p) : port(p) {}
  void begin() {
    at = socket(AF_INET, SOCK_STREAM, 0);
    int yes = 1;
    setsockopt(at, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof yes);
    sockaddr_in a{};
    a.sin_family = AF_INET, a.sin_port = htons(port), a.sin_addr.s_addr = htonl(getenv("HUB_ADDRESS") ? INADDR_ANY : INADDR_LOOPBACK);
    if (bind(at, (sockaddr *)&a, sizeof a) || listen(at, 4)) return close(at), void(at = -1);  // two hubs on one Mac: the program tries again
    fcntl(at, F_SETFL, O_NONBLOCK);
  }
  operator bool() { return at >= 0; }
  void end() { if (at >= 0) close(at); at = -1; }
  void setNoDelay(bool) {}
  NetworkClient accept() {
    NetworkClient c;
    c.at = ::accept(at, nullptr, nullptr);
    int yes = 1;
    if (c.at >= 0) setsockopt(c.at, SOL_SOCKET, SO_NOSIGPIPE, &yes, sizeof yes);
    return c;
  }
};
struct NetworkUDP {
  int at = socket(AF_INET, SOCK_DGRAM, 0);
  sockaddr_in to{};
  NetworkUDP() {
    int yes = 1;
    setsockopt(at, SOL_SOCKET, SO_BROADCAST, &yes, sizeof yes);
  }
  int beginPacket(IPAddress ip, uint16_t port) {
    to.sin_family = AF_INET, to.sin_port = htons(port), inet_pton(AF_INET, ip.text.c_str(), &to.sin_addr);
    return 1;
  }
  size_t write(const uint8_t *d, size_t n) { return sendto(at, d, n, 0, (sockaddr *)&to, sizeof to); }
  int endPacket() { return 1; }
};
