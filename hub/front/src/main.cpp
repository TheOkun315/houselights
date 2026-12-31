// The Wi-Fi half of a LightUsher main hub. One radio cannot do Wi-Fi and Zigbee well (hub/README.md), so a second board does the Wi-Fi: it carries
// lines between the network and the hub over two wires, and knows nothing. The hub keeps the key and the network's password, tells the password after
// each start, and checks everybody who calls. Nothing is stored here.
//
// Every line on the wires ends with * and two hex digits, the sum of its characters; a line with a wrong sum is thrown away.
// To the hub:   F<version>\t<state>\t<address>\t<signal>   every second; state is none, joining, on, no-network or wrong-password
//               O<n> somebody has called on line n (0 to 7), C<n> has hung up, L<n><text> says a line; T<seconds> the time from the internet
// From the hub: J<network>\t<password>, S<n><text> say a line to n, X<n> hang up, B<text> shout to the whole network
#include <Arduino.h>
#include <WiFi.h>
#include <esp_sntp.h>
#include <lwip/sockets.h>
#include <string>

static const uint16_t PORT = 7703;
static const size_t LINE_MOST = 1500;
static const int CALLERS = 8;

struct Caller {
  NetworkClient net;
  std::string line;
  bool there = false;
};
static Caller callers[CALLERS];
static NetworkServer server(PORT);
static NetworkUDP udp;
static std::string network;
static volatile uint8_t failure;
static volatile bool timeCame;

static void toHub(const std::string &text) {
  uint8_t sum = 0;
  for (char c : text) sum += c;
  char end[6];
  snprintf(end, sizeof end, "*%02x\n", sum);
  Serial1.print((text + end).c_str());
}

static void hangUp(int n, bool tell) {
  callers[n].net.stop();
  if (callers[n].there && tell) toHub("C" + std::to_string(n));
  callers[n].there = false, callers[n].line.clear();
}

static void sayState() {
  bool on = WiFi.isConnected();
  int why = failure;
  const char *state = network.empty() ? "none" : on ? "on" : why == WIFI_REASON_NO_AP_FOUND ? "no-network"
      : why == WIFI_REASON_AUTH_FAIL || why == WIFI_REASON_4WAY_HANDSHAKE_TIMEOUT || why == WIFI_REASON_HANDSHAKE_TIMEOUT ? "wrong-password" : "joining";
  toHub(std::string("F1\t") + state + "\t" + (on ? WiFi.localIP().toString().c_str() : "") + "\t" + (on ? std::to_string(WiFi.RSSI()) : ""));
}

static void join(const std::string &rest) {
  size_t tab = rest.find('\t');
  if (tab == std::string::npos) return;
  for (int n = 0; n < CALLERS; n++) hangUp(n, true);
  server.end();
  WiFi.disconnect(true);
  network = rest.substr(0, tab), failure = 0;
  if (network.empty()) return (void)WiFi.mode(WIFI_OFF);
  WiFi.persistent(false);
  WiFi.setHostname("houselights-hub");
  WiFi.mode(WIFI_STA);
  WiFi.setSleep(false);  // it has nothing else to do, and lights should not wait
  WiFi.setAutoReconnect(true);
  WiFi.setScanMethod(WIFI_ALL_CHANNEL_SCAN);
  WiFi.begin(network.c_str(), rest.c_str() + tab + 1);
#ifdef LESS_POWER
  WiFi.setTxPower(WIFI_POWER_8_5dBm);
#endif
}

static void onHubLine(const std::string &line) {
  char what = line[0];
  if (what == 'J') return join(line.substr(1));
  if (what == 'B') {
    std::string text = line.substr(1) + "\n";
    if (WiFi.isConnected() && udp.beginPacket(WiFi.broadcastIP(), PORT)) udp.write((const uint8_t *)text.data(), text.size()), udp.endPacket();
    return;
  }
  int n = line.size() > 1 ? line[1] - '0' : -1;
  if (n < 0 || n >= CALLERS || !callers[n].there) return;
  if (what == 'X') return hangUp(n, false);
  if (what != 'S') return;
  std::string text = line.substr(2) + "\n";
  if (send(callers[n].net.fd(), text.data(), text.size(), MSG_DONTWAIT) != (ssize_t)text.size()) hangUp(n, true);  // never wait for one who does not listen
}

static bool holdsHigh(int pin) {
  pinMode(pin, INPUT_PULLDOWN);
  delay(2);
  for (int i = 0; i < 50; i++, delayMicroseconds(100))
    if (!digitalRead(pin)) return false;
  return true;
}

/** The two wires may be either way round: a line that speaks rests high, also against a weak pull to ground. Looks before it speaks itself. */
static void findHub() {
  Serial1.end();
  int from = FROM_HUB, to = TO_HUB;
  if (!holdsHigh(from) && holdsHigh(to)) std::swap(from, to);
  Serial1.setRxBufferSize(4096), Serial1.setTxBufferSize(4096);
  Serial1.begin(460800, SERIAL_8N1, from, to);
}

static uint32_t hubAt;  // when it last said something, 0 for never

static void serviceHub() {
  static std::string line;
  while (Serial1.available()) {
    char c = Serial1.read();
    if (c != '\n') {
      if (line.size() < LINE_MOST + 20) line += c;
      continue;
    }
    size_t end = line.size() > 3 ? line.size() - 3 : 0;
    uint8_t sum = 0;
    for (size_t i = 0; i < end; i++) sum += line[i];
    if (end && line[end] == '*' && strtoul(line.c_str() + end + 1, nullptr, 16) == sum) hubAt = millis() | 1, onHubLine(line.substr(0, end));
    line.clear();
  }
}

static void serviceWifi() {
  static bool wasOn;
  static uint32_t listenAt;
  bool on = WiFi.isConnected();
  if (on != wasOn) {
    wasOn = on, sayState();
    if (!on) {
      for (int n = 0; n < CALLERS; n++) hangUp(n, true);
      server.end();
    }
  }
  if (!on) return;
  if (!server) {
    if (millis() - listenAt < 1000) return;
    listenAt = millis();
    server.end(), server.begin(), server.setNoDelay(true);
    if (!server) return;
  }
  if (NetworkClient visitor = server.accept()) {
    int n = 0;
    while (n < CALLERS && callers[n].there) n++;
    if (n == CALLERS) visitor.stop();  // the hub hangs up on strangers after five seconds, and then there is room
    else callers[n].net = visitor, callers[n].there = true, callers[n].line.clear(), toHub("O" + std::to_string(n));
  }
  for (int n = 0; n < CALLERS; n++) {
    Caller &c = callers[n];
    if (!c.there) continue;
    char part[256];
    int got = recv(c.net.fd(), part, sizeof part, MSG_DONTWAIT);
    for (int i = 0; i < got; i++) {
      if (part[i] == '\r') continue;
      if (part[i] != '\n') {
        if (c.line.size() <= LINE_MOST) c.line += part[i];
        continue;
      }
      if (!c.line.empty() && c.line.size() <= LINE_MOST) toHub("L" + std::to_string(n) + c.line);
      c.line.clear();
    }
    if (got == 0 || (got < 0 && errno != EAGAIN && errno != EWOULDBLOCK)) hangUp(n, true);
  }
}

void setup() {
  Serial.begin(115200);
  findHub();
  WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t info) { failure = info.wifi_sta_disconnected.reason; }, ARDUINO_EVENT_WIFI_STA_DISCONNECTED);
  WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t) { failure = 0; }, ARDUINO_EVENT_WIFI_STA_GOT_IP);
  sntp_set_time_sync_notification_cb([](timeval *) { timeCame = true; });
  configTime(0, 0, "pool.ntp.org");
}

void loop() {
  static uint32_t stateAt;
  if (millis() - stateAt > 1000) {
    stateAt = millis(), sayState();
    Serial.printf("wifi-half 1 %s\n", network.empty() ? "waits for the hub" : WiFi.isConnected() ? "on" : "joining");
  }
  if (timeCame) timeCame = false, toHub("T" + std::to_string((long long)time(nullptr)));
  static uint32_t lookedAt;
  if (!hubAt && millis() - lookedAt > 5000) lookedAt = millis(), findHub();
  serviceHub();
  serviceWifi();
  delay(1);
}
