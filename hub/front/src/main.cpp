// The Wi-Fi half of a LightUsher main hub. One radio cannot do Wi-Fi and Zigbee well (hub/README.md), so a second board does the Wi-Fi: it carries
// lines between the network and the hub over two wires, and knows nothing. The hub keeps the key and the network's password, tells the password after
// each start, and checks everybody who calls. Nothing is stored here but this program.
//
// What goes over the wires are the messages of link/link.h, each delivered once and in order. A caller is a place (0 to 7) and a number that is new
// for every caller, one byte each, so that nothing said to one can reach the next one on that place. When the two boards begin anew, everybody is hung up on.
// To the hub:   F<version>\t<board>\t<state>\t<address>\t<signal>  every 2 s and when it changes; state: none, joining, on, no-network, wrong-password
//               O<caller>  somebody calls     C<caller>  has hung up     L<caller><line>  says a line     T<seconds>  the time, from the internet
//               (F ends with <network>, the one this is about)
//               B<caller><bytes>  part of a program for the hub, after G     W<network>\t<signal>\t<1: has a password>  one it has seen, after Q; W alone: that is all
// From the hub: J<network>\t<password>     N<line>  shout it to the whole network
//               S<caller><lines>  say them     X<caller>  hang up     K<caller>  has proven the key: does not have to make room for somebody else
//               G<caller><size, 4 bytes>  what comes next from them is a program for the hub, that many bytes; A<caller><4 bytes>  so many are written
//               P<name>\t<password>  opens a network of our own, for a phone to set the hub up; P alone closes it     Q  looks which networks there are
//               U<caller><size, 4 bytes><SHA-256 in hex>  what comes next from them is a program for this board, which answers them itself
#include <Arduino.h>
#include <Update.h>
#include <WiFi.h>
#include <esp_ota_ops.h>
#include <esp_sntp.h>
#include <lwip/sockets.h>
#include <mbedtls/sha256.h>
#include <string>

#include "link.h"
#include "web.h"

static const char *VERSION = "4";
static const uint16_t PORT = 7703;
static const size_t LINE_MOST = 1400, PART = 1024, AHEAD = 6 * PART;
static const int CALLERS = 8;
static const uint32_t TRUST_MS = 180000;

struct Wires : Link::Port {
  int read() override { return Serial1.read(); }
  size_t room() override { return Serial1.availableForWrite(); }
  void write(const uint8_t *bytes, size_t count) override { Serial1.write(bytes, count); }
};
static Wires wires;
static Link *hub;

struct Caller {
  NetworkClient net;
  std::string line;
  bool there = false, proven = false, web = false;  // web: a browser with the hub's own page
  uint8_t number = 0;
  uint32_t since = 0, heardAt = 0;
  size_t left = 0, passed = 0, written = 0;  // of a program for the hub: still to come, passed on, and written there
};
static Caller callers[CALLERS];
static NetworkServer server(PORT);
static NetworkUDP udp;
static std::string network, password;
static volatile uint8_t failure;
static volatile bool timeCame;
static web::Door door;
static std::string ownCode;  // the password of our own network while it is open
static bool scanning;
static bool onTrial, reached;  // reached: somebody has proven the key to the hub through this board

// A new program is kept only when it has worked: see trust().
extern "C" bool verifyRollbackLater() { return true; }

static std::string who(int n) { return {char('0' + n), char(callers[n].number)}; }
static uint32_t four(const std::string &s, size_t at) {
  uint32_t v = 0;
  for (int i = 3; i >= 0; i--) v = v << 8 | uint8_t(s[at + i]);
  return v;
}

static void hangUp(int n, bool tell) {
  Caller &c = callers[n];
  c.net.stop();
  if (c.there && tell) hub->send("C" + who(n));
  c.there = c.proven = c.web = false, c.left = 0, c.line.clear();
}
static void hangUpAll(bool tell) { for (int n = 0; n < CALLERS; n++) hangUp(n, tell); }

static bool sayTo(int n, const std::string &what) {
  const std::string text = callers[n].web ? web::frame(what) : what;
  return send(callers[n].net.fd(), text.data(), text.size(), MSG_DONTWAIT) == (ssize_t)text.size();
}

static std::string state() {
  bool on = WiFi.isConnected();
  int why = failure;
  const char *state = network.empty() ? "none" : on ? "on" : why == WIFI_REASON_NO_AP_FOUND ? "no-network"
      : why == WIFI_REASON_AUTH_FAIL || why == WIFI_REASON_4WAY_HANDSHAKE_TIMEOUT || why == WIFI_REASON_HANDSHAKE_TIMEOUT ? "wrong-password" : "joining";
  return std::string(state) + "\t" + (on ? WiFi.localIP().toString().c_str() : "");
}
static void sayState() { hub->send(std::string("F") + VERSION + "\t" + FRONT_BOARD + "\t" + state() + "\t" + (WiFi.isConnected() ? std::to_string(WiFi.RSSI()) : "") + "\t" + network); }

static void join(const std::string &rest) {
  size_t tab = rest.find('\t');
  if (tab == std::string::npos) return;
  std::string name = rest.substr(0, tab), word = rest.substr(tab + 1);
  if (name == network && word == password) return;  // the hub has started again, and this board never left the network
  for (int n = 0; n < CALLERS; n++) if (!callers[n].web || ownCode.empty()) hangUp(n, true);  // who set this going from our own network wants to hear how it went
  server.end();
  WiFi.disconnect(true);
  network = name, password = word;
  failure = 0;
  if (network.empty()) return (void)WiFi.mode(ownCode.empty() ? WIFI_OFF : WIFI_AP);
  WiFi.persistent(false);
  WiFi.setHostname("houselights-hub");
  WiFi.mode(ownCode.empty() ? WIFI_STA : WIFI_AP_STA);
  WiFi.setSleep(false);  // it has nothing else to do, and lights should not wait
  WiFi.setAutoReconnect(true);
  WiFi.setScanMethod(WIFI_ALL_CHANNEL_SCAN);
  WiFi.begin(network.c_str(), password.c_str());
  WiFi.setTxPower(WIFI_POWER_8_5dBm);  // right beside the hub, full power drowns what the lights say; and small boards' antennas need it
}

/** <name>\t<password>: our own little network, or none. */
static void openOwn(const std::string &rest) {
  size_t tab = rest.find('\t');
  ownCode = tab == std::string::npos ? "" : rest.substr(tab + 1);
  if (ownCode.empty()) return (void)WiFi.softAPdisconnect(true);
  WiFi.persistent(false);
  WiFi.mode(network.empty() ? WIFI_AP : WIFI_AP_STA);
  WiFi.softAP(rest.substr(0, tab).c_str(), ownCode.c_str());
  WiFi.setTxPower(WIFI_POWER_8_5dBm);
}

static void serviceScan() {
  if (!scanning) return;
  static int next, found;  // what has not gone through waits for the next turn
  if (!next && (found = WiFi.scanComplete()) == WIFI_SCAN_RUNNING) return;
  for (; next < std::min(found, 20); next++)
    if (!hub->send(std::string("W") + WiFi.SSID(next).c_str() + "\t" + std::to_string(WiFi.RSSI(next)) + "\t" + (WiFi.encryptionType(next) == WIFI_AUTH_OPEN ? "0" : "1"))) return;
  if (!hub->send("W")) return;
  scanning = false, next = 0;
  WiFi.scanDelete();
}

/** A program for this board: the hub has checked who sends it, and says what it has to add up to. */
static void takeProgram(int n, size_t size, const std::string &sum) {
  Caller &c = callers[n];
  const char *trouble = nullptr;
  if (onTrial) trouble = "ERR:the last update is still on trial, wait three minutes\n";
  else if (!size || !Update.begin(size)) trouble = "ERR:no room for that program\n";
  if (trouble) return (void)sayTo(n, trouble);
  sayTo(n, "OK:send\n");
  mbedtls_sha256_context sha;
  mbedtls_sha256_init(&sha);
  mbedtls_sha256_starts(&sha, 0);
  static uint8_t part[4096];
  size_t got = 0;
  uint32_t at = millis();
  while (got < size && millis() - at < 15000) {
    hub->service(millis());
    std::string message;
    while (hub->next(message)) {}  // nothing else can be done meanwhile
    int count = recv(c.net.fd(), part, std::min(sizeof part, size - got), MSG_DONTWAIT);
    if (count == 0 || (count < 0 && errno != EAGAIN && errno != EWOULDBLOCK)) break;
    if (count < 0) { delay(2); continue; }
    at = millis();
    if (Update.write(part, count) != (size_t)count) break;
    mbedtls_sha256_update(&sha, part, count), got += count;
  }
  uint8_t is[32];
  mbedtls_sha256_finish(&sha, is);
  mbedtls_sha256_free(&sha);
  std::string hex;
  for (uint8_t b : is) { char two[3]; snprintf(two, sizeof two, "%02x", b); hex += two; }
  bool whole = got == size && hex == sum;
  if (!whole) Update.abort();
  if (!whole || !Update.end(true)) {
    sayTo(n, whole ? std::string("ERR:") + Update.errorString() + "\n" : "ERR:the program did not arrive whole\n");
    c.net.clear();
    delay(100);
    // What the hub said meanwhile was not heard, also whom it has hung up on: everybody calls anew, or their places would stay taken.
    return hangUpAll(true);
  }
  sayTo(n, "OK:updated\n");
  c.net.clear();
  delay(300);
  ESP.restart();
}

static void onHub(const std::string &m) {
  char what = m[0];
  if (what == 'J') return join(m.substr(1));
  if (what == 'P') return openOwn(m.substr(1));
  if (what == 'Q') return WiFi.scanNetworks(true), (void)(scanning = true);
  if (what == 'N') {
    std::string text = m.substr(1) + "\n";
    if (WiFi.isConnected() && udp.beginPacket(WiFi.broadcastIP(), PORT)) udp.write((const uint8_t *)text.data(), text.size()), udp.endPacket();
    return;
  }
  int n = m.size() > 2 ? m[1] - '0' : -1;
  if (n < 0 || n >= CALLERS || !callers[n].there || uint8_t(m[2]) != callers[n].number) return;  // somebody who has gone
  Caller &c = callers[n];
  if (what == 'S') { if (!sayTo(n, m.substr(3))) hangUp(n, true); }  // never wait for one who does not listen
  else if (what == 'X') hangUp(n, false);
  else if (what == 'K') c.proven = reached = true;
  else if (what == 'G' && m.size() == 7) c.left = four(m, 3), c.passed = c.written = 0;
  else if (what == 'A' && m.size() == 7) c.written = four(m, 3);
  else if (what == 'U' && m.size() == 71) takeProgram(n, four(m, 3), m.substr(7));
}

/** The two wires may be either way round: a line that speaks rests high, also against a weak pull to ground. Looks before it speaks itself. */
static void openWires() {
  auto speaks = [](int pin) {
    pinMode(pin, INPUT_PULLDOWN);
    delay(2);
    for (int i = 0; i < 50; i++, delayMicroseconds(100))
      if (!digitalRead(pin)) return false;
    return true;
  };
  Serial1.end();
  int from = FROM_HUB, to = TO_HUB;
  if (!speaks(from) && speaks(to)) std::swap(from, to);
  Serial1.setRxBufferSize(8192), Serial1.setTxBufferSize(4096);
  Serial1.begin(460800, SERIAL_8N1, from, to);
}

/** Somebody new, and the hub hears of it. When it is full, the one who has gone longest without proving the key makes room: strangers cannot keep LightUsher out. */
static void seat(NetworkClient &visitor, bool web) {
  static uint8_t numbers;
  int place = -1;
  for (int n = 0; n < CALLERS; n++) if (!callers[n].there) place = n;
  if (place < 0)
    for (int n = 0; n < CALLERS; n++)
      if (!callers[n].proven && (place < 0 || (int32_t)(callers[n].since - callers[place].since) < 0)) place = n;
  if (place < 0) return visitor.stop();
  hangUp(place, true);
  Caller &c = callers[place];
  c.net = visitor, c.there = true, c.web = web, c.since = millis(), c.number = ++numbers;
  if (!hub->send("O" + who(place))) hangUp(place, false);
}

static void serviceCallers() {
  static bool wasOn;
  static uint32_t listenAt;
  bool on = WiFi.isConnected();
  if (on != wasOn) {
    wasOn = on, sayState();
    if (!on) {
      for (int n = 0; n < CALLERS; n++) if (!callers[n].web || ownCode.empty()) hangUp(n, true);
      server.end();
    }
  }
  bool open = on || !ownCode.empty();
  door.service(open && hub->up(), ownCode);
  if (!open || !hub->up()) return;  // without the hub nobody can be answered
  if (on && !server && (!listenAt || millis() - listenAt > 1000)) listenAt = millis() | 1, server.end(), server.begin(), server.setNoDelay(true);
  // Numbers come back after 255 callers. With this pause that takes far longer than the line keeps something said to an earlier one.
  static uint32_t acceptedAt;
  if (millis() - acceptedAt >= 60) {
    NetworkClient visitor;
    if (door.next(visitor)) acceptedAt = millis(), seat(visitor, true);
    else if (on && server && (visitor = server.accept())) acceptedAt = millis(), seat(visitor, false);
  }
  static char part[PART];
  for (int n = 0; n < CALLERS; n++) {
    Caller &c = callers[n];
    bool stuck = false;
    if (!c.there) continue;
    if (c.web) {
      if (hub->waiting() > 8000) continue;
      bool stays = web::hear(c.net, c.line, [&](const std::string &line) { stuck |= line.size() > LINE_MOST || !hub->send("L" + who(n) + line); });
      if (!stays || stuck) hangUp(n, true);
      continue;
    }
    bool program = c.left;
    // The hub writes slower than Wi-Fi brings it; what it has not written yet waits in the sender.
    if (program ? c.passed - c.written >= AHEAD : hub->waiting() > 8000) continue;
    int got = recv(c.net.fd(), part, program ? std::min(sizeof part, c.left) : sizeof part, MSG_DONTWAIT);
    if (got > 0 && program) {
      if (hub->send("B" + who(n) + std::string(part, got))) c.passed += got, c.left -= got;
      else hangUp(n, true);
      continue;
    }
    for (int i = 0; i < got; i++) {
      if (part[i] == '\r') continue;
      if (part[i] != '\n') {
        if (c.line.size() <= LINE_MOST) c.line += part[i];
        continue;
      }
      if (!c.line.empty() && c.line.size() <= LINE_MOST && !hub->send("L" + who(n) + c.line)) { hangUp(n, true); break; }
      c.line.clear();
    }
    if (got == 0 || (got < 0 && errno != EAGAIN && errno != EWOULDBLOCK)) hangUp(n, true);
  }
}

/** A new program stays once somebody with the key has reached the hub through it, for only then can the next one come. Else the one before comes back. */
static void trust() {
  if (!onTrial) return;
  if (reached && hub->up() && WiFi.isConnected()) esp_ota_mark_app_valid_cancel_rollback(), onTrial = false;
  else if (millis() > TRUST_MS) esp_ota_mark_app_invalid_rollback_and_reboot(), onTrial = false;  // comes back only when there is none
}

void setup() {
  Serial.begin(115200);
  esp_ota_img_states_t is;
  onTrial = esp_ota_get_state_partition(esp_ota_get_running_partition(), &is) == ESP_OK && is == ESP_OTA_IMG_PENDING_VERIFY;
  hub = new Link(wires, esp_random());
  openWires();
  WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t info) { failure = info.wifi_sta_disconnected.reason; }, ARDUINO_EVENT_WIFI_STA_DISCONNECTED);
  WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t) { failure = 0; }, ARDUINO_EVENT_WIFI_STA_GOT_IP);
  sntp_set_time_sync_notification_cb([](timeval *) { timeCame = true; });
  configTime(0, 0, "pool.ntp.org");
}

void loop() {
  static uint32_t stateAt, lookedAt, sayAt, sessions, timeAt;
  static bool knowsTime;
  hub->service(millis());
  if (!hub->up() && !hub->sessions() && millis() - lookedAt > 5000) lookedAt = millis(), openWires();
  if (sessions != hub->sessions()) {
    sessions = hub->sessions();
    hangUpAll(false);  // the hub knows nothing of them any more
    sayState(), timeAt = 0;
  }
  std::string message;
  while (hub->next(message))
    if (!message.empty()) onHub(message);
  if (millis() - stateAt > 2000) stateAt = millis(), sayState();
  if (timeCame) timeCame = false, knowsTime = true, timeAt = 0;
  if (knowsTime && hub->up() && (!timeAt || millis() - timeAt > 600000)) timeAt = millis() | 1, hub->send("T" + std::to_string((long long)time(nullptr)));
  serviceCallers();
  serviceScan();
  trust();
  if (millis() - sayAt > 2000) {
    sayAt = millis();
    Serial.printf("HELLO:houselights-hub-wifi:%s:%s:%s\n", VERSION, FRONT_BOARD, !hub->up() ? "waits for the hub" : state().substr(0, state().find('\t')).c_str());
  }
  delay(1);
}
