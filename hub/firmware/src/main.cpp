// Building hub: speaks Zigbee to wall switches and bulbs around the building, for LightUsher. See hub/README.md.
//
// One program for every hub. The main hub starts the building's Zigbee network and lets new switches in; the others join it
// and pass everything on. The first C5 board ran this on 29 Dec 2026.
//
// It is set up once over USB and then hangs anywhere there is power: the same lines go over Wi-Fi (TCP, port 7703), but only
// with somebody who proves the key LightUsher gave it over USB. It answers whoever has the key, so it needs no particular Mac.
//
// Over USB (115200, one line each; LightUsher or a person can type them):
//   HELLO              -> HELLO:houselights-hub:<program>:<chip>:<main|extra>:<name>   (also said every second)
//   HEALTH             -> HEALTH:<seconds up>:<why it last started>:<bytes free>:<least there ever was>:<biggest piece>
//   ZIGBEE             -> ZIGBEE:<network>:<channel>:<its short address>:<its long one>:<messages sent, as it numbers them>:<4 digits that
//                         differ when the key does>:<seconds since anything came in>, then NEAR:<short>:<long>:<signal>:<age> for each neighbour
//   NAME:<name>           up to 20 letters, shown on the screen
//   MAIN:<1|0>            this hub starts the network (1) or joins one (0); forgets its network and restarts
//   PAIR:<seconds>        lets new switches in, 0 to 180; only the main hub
//   (by itself)        -> PAIRING:<seconds>   somebody held the hub's own button: it lets new switches in, or with 0 stops that
//   LIGHTS             -> LIGHT:<address>:<endpoint>:<on|off|?> for each one it knows, then LIGHTS:<count>
//   SET:<address>:<endpoint>:<on|off>
//                      -> the light's own answer, LIGHT:...: never taken for granted
//   KNOW:<address:endpoint,...>  the lights an extra hub is to stand in for, or nothing
//                      -> OK:knows <count>. It then also takes SET and TIMES, and says STANDBY:<lights>:<1 while it hears the main hub>
//   COPY               the main hub's place, for the day it breaks -> COPY:<part>/<parts>:<hex>, sealed with the key
//   TAKE:<part>/<parts>:<hex>  that copy, for an extra hub -> OK:part <n>, at last OK:ready; then TAKE:now: it is the main hub of that network.
//                      The old one must be off by then, or have been told
//   RETIRE             another hub has the main hub's place: it forgets everything and joins that one
//   TIMES:<label>:<count>[:<latitude>:<longitude>]  and then so many lines
//   AT:<hhmm, or rise or set, with the minutes from it: set-15>:<days, 1 is Monday>:<on|off>:<* or address:endpoint,...>
//                         what it does by itself at set times, also with every Mac off, in place of what it had; main hub only.
//                         The place, in hundredths of a degree north and east, is for sunrise and sunset
//                      -> OK:times, or ERR, and then it goes on with the ones it had
//   CLOCK:<Unix seconds>:<time zone as POSIX writes it>
//                         the time, for a hub that cannot ask the internet; and the zone, which only LightUsher knows
//   SKIP:<Unix seconds>   leaves out what is set for that one moment; 0 takes that back
//   (after HELLO)      -> TIMES:<label or ->:<1 when it knows the time>:<next, or 0>:<skipped, or 0>:<last ran, or 0>:<lights
//                         then>:<of those, how many did not do it>
//   FORGET:<address>[:<endpoint>]
//                         takes a light off this hub's list, until somebody adds it again
//   NET:<network>\t<password>\t<key>
//                         joins this Wi-Fi; an empty network turns it off. USB only
//                      -> WIFI:<board>\t<state>\t<address>\t<signal>\t<network>   (also when it changes)
//
// Over Wi-Fi, before anything else (HMAC-SHA256 with the key, in hex; neither side ever sends the key):
//                      -> HELLO:...  then  CHALLENGE:<32 hex digits>
//   KEY:<of "hub:<challenge>:<the address it called>">:<32 hex digits of its own>
//                      -> OK:key:<of "house:<those digits>">, or ERR and the end
//   KEY:<of "room:...">   the same from a touch panel for one room, which may then only say HELLO, LIGHTS and SET
//   KEY:<of "ha:...">     the same from Home Assistant, with a key of its own: HMAC-SHA256 of "home-assistant" with the building's key, in hex.
//                         Nobody gets from that one to the building's, and it opens no more than a touch panel's does
//   UPDATE:<bytes>:<SHA-256>:<of "update:<challenge>:<SHA-256>">, then the program itself
//   FRONT:<bytes>:<SHA-256>:<of "front:<challenge>:<SHA-256>">, then the program for the board that does the Wi-Fi
//                      -> OK:updated and a restart. A new program nobody can reach within three minutes, or
//                         one that cannot start Zigbee, is given up again
//
// The hub's own page (http://<its address>), for who has no LightUsher, and for what LightUsher does not know: hub/link/web.h hands it out. A short press
// of the hub's button shows a code of eight letters on its screen, which is good for ten minutes and for five tries:
//   PAGE:<64 hex digits>  -> DOOR:<64 hex digits>, the two halves of a key for this visit; then
//   OPEN:<proof>       -> OK:page:<proof>, both made with the code; see openSession()
//                      From then on every line, both ways, is SEAL:<what it says, hidden>:<seal>, so that nobody on the network reads or changes any of it.
//   The page may say HELLO, LIGHTS, SET, PAIR, FORGET, NAME and what follows here. Nobody else may say that, but for NAMES and CALL, which LightUsher says too:
//   WIFI:<network>\t<password>   tries that network, and keeps the one before when it does not work
//   SCAN               -> SEEN:<network>\t<signal>\t<1 when it has a password>, one each, then SEEN:
//   APPS               -> APPS:<LightUsher may come>:<and is there>:<Home Assistant may come>:<and is there>, 1 or 0
//   APP:<lightusher|home>:<on|off>   off: its key is worth nothing from then on
//   HOUSE              -> HOUSE:<the key for Home Assistant>:<chip>:<address>
//   CALL:<address>:<endpoint>\t<name>\t<room>   what somebody calls a light; NAMES -> CALLED:, the same way, one each, then CALLED:
//   CODE:<the code>    said over USB only, when the button shows it; PAGE there is a short press of the button
//   KEYS:<32 hex digits>  LightUsher itself, with the code somebody typed there: its key, in place of the one before
//   RESET:apps         forgets the Wi-Fi and every key, and keeps the lights; RESET:all  asks for the button (eraseAll())
// Every five seconds it says HELLO on UDP 7703 to the whole network, so that a new address is found.
#include <Arduino.h>
#include <Preferences.h>
#include <Update.h>
#include <WiFi.h>
#include <Wire.h>
#include <Zigbee.h>
#include <esp_coexist.h>
#include <esp_ieee802154.h>
#include <esp_mac.h>
#include <esp_ota_ops.h>
#include <esp_partition.h>
#include <esp_sntp.h>
#include <lwip/sockets.h>
#include <mbedtls/md.h>
#include <mbedtls/sha256.h>
#include <sys/time.h>
#include <time.h>

#include <algorithm>
#include <atomic>
#include <mutex>
#include <string>
#include <vector>

#include "screen.h"
#include "web.h"
#include "x25519.h"

#ifndef SCREEN_SDA_PIN  // the XIAO's are in platformio.ini: D4 and D5, where Seeed's expansion base has its screen too
#define SCREEN_SDA_PIN 9
#define SCREEN_SCL_PIN 10
#endif

#ifndef HUB_BOARD  // the program is made for a board: another one has its screen on other pins
#define HUB_BOARD "c5"
#endif

static const char *VERSION = "24";
static const uint16_t WIFI_PORT = 7703;
static const uint32_t PROVE_MS = 5000, CALLER_MS = 30000, REJOIN_MS = 30000, SEARCH_MS = 300000, SHOUT_MS = 5000, TRUST_MS = 180000, SAVE_AGAIN_MS = 30000, MAIN_ASK_MS = 15000, MAIN_GONE_MS = 50000, DEAF_MS = 60000, TAKING_MS = 60000, FRONT_GONE_MS = 60000, JOINED_BY_MS = 20000;
static const int SCREEN_SDA = SCREEN_SDA_PIN, SCREEN_SCL = SCREEN_SCL_PIN, SCREEN_ADDRESS = 0x3C;
static const uint32_t HELLO_MS = 1000, WIFI_HELLO_MS = 4000, PANEL_HELLO_MS = 1500, HOST_MS = 5000, ASK_MS = 20000;
static const int PAIR_MOST = 180;
static const int BUTTON_SECONDS = 120;    // as long as LightUsher's own button
static const size_t LIGHTS_MOST = 64, TIMES_MOST = 24;
static const size_t LINE_MOST = 1400, STRANGER_MOST = 300;  // an AT line may name every light

struct Light {
  esp_zb_ieee_addr_t address;  // the one it was made with: the short one changes when a switch joins again
  uint8_t endpoint;            // a double switch is two lights at one address
  int8_t on = -1;              // what the light itself last said; -1 before that
  bool tell = false;           // it said something new, which nobody has been told yet
};

/** Something it does by itself, every week. */
struct Timed {
  uint16_t at;   // 2230 is half past ten in the evening
  uint8_t days;  // bit 0 is Monday
  bool on, all;  // all: every light it knows by then, also one added later
  std::vector<Light> which;
  uint8_t sun = 0;   // 1: at sunrise, 2: at sunset, and then `at` is not used
  int16_t from = 0;  // so many minutes after it, or before when below 0
};

/** A light on its way to on or off. `sure`: nobody is there to see whether it worked, so it is asked for twice. */
struct Job {
  Light light;
  bool on, sure;
  int sent = 0;
  uint32_t sentAt = 0;
};

/** Somebody on Wi-Fi. Nothing they say counts before they have proven the key. */
struct Caller {
  NetworkClient net;
  std::string line, challenge;
  bool there = false, proven = false, tooLong = false, panel = false, home = false, wired = false;  // panel: only the lights, for a touch panel or (home) Home Assistant;
                                                                                                                 // wired: through the board that does the Wi-Fi
  uint8_t number = 0;                                                                     // there, new for every caller
  uint32_t since = 0, heardAt = 0, helloAt = 0;
  bool web = false, page = false;  // web: a browser on this board's own Wi-Fi; page: has shown the code from the screen, and is spoken to under seal
  std::string session, raw;
  uint32_t said = 0, heard = 0;
};

static Preferences memory;
static const uint8_t OWN_ENDPOINT = 1;
static ZigbeeSwitch lights(OWN_ENDPOINT);
static ZigbeeRangeExtender helper(OWN_ENDPOINT);  // what an extra hub is on the network: as a switch, the main hub took it for a light
static std::mutex listLock;  // the list is written by Zigbee's own task too
static std::vector<Light> list;
static std::vector<Light> gone;  // forgotten here, though Zigbee's own table may bring them back at every start
static std::vector<Job> jobs;
static bool listChanged;
static bool zigbeeRuns;
static bool trialOver;  // the running program is not, or no longer, a new one on trial
static uint32_t joinUntil;       // a light that appears before this has just been added by somebody, also a forgotten one
static const uint32_t JOIN_GRACE_MS = 15000;
static std::string name = "Hub";
static bool isMain, screenThere;
static uint32_t hostAt, pairUntil;
static Caller callers[8];  // LightUsher, and the room panels when LightUsher is not there
static Caller *asking;  // whose line is being answered; null for USB
static std::string network, password, key;
static std::string house;                            // Home Assistant's key when it does not come from LightUsher's, see houseKey()
static bool knowsLightUsher, allowsHome;             // who may come; without LightUsher the key is one that nobody has
static std::string pageCode;                         // on the screen, for the hub's own page; empty when the page is closed
static uint32_t pageUntil, eraseUntil, heldFor;      // heldFor: how long the button is being held, in ms
static bool ownWifi;                                 // the hub's own little network is open
static NetworkServer server(WIFI_PORT);
static const char *notice;  // on the screen in place of the rest

// ---- Saying things: USB and Wi-Fi hear the same lines

// A second board may do the Wi-Fi, so that this one's radio is all for the lights: hub/front/src/main.cpp, which also says what goes over the wires.
// It is found by its word on them. While it is there this board's own Wi-Fi is off; when it has been silent for a minute, this board does it again.
#include "link.h"
struct Wires : Link::Port {
#ifdef FRONT_TX_PIN
  int read() override { return Serial1.read(); }
  size_t room() override { return Serial1.availableForWrite(); }
  void write(const uint8_t *bytes, size_t count) override { Serial1.write(bytes, count); }
#else
  int read() override { return -1; }
  size_t room() override { return 0; }
  void write(const uint8_t *, size_t) override {}
#endif
};
static Wires wires;
static Link *front;  // null on a board without the wires
#ifdef FRONT_TX_PIN
/** Opens the wires to the other board. Where a board has two pairs of pins for them, the next call tries the other pair: in the printed base they are not
 *  where the first hubs had them. */
static void openWires() {
  static bool other;
#ifdef FRONT_TX_PIN_2
  const int tx = other ? FRONT_TX_PIN_2 : FRONT_TX_PIN, rx = other ? FRONT_RX_PIN_2 : FRONT_RX_PIN;
  other = !other;
#else
  const int tx = FRONT_TX_PIN, rx = FRONT_RX_PIN;
  if (other) return;
  other = true;
#endif
  Serial1.end();
  Serial1.setRxBufferSize(8192), Serial1.setTxBufferSize(4096);
  Serial1.begin(460800, SERIAL_8N1, rx, tx);
}
#endif
static bool hasFront;
static uint32_t frontGone;  // since when it has been silent, 0 while it speaks
static std::string frontVersion, frontBoard, frontState, frontAddress, frontSignal;
static std::string programPart;  // what has come of a program over the wires, see takeProgram()
static bool programHere, programLost;

static bool tellFront(const std::string &text) { return front && front->send(text); }
/** A caller as both boards call them: the place, and the number they had there. */
static std::string whoIs(const Caller &c);
static std::string fourBytes(uint32_t v) { return {char(v), char(v >> 8), char(v >> 16), char(v >> 24)}; }

static bool onWifi() { return hasFront ? frontState == "on" : WiFi.isConnected(); }
static std::string sealed(Caller &c, const std::string &text);
static std::string wifiAddress() { return hasFront ? frontAddress : std::string(WiFi.localIP().toString().c_str()); }

static std::string whoIs(const Caller &c) { return {char('0' + (&c - callers)), char(c.number)}; }

static Caller *comingFrom;  // who is telling the set times just now; null for USB
static size_t comingCount;  // how many there will be, 0 for nobody telling

static void drop(Caller &c) {
  if (programHere && asking == &c) programLost = true;  // somebody new may get this place while the program is still awaited
  if (comingFrom == &c) comingFrom = nullptr, comingCount = 0;
  if (c.wired && c.there) tellFront("X" + whoIs(c));
  c.net.stop();
  c.line.clear(), c.challenge.clear();
  c.there = c.proven = c.tooLong = c.panel = c.home = c.wired = c.web = c.page = false, c.number = 0;
  c.session.clear(), c.raw.clear(), c.said = c.heard = 0;
}

/** Never waits: somebody who does not listen is dropped, so that one closed laptop cannot hold up the lights. */
static void sendTo(Caller &c, const std::string &text) {
  const std::string line = c.there && c.page ? sealed(c, text) : text;
  if (c.there && c.web) {
    for (size_t at = 0; c.there && at < line.size(); at += 1400) {
      std::string part = web::frame(line.substr(at, 1400));
      if (send(c.net.fd(), part.data(), part.size(), MSG_DONTWAIT) != (ssize_t)part.size()) drop(c);
    }
    return;
  }
  if (c.there && c.wired) {
    for (size_t at = 0; at < line.size(); at += 1400)
      if (!tellFront("S" + whoIs(c) + line.substr(at, 1400))) return drop(c);
    return;
  }
  if (c.there && send(c.net.fd(), line.data(), line.size(), MSG_DONTWAIT) != (ssize_t)line.size()) drop(c);
}

static void sayAll(const std::string &line) {
  Serial.print(line.c_str());
  for (auto &c : callers)
    if (c.proven) sendTo(c, line);
}

/** To whoever asked. */
static void answer(const char *format, ...) {
  char text[160];
  va_list values;
  va_start(values, format);
  vsnprintf(text, sizeof text - 1, format, values);
  va_end(values);
  strcat(text, "\n");
  if (asking) sendTo(*asking, text);
  else Serial.print(text);
}

static std::string hex(const esp_zb_ieee_addr_t a) {
  char text[17];
  for (int i = 0; i < 8; i++) snprintf(text + i * 2, 3, "%02X", a[7 - i]);
  return text;
}

static std::string lightLine(const Light &l) {
  return "LIGHT:" + hex(l.address) + ":" + std::to_string(l.endpoint) + (l.on < 0 ? ":?\n" : l.on ? ":on\n" : ":off\n");
}

/** What the lights said since the last time. Said from here and not from Zigbee's own task, which must never wait. */
static void tellNews() {
  std::string news;
  {
    std::lock_guard<std::mutex> hold(listLock);
    for (auto &l : list)
      if (l.tell) l.tell = false, news += lightLine(l);
  }
  if (!news.empty()) sayAll(news);
}

static bool sameLight(const Light &a, const Light &b) { return a.endpoint == b.endpoint && !memcmp(a.address, b.address, 8); }

// ---- The list of lights, kept over a restart

static std::string pack(const std::vector<Light> &lights) {
  std::string packed;
  for (auto &l : lights) packed.append((const char *)l.address, 8).push_back((char)l.endpoint);
  return packed;
}

/** An empty list is no entry at all: the memory takes nothing of no length. */
static bool keep(const char *key, const std::string &packed) {
  if (packed.empty()) return !memory.isKey(key) || memory.remove(key);
  return memory.putBytes(key, packed.data(), packed.size()) == packed.size();
}

static void saveList() {
  static uint32_t failedAt;  // not at every turn of the loop: that would only wear the memory
  if (failedAt && millis() - failedAt < SAVE_AGAIN_MS) return;
  std::string packed;
  {
    std::lock_guard<std::mutex> hold(listLock);
    if (!listChanged) return;
    listChanged = false;  // before writing, so that what changes meanwhile is saved next time
    packed = pack(list);
  }
  bool kept = keep("lights", packed);
  kept &= keep("gone", pack(gone));
  failedAt = kept ? 0 : millis() | 1;
  if (kept) return;
  std::lock_guard<std::mutex> hold(listLock);
  listChanged = true;
}

/** No light has another number: such a one is a remnant in the library's table (first hub, 31 Dec 2026). */
static bool isLight(uint8_t endpoint) { return endpoint >= 1 && endpoint <= 240; }

static void loadList(const char *key, std::vector<Light> &list) {
  std::vector<uint8_t> packed(memory.getBytesLength(key));
  if (!packed.empty()) memory.getBytes(key, packed.data(), packed.size());
  for (size_t i = 0; i + 9 <= packed.size(); i += 9) {
    Light l;
    memcpy(l.address, &packed[i], 8);
    l.endpoint = packed[i + 8];
    if (isLight(l.endpoint)) list.push_back(l);
  }
}

/** The library's own list, which Zigbee's task adds to while a switch joins: only to be touched while that task stands still.
 *  Never ask for this while holding `listLock`: heard() takes them the other way round. */
struct ZigbeeStill {
  ZigbeeStill() { esp_zb_lock_acquire(portMAX_DELAY); }
  ~ZigbeeStill() { esp_zb_lock_release(); }
};

// The hub speaks to its lights itself, by their own addresses. The library only speaks to those in its list, and it empties that list after
// each restart when the stack kept no bindings: nothing was sent any more, and nobody was told (first real plug, 29 Dec 2026).

/**
 * Wi-Fi and Zigbee share one radio. As it comes, Wi-Fi goes first, and one order in five came late to its light or not at all. With Zigbee first
 * all the time the lights had theirs in 20 ms, but the hub missed a third of what Wi-Fi brought, so that the orders themselves came late; with
 * Zigbee before everything, Wi-Fi fell away for good. Measured on four plugs, 30 Dec 2026.
 */
static uint32_t lightsUntil;
static void lightsFirst(uint32_t forMs) {
  static bool now;
  if (forMs && (!lightsUntil || (int32_t)(millis() + forMs - lightsUntil) > 0)) lightsUntil = (millis() + forMs) | 1;
  if (lightsUntil && (int32_t)(millis() - lightsUntil) >= 0) lightsUntil = 0;
  bool yes = lightsUntil;
  if (!zigbeeRuns || yes == now) return;
  now = yes;
  esp_ieee802154_coex_config_t turns;
  turns.idle = yes ? IEEE802154_LOW : IEEE802154_IDLE;
  turns.txrx = yes ? IEEE802154_MIDDLE : IEEE802154_LOW;
  turns.txrx_at = yes ? IEEE802154_HIGH : IEEE802154_MIDDLE;
  ZigbeeStill still;
  esp_ieee802154_set_coex_config(turns);
}

/**
 * On or off, as a plain Zigbee frame that nobody repeats by himself. The usual way asks for a receipt, and sends again only 3 seconds later when it
 * does not come: a light was seconds late, and an order could arrive after the next one (heard as quick double clicks, 30 Dec 2026).
 * doJobs() repeats it sooner, until the light says that it did it.
 */
static void order(const Light &light, bool on) {
  static uint8_t number;
  uint8_t frame[] = {0x11, ++number, (uint8_t)(on ? ESP_ZB_ZCL_CMD_ON_OFF_ON_ID : ESP_ZB_ZCL_CMD_ON_OFF_OFF_ID)};  // 0x11: for this cluster, no thanks needed
  esp_zb_apsde_data_req_t c;
  memset(&c, 0, sizeof c);
  c.dst_addr_mode = ESP_ZB_APS_ADDR_MODE_64_ENDP_PRESENT;
  memcpy(c.dst_addr.addr_long, light.address, 8);
  c.src_endpoint = OWN_ENDPOINT, c.dst_endpoint = light.endpoint;
  c.profile_id = ESP_ZB_AF_HA_PROFILE_ID, c.cluster_id = ESP_ZB_ZCL_CLUSTER_ID_ON_OFF;
  c.asdu_length = sizeof frame, c.asdu = frame;
  c.tx_options = 0;
  c.radius = 0;  // as far as the network goes
  ZigbeeStill still;
  esp_zb_aps_data_request(&c);
}

/** A question for one attribute, as a plain frame like order(): an extra hub is no switch on the network, so the library asks nothing for it. */
static void askPlain(uint16_t cluster, uint16_t attribute, const uint8_t *address, uint16_t shortAddress, uint8_t endpoint) {
  static uint8_t number;
  uint8_t frame[] = {0x10, ++number, 0x00, (uint8_t)attribute, (uint8_t)(attribute >> 8)};
  esp_zb_apsde_data_req_t c;
  memset(&c, 0, sizeof c);
  c.dst_addr_mode = address ? ESP_ZB_APS_ADDR_MODE_64_ENDP_PRESENT : ESP_ZB_APS_ADDR_MODE_16_ENDP_PRESENT;
  if (address) memcpy(c.dst_addr.addr_long, address, 8);
  else c.dst_addr.addr_short = shortAddress;
  c.src_endpoint = OWN_ENDPOINT, c.dst_endpoint = endpoint;
  c.profile_id = ESP_ZB_AF_HA_PROFILE_ID, c.cluster_id = cluster;
  c.asdu_length = sizeof frame, c.asdu = frame;
  ZigbeeStill still;
  esp_zb_aps_data_request(&c);
}

static uint32_t askedInVain;  // questions since anything last arrived (serviceDeaf)

/** Its answer comes back through heard(). */
static void askState(const Light &light) {
  askedInVain++;
  if (!isMain) return askPlain(ESP_ZB_ZCL_CLUSTER_ID_ON_OFF, ESP_ZB_ZCL_ATTR_ON_OFF_ON_OFF_ID, light.address, 0, light.endpoint);
  uint16_t onOff = ESP_ZB_ZCL_ATTR_ON_OFF_ON_OFF_ID;
  esp_zb_zcl_read_attr_cmd_t c;
  memset(&c, 0, sizeof c);
  c.address_mode = ESP_ZB_APS_ADDR_MODE_64_ENDP_PRESENT;
  c.zcl_basic_cmd.src_endpoint = OWN_ENDPOINT, c.zcl_basic_cmd.dst_endpoint = light.endpoint;
  memcpy(c.zcl_basic_cmd.dst_addr_u.addr_long, light.address, 8);
  c.clusterID = ESP_ZB_ZCL_CLUSTER_ID_ON_OFF, c.attr_number = 1, c.attr_field = &onOff;
  ZigbeeStill still;
  esp_zb_zcl_read_attr_cmd_req(&c);
}

// ---- A hub that hears nothing at all. On 31 Dec 2026 the main one came out of a restart like that: for minutes it sent, but threw away every word that
// came in as one it had heard before (some 1900, by Zigbee's own count), until the next restart. Zigbee has no word for it, and no way to put it right
// but another start. So a hub that asks and asks and hears nobody, neither a light nor another hub, starts again. It may be right, with every light
// off at the wall: then it tries again after ten minutes, an hour, and every six hours. A set time that passes meanwhile is made up for.
static volatile uint32_t airAt;  // when anything last arrived over Zigbee: at the main hub, an answer of a light
RTC_NOINIT_ATTR static uint32_t deafStarts, deafCheck;  // how many starts have not helped
static const uint32_t DEAF_MARK = 0x4C55D3AF;
RTC_NOINIT_ATTR static uint32_t doneMinute, doneCheck;  // the last minute whose set times are done (serviceTimes)
static const uint32_t DONE_MARK = 0x4C55A5C3;
static time_t dueSince;   // the first set time since anything last arrived, 0 for none
static uint32_t takingAt;  // when the last part of another hub's place came in

static void rememberMinute(uint32_t minute) { doneMinute = minute, doneCheck = minute ^ DONE_MARK; }

static void serviceDeaf() {
  static uint32_t seen, since;
  if ((deafStarts ^ DEAF_MARK) != deafCheck) deafStarts = 0, deafCheck = DEAF_MARK;
  if (seen != airAt) {
    seen = airAt, since = millis(), askedInVain = 0, dueSince = 0;
    if (deafStarts) deafStarts = 0, deafCheck = DEAF_MARK;
  }
  static const uint32_t TIMES[] = {1, 10, 60, 360};
  // Adding waits for no restart, unless nothing at all has come in since the last one: then nobody can join either.
  bool adding = airAt && joinUntil && (int32_t)(joinUntil - millis()) > 0;
  if (askedInVain < 3 || !trialOver || adding || !jobs.empty() || millis() - since < DEAF_MS * TIMES[std::min<uint32_t>(deafStarts, 3)]) return;
  // Not with a change of the list that could not be saved yet, nor while it is given another hub's place: that one has stepped down for it.
  if (listChanged || (takingAt && millis() - takingAt < TAKING_MS)) return;
  // What was due meanwhile has reached nobody: the next start does it. Not when that is long ago.
  if (dueSince && time(nullptr) - dueSince < 480) rememberMinute(dueSince / 60 - 1);
  deafStarts++, deafCheck = deafStarts ^ DEAF_MARK;
  Serial.println("LOG:hears nobody, starts again");
  Serial.flush();
  delay(50);
  ESP.restart();
}

/** Takes a light out of Zigbee's own table, with the lock held. The library only strikes it off its list, and reads the whole table again whenever
    something joins: on 31 Dec 2026 a hub that had been the main one for a while came back like that as a light, each time. */
static void unbind(const zb_device_params_t *d) {
  esp_zb_zdo_bind_req_param_t r;
  memset(&r, 0, sizeof r);
  esp_zb_get_long_address(r.src_address);
  r.src_endp = OWN_ENDPOINT, r.cluster_id = ESP_ZB_ZCL_CLUSTER_ID_ON_OFF, r.dst_addr_mode = ESP_ZB_ZDO_BIND_DST_ADDR_MODE_64_BIT_EXTENDED;
  memcpy(r.dst_address_u.addr_long, d->ieee_addr, 8);
  r.dst_endp = d->endpoint, r.req_dst_addr = esp_zb_get_short_address();
  esp_zb_zdo_device_unbind_req(&r, [](esp_zb_zdp_status_t, void *) {}, nullptr);
}

/** New switches appear in the library's list once they are bound. */
static void takeNew() {
  static uint32_t at;
  if (!zigbeeRuns || millis() - at < 500) return;
  at = millis();
  bool adding = joinUntil && (int32_t)(joinUntil - millis()) > 0;
  ZigbeeStill still;
  for (auto *d : lights.getBoundDevices()) {
    if (!isLight(d->endpoint)) continue;
    auto forgotten = std::find_if(gone.begin(), gone.end(), [&](Light &l) { return l.endpoint == d->endpoint && !memcmp(l.address, d->ieee_addr, 8); });
    if (forgotten != gone.end()) {
      if (!adding) {
        unbind(d), lights.removeBoundDevice(d);
        continue;
      }
      gone.erase(forgotten);
      listChanged = true;
    }
    std::lock_guard<std::mutex> hold(listLock);
    bool known = false;
    for (auto &l : list) known |= l.endpoint == d->endpoint && !memcmp(l.address, d->ieee_addr, 8);
    if (known || list.size() >= LIGHTS_MOST) continue;
    Light l;
    memcpy(l.address, d->ieee_addr, 8);
    l.endpoint = d->endpoint;
    l.tell = true;
    list.push_back(l);
    listChanged = true;
  }
}

/** A light says it is on or off: after a command, or because somebody pressed the switch on the wall. */
static void heard(bool on, uint8_t endpoint, esp_zb_zcl_addr_t from) {
  airAt = millis() | 1;
  esp_zb_ieee_addr_t address;
  if (from.addr_type == ESP_ZB_ZCL_ADDR_TYPE_IEEE) memcpy(address, from.u.ieee_addr, 8);
  else if (esp_zb_ieee_address_by_short(from.u.short_addr, address) != ESP_OK) return;
  std::lock_guard<std::mutex> hold(listLock);
  for (auto &l : list) {
    if (l.endpoint != endpoint || memcmp(l.address, address, 8) || l.on == on) continue;
    l.on = on;
    l.tell = true;
  }
}

// ---- Standing in: an extra hub that was told of the lights (KNOW) does what is asked of it, and keeps the set times while the main hub is
// silent. It is no other main hub: nobody can join the network meanwhile, and what somebody does on the wall it only learns by asking.

static volatile uint32_t mainAt;  // when the main hub last said anything here
static volatile bool mainSpoke;   // and has it, since this start
static bool mainThere() { return mainAt && millis() - mainAt < MAIN_GONE_MS; }

/** Everything that arrives for an extra hub, before the library sees it. (On the main one the library itself needs this place.) Runs in Zigbee's own task. */
static bool arrived(esp_zb_apsde_data_ind_t in) {
  if (!in.status) airAt = millis() | 1;
  if (!in.status && in.src_short_addr == 0) mainSpoke = true, mainAt = millis() | 1;
  if (in.status || in.profile_id != ESP_ZB_AF_HA_PROFILE_ID || in.cluster_id != ESP_ZB_ZCL_CLUSTER_ID_ON_OFF || in.dst_endpoint != OWN_ENDPOINT) return false;
  // An answer to a read (01): control, number, 01, attribute 0000, status 0, type 10 (yes or no), value. A report (0A) has no status.
  const uint8_t *d = in.asdu;
  bool answer = in.asdu_length >= 8 && d[2] == 0x01 && !d[5] && d[6] == 0x10, report = in.asdu_length >= 7 && d[2] == 0x0A && d[5] == 0x10;
  if ((d[0] & 0x07) || !(answer || report) || d[3] || d[4]) return false;
  esp_zb_zcl_addr_t from;
  memset(&from, 0, sizeof from);
  from.addr_type = ESP_ZB_ZCL_ADDR_TYPE_SHORT, from.u.short_addr = in.src_short_addr;
  heard(d[answer ? 7 : 6], in.src_endpoint, from);
  return true;
}

static void serviceStandIn() {
  static uint32_t at;
  if (isMain || !Zigbee.connected() || millis() - at < MAIN_ASK_MS) return;
  {
    std::lock_guard<std::mutex> hold(listLock);
    if (list.empty()) return;
  }
  at = millis();
  askedInVain++;
  askPlain(ESP_ZB_ZCL_CLUSTER_ID_BASIC, ESP_ZB_ZCL_ATTR_BASIC_ZCL_VERSION_ID, nullptr, 0, OWN_ENDPOINT);
}

/** STANDBY:<lights it knows>:<1 while it hears the main hub, 0 while it stands in, 2 when it never got onto the lights' network>, on an extra hub. */
static std::string standbyLine() {
  std::lock_guard<std::mutex> hold(listLock);
  return "STANDBY:" + std::to_string(list.size()) + (!Zigbee.connected() && millis() > JOINED_BY_MS ? ":2\n" : mainThere() ? ":1\n" : ":0\n");
}

// ---- The screen: every step is allowed to fail, the hub works without one

static bool tell(std::initializer_list<uint8_t> commands) {
  Wire.beginTransmission(SCREEN_ADDRESS);
  Wire.write((uint8_t)0x00);
  for (uint8_t c : commands) Wire.write(c);
  return Wire.endTransmission() == 0;
}

static void startScreen() {
  Wire.begin(SCREEN_SDA, SCREEN_SCL, 400000);
  Wire.setTimeOut(20);
  // SSD1306, 128x64: its own charge pump on, picture memory left to right, right way up, and dim, as it is on all year:
  // 0x81 is the current (16 of 255) and 0xD9 how long each dot is charged before it. Both halved in program 24.
  screenThere = tell({0xAE, 0xD5, 0x80, 0xA8, 0x3F, 0xD3, 0x00, 0x40, 0x8D, 0x14, 0x20, 0x00, 0xA1, 0xC8, 0xDA, 0x12, 0x81, 0x10,
                      0xD9, 0x81, 0xDB, 0x40, 0xA4, 0xA6, 0xAF});
}

/** Lets new switches in for so long, or with 0 stops that. Only the main hub, with its network there. */
static void letIn(int seconds) {
  if (seconds) Zigbee.openNetwork(seconds);
  else Zigbee.closeNetwork();
  pairUntil = seconds ? (millis() + seconds * 1000) | 1 : 0;
  joinUntil = (millis() + seconds * 1000 + JOIN_GRACE_MS) | 1;
}

static void openPage();
static bool updating() { return notice && !strcmp(notice, "Updating"); }
static void armErase();
static void eraseAll();
static bool eraseFresh;  // the button has been let go since the question was asked: what comes now is an answer

/** The board's own BOOT button. A short press: the code for the hub's own page, on the screen. Held for a second: lets new switches in without any Mac,
 * held again it stops that. Held for ten: asks whether to erase everything, which takes letting go and holding it once more, so that a button that is stuck
 * erases nothing. At power-up the chip itself asks this button whether to wait for a program: then it is not for us. */
static void serviceButton() {
#ifdef PAIR_BUTTON_PIN
  static uint32_t since, noticeAt;
  static bool done = true, asked, erased, fromStart = true;  // one still held from the start does nothing
  if (noticeAt && int32_t(millis() - noticeAt) > 4000) notice = nullptr, noticeAt = 0;
  static uint32_t freeSince;
  bool isFree = digitalRead(PAIR_BUTTON_PIN);
  freeSince = !isFree ? 0 : freeSince ? freeSince : millis() | 1;
  if (isFree && eraseUntil && int32_t(millis() - freeSince) > 150) eraseFresh = true;  // not at a bounce
  if (isFree) {
    bool pressed = since && !done && int32_t(millis() - since) > 40;
    bool ask = asked;
    since = heldFor = 0, done = asked = erased = fromStart = false;
    if (ask) return armErase();
    if (pressed && !eraseUntil && !updating()) openPage();
    return;
  }
  if (fromStart) return;
  if (!since) since = millis() | 1;
  int32_t held = millis() - since;  // since may be a moment ahead: 0 means not held
  if (eraseUntil) {  // asked for, and this is the answer
    if (!eraseFresh) return void((since = 0, done = true));
    done = true, heldFor = std::max<int32_t>(held, 1);
    if (held >= 3000 && !erased) erased = true, eraseAll();
    return;
  }
  if (done && !asked) {
    if (updating()) return;
    heldFor = held > 4000 ? held : 0;
    if (held >= 10000) asked = true, letIn(0), sayAll("PAIRING:0\n");
    return;
  }
  if (done || held < 1000) return;
  done = true;
  if (notice) return;  // an update, or no Zigbee: that says enough
  if (!isMain) return void((notice = "Main hub only", noticeAt = millis() | 1));
  if (!zigbeeRuns) return;
  letIn(pairUntil ? 0 : BUTTON_SECONDS);
  sayAll("PAIRING:" + std::to_string(pairUntil ? BUTTON_SECONDS : 0) + "\n");
#endif
}

/** A board with a coloured light of its own: it blinks blue while something may join, is amber when something is wrong, and dark when all is well. */
static void serviceStatusLight() {
#ifdef STATUS_LED_PIN
  static int shown = -1;
  bool asksMain;  // one that knows no lights yet does not
  {
    std::lock_guard<std::mutex> hold(listLock);
    asksMain = !isMain && !list.empty();
  }
  bool wrong = !zigbeeRuns || (!isMain && millis() > JOINED_BY_MS && !Zigbee.connected()) || (asksMain && !mainThere());
  int look = pairUntil ? (millis() / 500) & 1 : wrong ? 2 : 0;
  if (look == shown) return;
  shown = look;
  rgbLedWrite(STATUS_LED_PIN, look == 2 ? 24 : 0, look == 2 ? 8 : 0, look == 1 ? 40 : 0);  // of 255: these lights are bright
#endif
}

/** Home Assistant is there right now. Once it has been, the screen also says when it is not. */
static bool homeSeen;
static bool homeHere() { return std::any_of(std::begin(callers), std::end(callers), [](const Caller &c) { return c.proven && c.home; }); }

/** What the hub's own little network is called. */
static std::string ownName() {
  uint8_t mac[8];
  esp_read_mac(mac, ESP_MAC_WIFI_STA);
  char text[24];
  snprintf(text, sizeof text, "LightUsher-%02X%02X", mac[4], mac[5]);
  return text;
}

static void serviceScreen() {
  static uint32_t at;
  static uint8_t shown[sizeof screen::dots];
  if (!screenThere || millis() - at < 250) return;
  at = millis();
  int known;
  {
    std::lock_guard<std::mutex> hold(listLock);
    known = list.size();
  }
  int pairing = pairUntil ? (int32_t)(pairUntil - millis()) / 1000 : 0;
  // Other hubs are not counted yet: they will say so themselves once hubs talk to each other.
  screen::State now = {name.c_str(), isMain, Zigbee.connected(), 0, known, hostAt && millis() - hostAt < HOST_MS, pairing, notice};
  std::string where = ownWifi ? ownName() : wifiAddress();
  bool inside = std::any_of(std::begin(callers), std::end(callers), [](const Caller &c) { return c.page; });
  if (!pageCode.empty() && !inside) now.code = pageCode.c_str(), now.at = where.c_str(), now.own = ownWifi;
  now.erase = eraseUntil ? std::max(1, int(int32_t(eraseUntil - millis()) / 1000)) : 0;
  now.holding = eraseUntil ? heldFor ? std::max(1, 3 - int(heldFor / 1000)) : 0 : heldFor >= 10000 ? -1 : heldFor ? 10 - int(heldFor / 1000) : 0;
  now.home = homeSeen ? homeHere() ? 2 : 1 : 0;
  now.fresh = network.empty() && !now.houselights;
  screen::draw(now);
  screen::drift(millis() / 300000);  // every five minutes, so that it does not burn in
  if (!memcmp(shown, screen::dots, sizeof shown)) return;
  memcpy(shown, screen::dots, sizeof shown);
  if (!tell({0x21, 0, 127, 0x22, 0, 7})) return;
  for (size_t i = 0; i < sizeof shown; i += 16) {
    Wire.beginTransmission(SCREEN_ADDRESS);
    Wire.write((uint8_t)0x40);
    Wire.write(shown + i, 16);
    Wire.endTransmission();
  }
}

// ---- Commands

static std::string helloLine() {
  char chip[13];
  uint8_t mac[8];  // the six that USB gives too: this chip's own number is two longer, and cut short it was the same for a whole batch
  esp_read_mac(mac, ESP_MAC_WIFI_STA);
  for (int i = 0; i < 6; i++) snprintf(chip + i * 2, 3, "%02X", mac[i]);
  return std::string("HELLO:houselights-hub:") + VERSION + ":" + chip + (isMain ? ":main:" : ":extra:") + name + "\n";
}

/** Whether a second board does the Wi-Fi, for the right update: FRONT:<program>\t<board>, both empty without one. */
static std::string frontLine() { return "FRONT:" + frontVersion + "\t" + frontBoard + "\n"; }
static void sayHello() { sayAll(helloLine()); }

static void endTrial(bool worked);
static bool keepWifi();
static void seen(const std::string &line);
static int placeChannel;              // where the network was last; 0 is not known
static volatile uint8_t joinFailure;  // why it could not join: written by the Wi-Fi task

static std::string wifiLine() {
  bool on = onWifi();
  int why = joinFailure;
  const char *state = network.empty() ? "off"
                      : on            ? "on"
                      : hasFront      ? (frontState == "none" || frontState.empty() ? "joining" : frontState.c_str())
                      : why == WIFI_REASON_NO_AP_FOUND ? "no-network"
                      : why == WIFI_REASON_AUTH_FAIL || why == WIFI_REASON_4WAY_HANDSHAKE_TIMEOUT || why == WIFI_REASON_HANDSHAKE_TIMEOUT
                          ? "wrong-password"
                          : "joining";
  return std::string("WIFI:") + HUB_BOARD + "\t" + state + "\t" + (on ? wifiAddress() : "") + "\t" +
         (on ? hasFront ? frontSignal : std::to_string(WiFi.RSSI()) : "") + "\t" + network + "\n";
}

// ---- The key

static std::string hexOf(const uint8_t *bytes, size_t count) {
  std::string text;
  char pair[3];
  for (size_t i = 0; i < count; i++) snprintf(pair, sizeof pair, "%02x", bytes[i]), text += pair;
  return text;
}

static bool isHex(const std::string &text, size_t length) {
  return text.size() == length && text.find_first_not_of("0123456789abcdef") == std::string::npos;
}

/** Proof of the key for one purpose, so that an answer to one question never answers another. */
static std::string proof(const std::string &text, const std::string &key = ::key) {
  uint8_t out[32];
  mbedtls_md_hmac(mbedtls_md_info_from_type(MBEDTLS_MD_SHA256), (const uint8_t *)key.data(), key.size(), (const uint8_t *)text.data(),
                  text.size(), out);
  return hexOf(out, sizeof out);
}

static bool same(const std::string &a, const std::string &b) {
  uint8_t differ = a.size() != b.size();
  for (size_t i = 0; i < a.size() && i < b.size(); i++) differ |= a[i] ^ b[i];
  return !differ;
}

// ---- The main hub's place. A repeater that gets a copy of it is the main hub of the same network, and nothing has to be added again: tried on two
// boards and two plugs, 31 Dec 2026. The copy is what Zigbee itself keeps, the network's key among it, so it is sealed with the hubs' own key.

static const size_t BLOCK = 256, PART = 512;
/** Lights turn away whatever counts lower than what they have heard, and the copy is older than that. This is more than the busiest building sends
 *  in half a year, and the counter has room for sixty of them. */
static const uint32_t JUMP = 0x4000000;
static std::string placeCopy, placeComing;  // on its way out, on its way in
static size_t copyAt;
static Caller *copyFor;
static uint8_t copyNumber;
static bool jump;  // this start is the first one in another hub's place

static const esp_partition_t *zigbeeMemory() { return esp_partition_find_first(ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_FAT, "zb_storage"); }

static void keyed(const std::string &text, uint8_t *out) {
  mbedtls_md_hmac(mbedtls_md_info_from_type(MBEDTLS_MD_SHA256), (const uint8_t *)key.data(), key.size(), (const uint8_t *)text.data(), text.size(), out);
}

/** Locks or unlocks what comes after the first 16 bytes, which are new for every copy. */
static void turnCopy(std::string &copy) {
  uint8_t pad[32];
  for (size_t i = 16; i < copy.size(); i++) {
    if (!((i - 16) % sizeof pad)) keyed("place:lock:" + copy.substr(0, 16) + std::to_string((i - 16) / sizeof pad), pad);
    copy[i] ^= pad[(i - 16) % sizeof pad];
  }
}

/** <16 at random> then, locked: 1, the Zigbee address, and every block that is not empty with its number; then the seal over all of it. */
static bool makeCopy() {
  const esp_partition_t *from = zigbeeMemory();
  if (!from || from->size > 256 * BLOCK) return false;
  std::string copy(16, 0);
  esp_fill_random(&copy[0], 16);
  copy += '\1';
  copy.reserve(from->size + 128);
  {
    ZigbeeStill still;  // nothing is written meanwhile
    esp_zb_ieee_addr_t own;
    esp_zb_get_long_address(own);
    copy.append((const char *)own, 8);
    char block[BLOCK];
    for (size_t i = 0; i * BLOCK < from->size; i++) {
      if (esp_partition_read(from, i * BLOCK, block, BLOCK) != ESP_OK) return false;
      if (std::all_of(block, block + BLOCK, [](char c) { return c == '\xFF'; })) continue;
      copy += (char)i;
      copy.append(block, BLOCK);
    }
  }
  turnCopy(copy);
  uint8_t seal[32];
  keyed("place:seal:" + copy, seal);
  placeCopy = copy.append((const char *)seal, sizeof seal);
  return true;
}

/** COPY:<part>/<parts>:<hex>, one part at a turn, so that the lights do not wait for it. */
static void serviceCopy() {
  static uint32_t at;
  if (placeCopy.empty() || millis() - at < 20) return;
  at = millis();
  if (copyFor && (!copyFor->there || copyFor->number != copyNumber)) return placeCopy.clear(), placeCopy.shrink_to_fit();
  size_t parts = (placeCopy.size() + PART - 1) / PART, count = std::min(PART, placeCopy.size() - copyAt);
  std::string line = "COPY:" + std::to_string(copyAt / PART + 1) + "/" + std::to_string(parts) + ":" + hexOf((const uint8_t *)&placeCopy[copyAt], count) + "\n";
  copyFor ? sendTo(*copyFor, line) : (void)Serial.print(line.c_str());
  copyAt += count;
  if (copyAt >= placeCopy.size()) placeCopy.clear(), placeCopy.shrink_to_fit();
}

/** TAKE:<part>/<parts>:<hex>, in order. Whole and with the right seal, it waits here unlocked for TAKE:now. */
static void takeCopy(const std::string &rest) {
  unsigned part = 0, parts = 0;
  int used = 0;
  if (sscanf(rest.c_str(), "%4u/%4u:%n", &part, &parts, &used) != 2 || !used || !part || part > parts || parts > 40) return answer("ERR:which part?");
  if (part == 1) placeComing.clear();
  takingAt = millis() | 1;
  size_t digits = rest.size() - used;
  if (placeComing.size() != (part - 1) * PART || digits > 2 * PART || digits % 2 || !isHex(rest.substr(used), digits)) return answer("ERR:which part?");
  for (size_t i = used; i < rest.size(); i += 2) placeComing += (char)strtoul(rest.substr(i, 2).c_str(), nullptr, 16);
  if (part < parts) return answer("OK:part %u", part);
  std::string seal = placeComing.size() > 32 ? placeComing.substr(placeComing.size() - 32) : "";
  placeComing.resize(placeComing.size() - seal.size());
  uint8_t ours[32];
  keyed("place:seal:" + placeComing, ours);
  bool good = same(seal, std::string((const char *)ours, sizeof ours));
  if (good) turnCopy(placeComing);
  if (!good || placeComing.size() < 25 + 1 + BLOCK || placeComing[16] != 1 || (placeComing.size() - 25) % (1 + BLOCK))
    return placeComing.clear(), answer("ERR:that copy is not from a hub with this key");
  answer("OK:ready");
}

static void serviceFront();
static void serviceTimes();
static void doJobs();
static void tellNews();

/** Before a restart: what was said last still has to get through the wires, the other board and the network. Without this a main hub that was told to step
 *  down over Wi-Fi did, and LightUsher never heard it (third hub, 31 Dec 2026). */
static void lastWords() {
  Serial.flush();
  for (uint32_t from = millis(); millis() - from < 400; delay(5)) serviceFront();
}

/** Becomes the hub that the copy is from. That one must be off, or told to be a repeater, before this. */
static void takePlace() {
  const esp_partition_t *to = zigbeeMemory();
  if (placeComing.empty() || !to) return answer("ERR:TAKE first");
  answer("OK:restarting");
  lastWords();
  ZigbeeStill still;  // for good: what Zigbee would write now is of the network it leaves
  bool whole = esp_partition_erase_range(to, 0, to->size) == ESP_OK;
  for (size_t at = 25; whole && at < placeComing.size(); at += 1 + BLOCK) {
    size_t where = (uint8_t)placeComing[at] * BLOCK;
    char back[BLOCK];
    whole = where + BLOCK <= to->size && esp_partition_write(to, where, &placeComing[at + 1], BLOCK) == ESP_OK &&
            esp_partition_read(to, where, back, BLOCK) == ESP_OK && !memcmp(back, &placeComing[at + 1], BLOCK);
  }
  if (whole) {
    memory.putBytes("as", &placeComing[17], 8), memory.putBool("jump", true), memory.remove("gone");
    memory.putBool("main", true);  // last: before it, this is still a repeater
  }
  ESP.restart();
}

/** The first thing in the new place. Zigbee saves its counter only as it passes a multiple of 1024, so it is put just before one, and until it has
 *  passed that, the next start does it once more: after a power cut the lights would turn this hub away. */
static void serviceJump() {
  static uint32_t past;
  if (!jump || !Zigbee.connected()) return;
  {
    ZigbeeStill still;
    uint32_t now = esp_zb_nwk_get_frame_counter();
    if (!past) {
      past = now < UINT32_MAX - 2 * JUMP ? ((now + JUMP) / 1024 + 1) * 1024 : 1;
      if (past > 1) esp_zb_nwk_set_frame_counter(past - 4);
      return;
    }
    if (now < past + 16) return;
  }
  jump = false;
  memory.remove("jump");
}

// ---- A new program over Wi-Fi

/** Takes over until the program is in or has failed; Zigbee runs on in its own task. `rest`: UPDATE's three parts. */
static void takeProgram(Caller &c, const std::string &rest) {
  // It would be written over the old program, which is about to come back.
  if (!trialOver && !zigbeeRuns) return answer("ERR:the last update has no Zigbee, wait three minutes");
  size_t first = rest.find(':'), second = rest.find(':', first + 1);
  if (first == std::string::npos || second == std::string::npos) return answer("ERR:which program?");
  size_t size = strtoul(rest.c_str(), nullptr, 10);
  std::string sum = rest.substr(first + 1, second - first - 1);
  // The proof names the program, so nobody on the way can put another in its place.
  if (!isHex(sum, 64) || !same(rest.substr(second + 1), proof("update:" + c.challenge + ":" + sum))) return answer("ERR:wrong key");
  if (!size || !Update.begin(size)) return answer("ERR:no room for that program");
  notice = "Updating";
  serviceScreen();
  programPart.clear(), programHere = c.wired, programLost = false;
  if (c.wired) tellFront("G" + whoIs(c) + fourBytes(size));
  answer("OK:send");
  mbedtls_sha256_context sha;
  mbedtls_sha256_init(&sha);
  mbedtls_sha256_starts(&sha, 0);
  static uint8_t part[4096];
  size_t got = 0;
  uint32_t at = millis();
  while (got < size && millis() - at < 15000) {
    // It takes most of a minute, and the lights have their times meanwhile too.
    tellNews();
    serviceTimes();
    doJobs();
    int n;
    if (c.wired) {
      serviceFront();
      if (programLost || !c.there) break;
      n = std::min({sizeof part, size - got, programPart.size()});
      memcpy(part, programPart.data(), n), programPart.erase(0, n);
      if (!n) n = -1, errno = EAGAIN;
    } else {
      n = recv(c.net.fd(), part, std::min(sizeof part, size - got), MSG_DONTWAIT);
    }
    if (n == 0 || (n < 0 && errno != EAGAIN && errno != EWOULDBLOCK)) break;
    if (n < 0) {
      delay(2);
      continue;
    }
    mbedtls_sha256_update(&sha, part, n);
    if (Update.write(part, n) != (size_t)n) break;
    got += n, at = millis();
    if (c.wired) tellFront("A" + whoIs(c) + fourBytes(got));
    delay(1);
  }
  uint8_t out[32];
  mbedtls_sha256_finish(&sha, out);
  mbedtls_sha256_free(&sha);
  programHere = false;
  notice = zigbeeRuns ? nullptr : "No Zigbee";
  if (got != size || !same(hexOf(out, sizeof out), sum)) {
    Update.abort();
    if (programLost) return;  // nobody is left to tell
    answer("ERR:the program did not arrive whole");
    if (c.wired) drop(c);  // the other board still takes what they send for a part of the program
    return;
  }
  if (!Update.end(true)) return answer("ERR:%s", Update.errorString());
  if (!programLost) answer("OK:updated");
  for (uint32_t from = millis(); millis() - from < 500 || (!jobs.empty() && millis() - from < 5000); delay(5)) serviceFront(), doJobs();
  ESP.restart();
}

/** A program for the board that does the Wi-Fi: this hub checks who sends it, and that board takes it and answers. `rest` as for UPDATE. */
static void takeFrontProgram(Caller &c, const std::string &rest) {
  if (!hasFront || !c.wired) return answer("ERR:there is no board for the Wi-Fi");
  size_t first = rest.find(':'), second = rest.find(':', first + 1);
  if (first == std::string::npos || second == std::string::npos) return answer("ERR:which program?");
  std::string sum = rest.substr(first + 1, second - first - 1);
  if (!isHex(sum, 64) || !same(rest.substr(second + 1), proof("front:" + c.challenge + ":" + sum))) return answer("ERR:wrong key");
  tellFront("U" + whoIs(c) + fourBytes(strtoul(rest.c_str(), nullptr, 10)) + sum);
}

/** The core asks: a new program is not kept just because it started. See trustProgram(). */
extern "C" bool verifyRollbackLater() { return true; }

/** Keeps a new program once somebody with the key has reached it, so the next one can come too, and its Zigbee started.
 *  Otherwise the old one comes back by itself: a hub high on a wall must never need a cable because of an update. */
static void trustProgram(bool reached) {
  if (trialOver) return;
  esp_ota_img_states_t state;
  if (esp_ota_get_state_partition(esp_ota_get_running_partition(), &state) != ESP_OK || state != ESP_OTA_IMG_PENDING_VERIFY) {
    trialOver = true;
  } else if (reached && zigbeeRuns) {
    trialOver = true;
    esp_ota_mark_app_valid_cancel_rollback();
  } else if (millis() > TRUST_MS) {
    esp_ota_mark_app_invalid_rollback_and_reboot();
  }
}

static bool readAddress(const std::string &text, esp_zb_ieee_addr_t a) {
  if (text.size() != 16 || text.find_first_not_of("0123456789ABCDEFabcdef") != std::string::npos) return false;
  for (int i = 0; i < 8; i++) a[7 - i] = strtoul(text.substr(i * 2, 2).c_str(), nullptr, 16);
  return true;
}

// ---- Set times: the hub keeps them and does them, so they also happen with every Mac off

static std::vector<Timed> times, coming;  // coming: being told, until the last one is there
static std::string timesLabel = "-", comingLabel;  // with the place after it, when it was told one
static std::atomic<bool> clockKnown;     // written by the network's task too
static std::atomic<uint32_t> netClockAt;  // when the internet last said the time, 0 for never
static time_t skipped, ranAt;
static int ranOf, ranMissed;

// Kept under one of two keys in turn, and "timesNow" says which counts. Program 5 knew only the first.
static const char *const TIMES_KEYS[] = {"times", "times2"};

static const uint8_t SUN_BYTE = 200;  // in place of the hour: and then 1 for rise or 2 for set, with the minutes from it

/** With their label in one piece, so that a power cut leaves the old ones or the new ones, never a mixture. */
static std::string packTimes(const std::string &label, const std::vector<Timed> &times) {
  std::string packed = label + "\n";
  for (auto &t : times) {
    for (int part : {t.sun ? SUN_BYTE + t.sun : t.at / 100, t.sun ? t.from + 128 : t.at % 100, (int)t.days, (int)t.on, t.all ? 255 : (int)t.which.size()}) packed.push_back((char)part);
    packed += pack(t.which);
  }
  return packed;
}

static void loadTimes() {
  const char *key = TIMES_KEYS[memory.getBool("timesNow", false)];
  std::string packed(memory.getBytesLength(key), 0);
  if (!packed.empty()) memory.getBytes(key, &packed[0], packed.size());
  auto byte = [&](size_t i) { return (uint8_t)packed[i]; };
  size_t begin = packed.find('\n');
  if (begin == std::string::npos) begin = packed.size();
  else timesLabel = packed.substr(0, begin);
  for (size_t i = begin + 1; i + 5 <= packed.size();) {
    bool sun = byte(i) > SUN_BYTE;
    Timed t{(uint16_t)(sun ? 0 : byte(i) * 100 + byte(i + 1)), byte(i + 2), byte(i + 3) == 1, byte(i + 4) == 255, {},
            (uint8_t)(sun ? byte(i) - SUN_BYTE : 0), (int16_t)(sun ? byte(i + 1) - 128 : 0)};
    size_t count = t.all ? 0 : byte(i + 4);
    for (i += 5; count-- && i + 9 <= packed.size(); i += 9) {
      Light l;
      memcpy(l.address, &packed[i], 8);
      l.endpoint = byte(i + 8);
      t.which.push_back(l);
    }
    times.push_back(t);
  }
  skipped = memory.getLong64("skip", 0);
}

static void useZone(const std::string &zone) {
  setenv("TZ", zone.c_str(), 1);
  tzset();
}

/** In autumn an hour comes twice. Set times go by the first one. */
static bool isSecond(time_t moment) {
  tm at, before;
  time_t earlier = moment - 3600;
  localtime_r(&moment, &at), localtime_r(&earlier, &before);
  return at.tm_hour == before.tm_hour && at.tm_min == before.tm_min;
}

/** Sunrise or sunset of the day with this noon on the wall, to the minute and good to about two; 0 when the sun does not rise or
 *  set that day, or the place is not known. The usual equation: https://en.wikipedia.org/wiki/Sunrise_equation */
static time_t sunAt(time_t wallNoon, bool rise) {
  int north, east;
  size_t place = timesLabel.find(':');
  if (place == std::string::npos || sscanf(timesLabel.c_str() + place, ":%d:%d", &north, &east) != 2) return 0;
  static const double RAD = M_PI / 180, NOON_2000 = 10957.5;  // in days since 1970, as all of these are from there
  double noon = round(wallNoon / 86400.0 - NOON_2000 + east / 36000.0) - east / 36000.0;
  double anomaly = (357.5291 + 0.98560028 * noon) * RAD;
  double along = anomaly + (1.9148 * sin(anomaly) + 0.02 * sin(2 * anomaly) + 0.0003 * sin(3 * anomaly) + 282.9372) * RAD;
  double middle = noon + 0.0053 * sin(anomaly) - 0.0069 * sin(2 * along);
  double tilt = asin(sin(along) * sin(23.4397 * RAD)), lat = north / 100.0 * RAD;
  double half = (sin(-0.833 * RAD) - sin(lat) * sin(tilt)) / (cos(lat) * cos(tilt));
  if (!(half >= -1 && half <= 1)) return 0;
  return (time_t)round((middle + (rise ? -1 : 1) * acos(half) / (2 * M_PI) + NOON_2000) * 1440) * 60;
}

/** When it comes on the day that is so many days after this moment's; 0 when it does not come that day. After sunset may be after
 *  midnight, and still belongs to the day before. */
static time_t momentOn(const Timed &t, time_t near, int day) {
  tm at;
  localtime_r(&near, &at);
  at.tm_mday += day, at.tm_hour = t.sun ? 12 : t.at / 100, at.tm_min = t.sun ? 0 : t.at % 100, at.tm_sec = 0, at.tm_isdst = -1;
  time_t moment = mktime(&at);
  if (!(t.days >> (at.tm_wday + 6) % 7 & 1)) return 0;
  if (t.sun) {
    time_t sun = sunAt(moment, t.sun == 1);
    return sun ? sun + t.from * 60 : 0;
  }
  // An hour that the change to summer time leaves out does not come that day.
  if (at.tm_hour * 100 + at.tm_min != t.at) return 0;
  return isSecond(moment) ? moment - 3600 : moment;
}

static bool isDue(const Timed &t, time_t moment) {
  for (int day = -1; day <= 1; day++)
    if (momentOn(t, moment, day) == moment) return true;
  return false;
}

/** The next moment something is set for, or 0. */
static time_t nextTime() {
  time_t now = time(nullptr), next = 0;
  if (!clockKnown) return 0;
  for (auto &t : times)
    for (int day = -1; day <= 8; day++) {
      time_t moment = momentOn(t, now, day);
      if (moment <= now) continue;
      if (!next || moment < next) next = moment;
      break;
    }
  return next;
}

static std::string timesLine() {
  return "TIMES:" + timesLabel.substr(0, timesLabel.find(':')) + (clockKnown ? ":1:" : ":0:") + std::to_string((long long)nextTime()) + ":" + std::to_string((long long)skipped) +
         ":" + std::to_string((long long)ranAt) + ":" + std::to_string(ranOf) + ":" + std::to_string(ranMissed);
}

/** One after another, so that a whole building does not talk at once. What is asked for last counts. */
static void ask(const Light &light, bool on, bool sure) {
  if (!sure) dueSince = 0;  // somebody wants something else since
  jobs.erase(std::remove_if(jobs.begin(), jobs.end(), [&](Job &j) { return sameLight(j.light, light); }), jobs.end());
  jobs.push_back({light, on, sure});
  // From here on only what it says itself counts: whoever asks for the list meanwhile must not take an old word for the answer.
  std::lock_guard<std::mutex> hold(listLock);
  for (auto &l : list)
    if (sameLight(l, light)) l.on = -1;
}

/** How long after each try the next one goes, while the light has not said that it did it. The last of them only when nobody is there to see. */
static uint32_t patience(const Job &j) {
  static const uint16_t AGAIN_MS[] = {350, 350, 350, 350, 700, 1500, 1500, 3000, 10000};
  static const int MOST = sizeof AGAIN_MS / sizeof *AGAIN_MS;
  return j.sent <= (j.sure ? MOST : MOST - 1) ? AGAIN_MS[j.sent - 1] : 0;
}

static void doJobs() {
  static uint32_t sentAt;
  static const uint32_t APART_MS = 60, LAST_MS = 2000;
  lightsFirst(pairUntil ? 300 : 0);
  if (jobs.empty() || millis() - sentAt < APART_MS) return;
  // Done as soon as the light says so: what a hand on the wall does after that is left alone.
  {
    std::lock_guard<std::mutex> hold(listLock);
    jobs.erase(std::remove_if(jobs.begin(), jobs.end(),
                              [](Job &j) {
                                if (!j.sent) return false;
                                for (auto &l : list)
                                  if (sameLight(l, j.light)) return l.on == (int)j.on;
                                return true;  // taken off the list meanwhile
                              }),
               jobs.end());
  }
  auto next = std::find_if(jobs.begin(), jobs.end(), [](Job &j) { return !j.sent; });
  if (next == jobs.end())
    next = std::find_if(jobs.begin(), jobs.end(), [](Job &j) { return millis() - j.sentAt > (patience(j) ?: LAST_MS); });
  if (next == jobs.end()) return;
  if (next->sent && !patience(*next)) return ranMissed += next->sure, (void)jobs.erase(next);
  sentAt = next->sentAt = millis(), next->sent++;
  {
    std::lock_guard<std::mutex> hold(listLock);
    for (auto &l : list)
      if (sameLight(l, next->light)) l.on = -1;  // only what it says from now on counts
  }
  if (!Zigbee.connected()) return;
  lightsFirst(500);  // until the light has answered too
  order(next->light, next->on);
  askState(next->light);
}

static void runTimes(time_t moment) {
  bool any = false;
  for (auto &t : times) {
    if (moment == skipped || !isDue(t, moment)) continue;
    if (!any) any = true, ranAt = moment, ranOf = ranMissed = 0;
    if (!dueSince) dueSince = moment;
    std::vector<Light> now;
    {
      std::lock_guard<std::mutex> hold(listLock);
      for (auto &l : list)
        if (t.all || std::any_of(t.which.begin(), t.which.end(), [&](const Light &w) { return sameLight(w, l); })) now.push_back(l);
    }
    for (auto &l : now) ask(l, t.on, true);
  }
  if (any) ranOf = std::count_if(jobs.begin(), jobs.end(), [](Job &j) { return j.sure; });
}

/** Every minute once, in order. One that was missed, because the power was out or the time not known, is not made up for.
 *  One that passed during a restart is: the last minute done stays in memory that only a power cut clears. */
static time_t minute;
static void serviceTimes() {
  if (!clockKnown) return;
  if (!isMain && !mainSpoke && mainThere()) return;  // just started: first it hears whether the main one is there to do them
  time_t now = time(nullptr) / 60;
  if (!minute && (doneMinute ^ DONE_MARK) == doneCheck) minute = doneMinute;
  // Set back an hour or less: it waits, rather than do the same again. Anything more was a wrong clock.
  if (!minute || now > minute + 10 || now < minute - 60) minute = now;
  // An extra hub only does them when the main one is silent; twice the same order would do no harm.
  // The main one has just fallen silent for good, which takes most of a minute to be sure of: what came due in it may not have been done.
  static bool wasThere;
  bool there = !isMain && mainThere();
  if (wasThere && !there) minute = std::min(minute, now - 1);
  wasThere = there;
  while (minute < now) ++minute, isMain || !mainThere() ? runTimes(minute * 60) : void();
  if (doneMinute != uint32_t(minute)) rememberMinute(minute);
}

static bool readLights(const std::string &text, std::vector<Light> &to);

/** `<hhmm, rise+0 or set-15>:<days>:<on|off>:<* or lights>` */
static bool readTimed(const std::string &text, Timed &t) {
  unsigned at = 0;
  int from = 0, sun = !text.compare(0, 4, "rise") ? 1 : !text.compare(0, 3, "set") ? 2 : 0;
  std::string rest = text;
  if (sun) {
    char *end;
    from = strtol(text.c_str() + (sun == 1 ? 4 : 3), &end, 10);
    if (from < -120 || from > 120 || *end != ':') return false;
    rest = std::string("0") + end;
  }
  char days[8] = "", state[4] = "";
  int used = 0;
  if (sscanf(rest.c_str(), "%4u:%7[1-7]:%3[a-z]:%n", &at, days, state, &used) != 3 || !used || at / 100 > 23 || at % 100 > 59) return false;
  if (strcmp(state, "on") && strcmp(state, "off")) return false;
  t = {(uint16_t)at, 0, !strcmp(state, "on"), rest.substr(used) == "*", {}, (uint8_t)sun, (int16_t)from};
  for (char *d = days; *d; d++) t.days |= 1 << (*d - '1');
  return t.all || readLights(rest.substr(used), t.which);
}

static void joinWifi();

static bool readLights(const std::string &text, std::vector<Light> &to) {
  for (size_t at = 0; at < text.size();) {
    size_t end = std::min(text.find(',', at), text.size());
    std::string one = text.substr(at, end - at);
    Light l;
    int endpoint = one.size() > 17 && one[16] == ':' ? atoi(one.c_str() + 17) : 0;
    if (endpoint < 1 || endpoint > 240 || !readAddress(one.substr(0, 16), l.address) || to.size() >= LIGHTS_MOST) return false;
    l.endpoint = endpoint;
    to.push_back(l);
    at = end + 1;
  }
  return !to.empty();
}

/** Written beside the ones that count, which are only let go once these are safely there. */
static bool keepTimes(const std::string &packed) {
  bool now = memory.getBool("timesNow", false), next = !now;
  if (memory.isKey(TIMES_KEYS[next])) memory.remove(TIMES_KEYS[next]);  // left by a power cut, and in the way
  if (memory.putBytes(TIMES_KEYS[next], packed.data(), packed.size()) != packed.size() || !memory.putBool("timesNow", next)) {
    if (memory.isKey(TIMES_KEYS[next])) memory.remove(TIMES_KEYS[next]);
    return false;
  }
  if (memory.isKey(TIMES_KEYS[now])) memory.remove(TIMES_KEYS[now]);
  return true;
}

/** All of them have arrived. */
static void takeTimes() {
  bool kept = keepTimes(packTimes(comingLabel, coming));
  if (kept && comingLabel != timesLabel) minute = 0, doneCheck = 0, dueSince = 0;  // what is new counts from now, not for a minute that is made up for
  if (kept) times = std::move(coming), timesLabel = comingLabel;
  coming.clear(), comingCount = 0;
  answer(kept ? "OK:times" : "ERR:no room for those times, so the old ones stay");
}

static bool onPageLine(const std::string &kind, const std::string &rest);
static bool callLight(const std::string &id, const std::string &what, const std::string &room);
static std::string names;  // "<address>:<endpoint>\t<name>\t<room>\n" for each light that somebody has given a name here

static void onLine(const std::string &line) {
  size_t colon = line.find(':');
  std::string kind = line.substr(0, colon), rest = colon == std::string::npos ? "" : line.substr(colon + 1);
  bool panel = asking && asking->panel;
  if (panel && kind != "HELLO" && kind != "LIGHTS" && kind != "SET") return answer("ERR:only for LightUsher");
  if (asking && asking->page) { if (onPageLine(kind, rest)) return; }
  else if (!panel && (kind == "NAMES" || kind == "CALL")) return hostAt = millis() | 1, void(onPageLine(kind, rest));
  else if (!panel) hostAt = millis() | 1;  // the screen's dot for LightUsher
  if (kind == "ZIGBEE") {
    if (!zigbeeRuns) return answer("ERR:no Zigbee network");
    ZigbeeStill still;
    esp_zb_ieee_addr_t own;
    uint8_t secret[16] = {}, tag[32];
    esp_zb_get_long_address(own);
    esp_zb_secur_primary_network_key_get(secret);
    mbedtls_sha256(secret, sizeof secret, tag, 0);
    memset(secret, 0, sizeof secret);
    answer("ZIGBEE:%04x:%d:%04x:%s:%08x:%02x%02x:%d", esp_zb_get_pan_id(), esp_zb_get_current_channel(), esp_zb_get_short_address(), hex(own).c_str(),
           unsigned(esp_zb_nwk_get_frame_counter()), tag[0], tag[1], airAt ? int((millis() - airAt) / 1000) : -1);
    esp_zb_nwk_neighbor_info_t n;
    for (esp_zb_nwk_info_iterator_t at = ESP_ZB_NWK_INFO_ITERATOR_INIT; esp_zb_nwk_get_next_neighbor(&at, &n) == ESP_OK;)
      answer("NEAR:%04x:%s:%d:%d", n.short_addr, hex(n.ieee_addr).c_str(), n.rssi, n.age);
    return;
  }
  if (kind == "HEALTH") {
    // Why as the chip counts them: 1 power, 3 told to, 4 crash, 5 to 7 watchdog, 9 too little power, 11 USB.
    answer("HEALTH:%lu:%d:%u:%u:%u", millis() / 1000, int(esp_reset_reason()), unsigned(ESP.getFreeHeap()), unsigned(ESP.getMinFreeHeap()),
           unsigned(ESP.getMaxAllocHeap()));
    return;
  }
  if (kind == "HELLO") {
    trustProgram(!panel && (!asking || !asking->page) && (asking || network.empty()));  // a new program is good when LightUsher can bring the next one
    answer("%s", helloLine().substr(0, helloLine().size() - 1).c_str());
    std::string wifi = wifiLine();
    answer("%s", wifi.substr(0, wifi.size() - 1).c_str());
    if (!panel && front) answer("%s", frontLine().substr(0, frontLine().size() - 1).c_str());
    if (!panel && (isMain || !list.empty())) answer("%s", timesLine().c_str());
    if ((!panel || asking->home) && !isMain) answer("%s", standbyLine().substr(0, standbyLine().size() - 1).c_str());
    return;
  }
  if (kind == "TIMES") {
    size_t at = rest.find(':');
    char *end = nullptr;
    size_t count = at == std::string::npos ? TIMES_MOST + 1 : strtoul(rest.c_str() + at + 1, &end, 10);
    std::string place = end ? end : "";
    int north = 0, east = 0, used = 0;
    if (!place.empty() && (sscanf(place.c_str(), ":%6d:%6d%n", &north, &east, &used) != 2 || (size_t)used != place.size() || abs(north) > 9000 || abs(east) > 18000))
      return answer("ERR:what place?");
    if (!isMain && list.empty()) return answer("ERR:only the main hub keeps times");
    if (count > TIMES_MOST || !at || at > 32) return answer("ERR:which times?");
    comingLabel = rest.substr(0, at) + place, comingCount = count, comingFrom = asking;
    coming.clear();
    return count ? void() : takeTimes();
  }
  if (kind == "AT") {
    Timed t;
    if (!comingCount || comingFrom != asking) return answer("ERR:TIMES first");  // two who tell at once are not mixed
    if (!readTimed(rest, t)) return comingCount = 0, answer("ERR:not a time");  // all of them or none
    coming.push_back(t);
    return coming.size() < comingCount ? void() : takeTimes();
  }
  if (kind == "CLOCK") {
    size_t at = rest.find(':');
    long long now = strtoll(rest.c_str(), nullptr, 10);
    std::string zone = at == std::string::npos ? "" : rest.substr(at + 1);
    if (now < 1700000000 || zone.empty() || zone.size() > 60) return answer("ERR:what time?");
    if (zone != memory.getString("zone", "").c_str()) memory.putString("zone", zone.c_str());
    useZone(zone);
    // The internet's time is better than a Mac's, unless that was long ago.
    if (!netClockAt || millis() - netClockAt > 86400000) {
      timeval tv = {(time_t)now, 0};
      if (settimeofday(&tv, nullptr)) return answer("ERR:the clock could not be set");
    }
    clockKnown = true;
    return answer("OK:clock");
  }
  if (kind == "SKIP") {
    skipped = strtoll(rest.c_str(), nullptr, 10);
    memory.putLong64("skip", skipped);
    return answer("OK:skip");
  }
  if (kind == "NET") {
    if (asking) return answer("ERR:only over USB");
    size_t a = rest.find('\t'), b = rest.find('\t', a + 1);
    std::string newKey = b == std::string::npos ? "" : rest.substr(b + 1);
    if (a == std::string::npos || (a && !isHex(newKey, 32))) return answer("ERR:network, password and key");
    endTrial(false);
    network = rest.substr(0, a), password = a ? rest.substr(a + 1, b - a - 1) : "", key = a ? newKey : "";
    keepWifi();
    memory.putString("place", ""), placeChannel = 0;
    memory.putString("key", key.c_str());
    memory.putBool("lu", knowsLightUsher = a);
    for (auto &c : callers) drop(c);
    joinWifi();
    return answer("OK:wifi");
  }
  if (kind == "FRONT") return asking ? takeFrontProgram(*asking, rest) : answer("ERR:only over Wi-Fi");
  if (kind == "UPDATE") return asking ? takeProgram(*asking, rest) : answer("ERR:only over Wi-Fi");
  if (kind == "PAGE" && !asking) return openPage();  // as a short press of the button
  if (kind == "NAME" && !rest.empty()) {
    name = rest.substr(0, 20);
    memory.putString("name", name.c_str());
    return sayHello();
  }
  if (kind == "COPY") {
    if (!isMain || !Zigbee.connected() || jump) return answer("ERR:no Zigbee network of its own");
    if (key.empty()) return answer("ERR:no key to seal it with");
    if (!makeCopy()) return answer("ERR:its memory could not be read");
    copyAt = 0, copyFor = asking, copyNumber = asking ? asking->number : 0;
    return;
  }
  if (kind == "TAKE") {
    if (isMain && !list.empty()) return answer("ERR:it is the main hub, and has lights");  // a new board may take it too
    if (key.empty()) return answer("ERR:no key");
    return rest == "now" ? takePlace() : takeCopy(rest);
  }
  if ((kind == "MAIN" && (rest == "1" || rest == "0")) || kind == "RETIRE") {
    bool retires = kind == "RETIRE";  // another hub has its place, and its lights
    if (isMain == (rest == "1" && !retires) && !(retires && !memory.isKey("as"))) return sayHello();
    if (!retires) {
      std::lock_guard<std::mutex> hold(listLock);
      if (isMain && !list.empty()) return answer("ERR:it has lights, which it would forget");
    }
    memory.remove("gone"), memory.remove("as"), memory.remove("jump");
    memory.putBool("main", rest == "1" && !retires);
    if (retires) {
      // The hub in its place has its address on the Zigbee network too, and there can be only one of each: this one takes another, for good.
      uint8_t mac[6];
      esp_read_mac(mac, ESP_MAC_WIFI_STA);
      // Never the same one twice: its message counter starts at the beginning again, and whoever knows the address turns old numbers away.
      uint32_t any = esp_random();
      uint8_t as[] = {uint8_t(any), uint8_t(any >> 8), uint8_t(any >> 16), 0xFE, 0xFF, mac[2], mac[1], uint8_t(mac[0] | 2)};
      memory.putBytes("as", as, sizeof as);
    }
    memory.remove("lights");
    for (auto *key : TIMES_KEYS) memory.remove(key);
    memory.remove("timesNow");
    answer("OK:restarting");
    lastWords();
    return Zigbee.factoryReset(true);
  }
  if (kind == "PAIR") {
    if (!isMain) return answer("ERR:only the main hub lets new switches in");
    if (!zigbeeRuns) return answer("ERR:no Zigbee network");
    int seconds = constrain(atoi(rest.c_str()), 0, PAIR_MOST);
    letIn(seconds);
    return answer("OK:pairing %d", seconds);
  }
  if (kind == "LIGHTS") {
    std::string all;
    {
      std::lock_guard<std::mutex> hold(listLock);
      for (auto &l : list) all += lightLine(l);
      all += "LIGHTS:" + std::to_string(list.size()) + "\n";
    }
    if (asking) return sendTo(*asking, all);
    return (void)Serial.print(all.c_str());
  }
  if (kind == "KNOW") {
    if (isMain) return answer("ERR:the main hub knows its lights itself");
    std::vector<Light> all;
    if (!rest.empty() && !readLights(rest, all)) return answer("ERR:which lights?");
    {
      std::lock_guard<std::mutex> hold(listLock);
      if (pack(all) != pack(list)) list = all, listChanged = true;
      for (auto &l : list) l.tell = false;
    }
    return answer("OK:knows %u", unsigned(all.size()));
  }
  if (kind == "SET" || kind == "FORGET") {
    esp_zb_ieee_addr_t address;
    if (!readAddress(rest.substr(0, 16), address)) return answer("ERR:which light?");
    if (kind == "FORGET") {
      int only = rest.size() > 17 ? atoi(rest.c_str() + 17) : 0;  // one half of a double switch
      if (zigbeeRuns) {
        // The library's list too, or takeNew() would bring it straight back.
        ZigbeeStill still;
        for (auto *d : lights.getBoundDevices())
          if (!memcmp(d->ieee_addr, address, 8) && (!only || d->endpoint == only)) unbind(d), lights.removeBoundDevice(d);
      }
      std::lock_guard<std::mutex> hold(listLock);
      for (size_t i = list.size(); i--;) {
        if (memcmp(list[i].address, address, 8) || (only && list[i].endpoint != only)) continue;
        if (gone.size() >= LIGHTS_MOST) gone.erase(gone.begin());
        gone.push_back(list[i]);
        list.erase(list.begin() + i), listChanged = true;
      }
      jobs.erase(std::remove_if(jobs.begin(), jobs.end(), [&](Job &j) { return !memcmp(j.light.address, address, 8) && (!only || j.light.endpoint == only); }),
                 jobs.end());
      for (size_t at = 0; (at = names.find(rest, at)) != std::string::npos;) {  // what it was called; without an endpoint, both halves
        std::string id = names.substr(at, names.find('\t', at) - at);
        if (id.size() > 32 || (at && names[at - 1] != '\n') || (only && id != rest) || !callLight(id, "", "")) at++;
      }
      for (auto &c : callers) if (c.page) sendTo(c, "FORGOT:" + rest + "\n");
      return answer("OK:forgotten");
    }
    int endpoint = 0;
    char state[4] = "";
    if (rest.size() < 20 || sscanf(rest.c_str() + 16, ":%d:%3s", &endpoint, state) != 2 || endpoint < 1 || endpoint > 240 ||
        (strcmp(state, "on") && strcmp(state, "off")))
      return answer("ERR:on or off?");
    if (!Zigbee.connected()) return answer("ERR:no Zigbee network");
    Light light;
    memcpy(light.address, address, 8), light.endpoint = endpoint;
    {
      std::lock_guard<std::mutex> hold(listLock);
      if (std::none_of(list.begin(), list.end(), [&](Light &l) { return sameLight(l, light); })) return answer("ERR:which light?");
    }
    return ask(light, !strcmp(state, "on"), false);
  }
  answer("ERR:unknown command");
}

static void serviceUsb() {
  static std::string line;
  static bool tooLong;
  while (Serial.available()) {
    char c = Serial.read();
    if (c == '\r') continue;
    if (c != '\n') {
      if (line.size() < LINE_MOST) line += c;
      else tooLong = true;
      continue;
    }
    if (!tooLong && !line.empty()) onLine(line);
    line.clear(), tooLong = false;
  }
}

// ---- Wi-Fi

// One radio does Wi-Fi and Zigbee, and takes turns. Three things keep the lights quick:
// - The lights go first for as long as something is on its way to one of them (lightsFirst()), and Wi-Fi the rest of the time.
// - While Wi-Fi searches every channel, some 25 seconds, hardly an order gets through (8 of 43). So it looks only where the network was last, a
//   third of a second, and searches everywhere seldom. Joining there without looking first would search everywhere too when it is gone.
// - Neither begins while a light waits for something.
static uint8_t placeOf[6];
static int joinTry;          // 0: just lost, or nothing tried yet
static uint32_t joinAt, searchedAt;  // the second one: everywhere, and 0 for never
static bool looking, searching, scanning;
static uint32_t onSince;  // since when it is on the network it was told to join, 0 when it is not

static void searchWifi() {
  searching = true, searchedAt = millis() | 1;
  WiFi.setScanMethod(WIFI_ALL_CHANNEL_SCAN);  // the strongest access point, not the first one heard
  WiFi.begin(network.c_str(), password.c_str());
}

static void seekWifi() {
  bool place = placeChannel;
  // A hub that was never on Wi-Fi yet has somebody waiting beside it, and may search more often at first.
  bool maySearch = !searchedAt || millis() - searchedAt > (place || joinTry > 3 ? SEARCH_MS : REJOIN_MS);
  searching = false;
  if (maySearch && (joinTry || !place)) searchWifi();
  else if (place) looking = WiFi.scanNetworks(true, true, false, 300, placeChannel, network.c_str(), placeOf) == WIFI_SCAN_RUNNING;
  joinTry++, joinAt = millis();
}

/** The look at the place where it was is over: join when it is there. */
static void afterLook() {
  int found = WiFi.scanComplete();
  if (found == WIFI_SCAN_RUNNING) return;
  looking = false;
  WiFi.scanDelete();
  if (found < 1) return (void)(joinFailure = WIFI_REASON_NO_AP_FOUND);
  WiFi.setScanMethod(WIFI_FAST_SCAN);
  WiFi.begin(network.c_str(), password.c_str(), placeChannel, placeOf);
}

static void rememberPlace() {
  const uint8_t *at = WiFi.BSSID();
  if (!at || (placeChannel == WiFi.channel() && !memcmp(at, placeOf, 6))) return;
  memcpy(placeOf, at, 6), placeChannel = WiFi.channel();
  char text[20];
  snprintf(text, sizeof text, "%d:%02x%02x%02x%02x%02x%02x", placeChannel, at[0], at[1], at[2], at[3], at[4], at[5]);
  memory.putString("place", text);
}

static void readPlace() {
  unsigned b[6];
  if (sscanf(memory.getString("place", "").c_str(), "%d:%2x%2x%2x%2x%2x%2x", &placeChannel, b, b + 1, b + 2, b + 3, b + 4, b + 5) != 7 || placeChannel < 1)
    return (void)(placeChannel = 0);
  for (int i = 0; i < 6; i++) placeOf[i] = b[i];
}

static void joinWifi() {
  joinFailure = 0, joinTry = 0, searchedAt = 0, looking = false;
  onSince = 0;
  if (hasFront) return frontState = "joining", frontAddress.clear(), (void)tellFront("J" + network + "\t" + password);  // an empty one too: then it leaves the network
  server.end();
  WiFi.disconnect(true);
  if (network.empty()) return (void)WiFi.mode(ownWifi ? WIFI_AP : WIFI_OFF);
  WiFi.persistent(false);
  WiFi.setHostname("houselights-hub");
  WiFi.mode(ownWifi ? WIFI_AP_STA : WIFI_STA);
  // Wi-Fi and Zigbee take turns on one radio: Wi-Fi has to rest in between, and the driver has to know of both.
  WiFi.setSleep(WIFI_PS_MIN_MODEM);
  esp_coex_wifi_i154_enable();
  WiFi.setAutoReconnect(false);  // serviceWifi() does, at a time that suits the lights
  seekWifi();
}

// ---- The hub's own page: see the top of this file

static const uint32_t PAGE_MS = 600000, ERASE_MS = 60000, TRIAL_MS = 45000;
static const int PAGE_TRIES = 5, PAGE_VISITS = 60;
static const size_t NAMES_MOST = 3900;
static int pageTries, pageVisits;  // wrong codes; and everybody who began, for each costs some work
static std::string beforeNetwork, beforePassword;  // what the hub goes back to when the network the page named does not work
static uint32_t trialUntil, restartAt;

static std::string hmacOf(const std::string &key, const std::string &text) {
  uint8_t out[32];
  mbedtls_md_hmac(mbedtls_md_info_from_type(MBEDTLS_MD_SHA256), (const uint8_t *)key.data(), key.size(), (const uint8_t *)text.data(), text.size(), out);
  return std::string((const char *)out, sizeof out);
}
static std::string hexOf(const std::string &bytes) { return hexOf((const uint8_t *)bytes.data(), bytes.size()); }
/** Nothing for what is not hex digits in pairs. */
static std::string unhex(const std::string &hex) {
  std::string bytes;
  if (hex.size() % 2 || !isHex(hex, hex.size())) return "";
  for (size_t i = 0; i < hex.size(); i += 2) bytes += (char)strtoul(hex.substr(i, 2).c_str(), nullptr, 16);
  return bytes;
}
static std::string randomHex(size_t bytes) {
  uint8_t some[32];
  esp_fill_random(some, sizeof some);
  return hexOf(some, std::min(bytes, sizeof some));
}

/** What is said, hidden under a stream of its own for every line, and sealed. `to`: h from the hub, p from the page. */
static std::string hide(const std::string &session, char to, uint32_t number, std::string text) {
  std::string tag = std::string(1, to) + ":" + std::to_string(number) + ":", stream;
  for (size_t i = 0; i < text.size(); i++) {
    if (i % 32 == 0) stream = hmacOf(session, tag + std::to_string(i / 32));
    text[i] ^= stream[i % 32];
  }
  return text;
}
static std::string sealOf(const std::string &session, char to, uint32_t number, const std::string &hidden) {
  return hexOf(hmacOf(session, std::string("seal:") + to + ":" + std::to_string(number) + ":" + hidden)).substr(0, 32);
}
static std::string sealed(Caller &c, const std::string &text) {
  std::string all;
  for (size_t at = 0; at < text.size(); at += 600) {
    std::string hidden = hexOf(hide(c.session, 'h', c.said, text.substr(at, 600)));
    all += "SEAL:" + hidden + ":" + sealOf(c.session, 'h', c.said++, hidden) + "\n";
  }
  return all;
}
/** The line under the seal, or nothing when it is not theirs or not the next one. */
static std::string unsealed(Caller &c, const std::string &line) {
  size_t colon = line.rfind(':');
  if (line.compare(0, 5, "SEAL:") || colon < 7 || colon == std::string::npos) return "";
  std::string hidden = line.substr(5, colon - 5);
  if (!same(line.substr(colon + 1), sealOf(c.session, 'p', c.heard, hidden))) return "";
  return hide(c.session, 'p', c.heard++, unhex(hidden));
}

static bool ownTold;  // the board that does the Wi-Fi has heard whether our own network is to be open

static void setOwnWifi(bool open) {
  if (ownWifi == open) return;
  ownWifi = open;
  ownTold = false;
  if (hasFront) return;  // serviceFront() tells it, until it has got through
  if (open) WiFi.mode(network.empty() ? WIFI_AP : WIFI_AP_STA), WiFi.softAP(ownName().c_str(), pageCode.c_str()), WiFi.setTxPower(WIFI_POWER_8_5dBm);
  else WiFi.softAPdisconnect(true);
}

static void closePage() {
  setOwnWifi(false);
  pageCode.clear(), pageUntil = 0;
  for (auto &c : callers) if (c.page) drop(c);
}

/** A short press: shows a code, and hides it again. Without a network to be found on, the hub opens one of its own. */
static void openPage() {
  if (!pageCode.empty()) return closePage();
  if (hasFront && atoi(frontVersion.c_str()) < 4) return;  // the board that does the Wi-Fi knows no page yet
  static const char LETTERS[] = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";  // none that looks like another one
  while (pageCode.size() < 8) {
    uint8_t any;
    esp_fill_random(&any, 1);
    if (any < 248) pageCode += LETTERS[any % 31];
  }
  pageTries = pageVisits = 0, pageUntil = (millis() + PAGE_MS) | 1;
  if (!onWifi()) setOwnWifi(true);
  Serial.print(("CODE:" + pageCode + "\n").c_str());  // for a hub without a screen: whoever holds the cable may do anything anyway
}

/**
 * Two steps. PAGE:<their half of a key that is made for this one visit> -> DOOR:<ours>. Then OPEN:<proof> shows that they know the code, and our answer that we do.
 * What is said afterwards hangs on that key, which neither half gives away: somebody who wrote all of it down and works out the code later has nothing. The code
 * itself is made slow to guess, a thousand turns for each try, for one who stands in the middle and has to be quick.
 */
static void openSession(Caller &c, const std::string &line) {
  auto no = [&](const char *why) { answer("ERR:%s", why), drop(c); };
  if (pageCode.empty()) return no("closed");
  if (!line.compare(0, 5, "PAGE:")) {
    std::string theirs = unhex(line.substr(5));
    if (theirs.size() != 32 || !c.session.empty() || ++pageVisits > PAGE_VISITS) return no("wrong code");
    uint8_t secret[32], ours[32], both[32];
    esp_fill_random(secret, sizeof secret);
    bool good = x25519::times(both, secret, (const uint8_t *)theirs.data()) && x25519::times(ours, secret);
    memset(secret, 0, sizeof secret);
    if (!good) return no("wrong code");
    std::string k = hmacOf(pageCode, c.challenge);
    for (int i = 0; i < 1000; i++) k = hmacOf(pageCode, k);
    std::string halves = hexOf((const uint8_t *)theirs.data(), 32) + ":" + hexOf(ours, 32);
    // Kept until OPEN: what they have to say, what we say then, and the key.
    c.session = hmacOf(k, "page:" + halves) + hmacOf(k, "house:" + halves) + hmacOf(k, "session:" + hexOf(both, 32));
    return answer("DOOR:%s", hexOf(ours, 32).c_str());
  }
  std::string kept;
  std::swap(kept, c.session);
  if (kept.size() != 96 || !same(line.substr(5), hexOf(kept.substr(0, 32)))) {
    if (kept.size() == 96 && ++pageTries >= PAGE_TRIES) closePage();  // another code, for who stands at the hub
    return no("wrong code");
  }
  c.proven = true;
  if (c.wired) tellFront("K" + whoIs(c));
  answer("OK:page:%s", hexOf(kept.substr(32, 32)).c_str());
  c.session = kept.substr(64), c.said = c.heard = 0, c.page = true;
}

/** Home Assistant's key: worked out from LightUsher's, so that the code LightUsher copies is the same one; or one of its own. */
static std::string houseKey() { return house.empty() ? proof("home-assistant") : house; }

static void loadPage() {
  std::vector<char> both(memory.getBytesLength("wifi"));
  if (!both.empty()) memory.getBytes("wifi", both.data(), both.size());
  auto tab = std::find(both.begin(), both.end(), '\t');
  if (tab != both.end()) network.assign(both.begin(), tab), password.assign(tab + 1, both.end());
  house = memory.getString("house", "").c_str();
  knowsLightUsher = memory.getBool("lu", !key.empty()), allowsHome = memory.getBool("ha", true);
  std::vector<char> text(memory.getBytesLength("names"));
  if (!text.empty()) memory.getBytes("names", text.data(), text.size()), names.assign(text.begin(), text.end());
}

/** Without LightUsher the hub still needs a key: one that nobody has. */
static void ownKey() {
  key = randomHex(16);
  memory.putString("key", key.c_str());
  memory.putBool("lu", knowsLightUsher = false);
}

/** Name and password in one piece, so that a power cut leaves the old pair or the new one. Beside it as programs before 23 had them: one may come back. */
static bool keepWifi() {
  std::string both = network + "\t" + password;
  if (memory.putBytes("wifi", both.data(), both.size()) != both.size()) return false;
  memory.putString("network", network.c_str());
  memory.putString("password", password.c_str());
  return true;
}

static void endTrial(bool worked) {
  if (!trialUntil) return;
  trialUntil = 0;
  if (worked && keepWifi()) {
    if (key.empty()) ownKey();
  } else {
    network = beforeNetwork, password = beforePassword;
  }
  beforeNetwork.clear(), beforePassword.clear();
}

static std::string appsLine() {
  bool host = std::any_of(std::begin(callers), std::end(callers), [](const Caller &c) { return c.proven && !c.panel && !c.page; });
  auto flag = [](bool yes) { return yes ? std::string("1") : std::string("0"); };
  return "APPS:" + flag(knowsLightUsher) + ":" + flag(host || (hostAt && millis() - hostAt < HOST_MS)) + ":" + flag(allowsHome && (knowsLightUsher || !house.empty())) + ":" + flag(homeHere()) + "\n";
}

/** Takes what a light is called, or with two empty names forgets it. False when there is no room. */
static bool callLight(const std::string &id, const std::string &what, const std::string &room) {
  std::string rest, line = id + "\t" + what + "\t" + room + "\n";
  size_t same = names.find(line);
  if (same != std::string::npos && (!same || names[same - 1] == '\n')) return true;  // nothing new: that would only wear the memory
  for (size_t at = 0, end; at < names.size(); at = end + 1) {
    end = std::min(names.find('\n', at), names.size());
    if (names.compare(at, id.size() + 1, id + "\t")) rest += names.substr(at, end - at) + "\n";
  }
  if (!what.empty() || !room.empty()) rest += line;
  if (rest.size() > NAMES_MOST || !keep("names", rest)) return false;
  return names = rest, true;
}

static void armErase() { closePage(), eraseFresh = false, heldFor = 0, eraseUntil = (millis() + ERASE_MS) | 1; }

/** Everything this hub knows, its lights too: as new. Every switch and plug has to be added again. */
static void eraseAll() {
  sayAll("ERR:everything is being erased\n");
  lastWords();
  memory.clear();
  Zigbee.factoryReset(true);
}

/** The Wi-Fi, and who may come. The lights, their names and the Zigbee network stay. */
static void forgetApps() {
  trialUntil = 0;
  for (auto *what : {"wifi", "network", "password", "key", "house", "lu", "ha", "place"}) memory.remove(what);
  answer("OK:restarting");
  restartAt = (millis() + 500) | 1;  // a second board still has to pass that on
}

static void scanWifi() {
  if (hasFront) return tellFront("Q") ? void() : answer("SEEN:");
  if (looking || searching) looking = searching = false, joinAt = millis(), WiFi.scanDelete(), WiFi.disconnect();  // it tries that network again later
  WiFi.scanNetworks(true);
  scanning = true;
}

/** What only the page may ask. False: it may ask this too, and it is answered as for anybody. */
static bool onPageLine(const std::string &kind, const std::string &rest) {
  if (restartAt) return true;
  if (asking && asking->page) pageUntil = (millis() + PAGE_MS) | 1;
  if (kind == "HELLO") return sendTo(*asking, appsLine()), false;
  if (kind == "LIGHTS" || kind == "SET") return false;
  if (kind == "NAME") return std::any_of(rest.begin(), rest.end(), [](char c) { return uint8_t(c) < ' '; }) ? answer("ERR:what name?"), true : false;
  if (kind == "FORGET") return false;
  if (kind == "PAIR") {
    if (isMain && zigbeeRuns) sayAll("PAIRING:" + std::to_string(constrain(atoi(rest.c_str()), 0, PAIR_MOST)) + "\n");  // LightUsher shows it too
    return false;
  }
  if (kind == "KEYS") {  // LightUsher, which has shown the code: from now on its key is this hub's
    if (!isHex(rest, 32)) return answer("ERR:what key?"), true;
    for (auto &c : callers) if (c.proven && !c.home && !c.page) drop(c);
    key = rest;
    memory.putString("key", key.c_str());
    memory.putBool("lu", knowsLightUsher = true);
    return answer("OK:key"), true;
  }
  if (kind == "APPS") return sendTo(*asking, appsLine()), true;
  if (kind == "NAMES") {
    std::string all;
    for (size_t at = 0, end; at < names.size(); at = end + 1) end = std::min(names.find('\n', at), names.size()), all += "CALLED:" + names.substr(at, end - at) + "\n";
    all += "CALLED:\n";
    return asking ? sendTo(*asking, all) : (void)Serial.print(all.c_str()), true;
  }
  if (kind == "CALL") {
    size_t a = rest.find('\t'), b = rest.find('\t', a + 1);
    std::vector<Light> which;
    bool odd = std::any_of(rest.begin(), rest.end(), [](char c) { return uint8_t(c) < ' ' && c != '\t'; });
    if (a == std::string::npos || b == std::string::npos || odd || rest.find('\t', b + 1) != std::string::npos || b - a > 81 || rest.size() - b > 81 ||
        !readLights(rest.substr(0, a), which) || which.size() != 1)
      return answer("ERR:what name?"), true;
    {
      std::lock_guard<std::mutex> hold(listLock);
      if (std::none_of(list.begin(), list.end(), [&](Light &l) { return sameLight(l, which[0]); })) return answer("ERR:which light?"), true;
    }
    if (!callLight(rest.substr(0, a), rest.substr(a + 1, b - a - 1), rest.substr(b + 1))) return answer("ERR:no room for that name"), true;
    return sayAll("CALLED:" + rest + "\n"), true;
  }
  if (kind == "SCAN") return scanWifi(), true;
  if (kind == "WIFI") {
    size_t a = rest.find('\t');
    std::string word = a == std::string::npos ? "" : rest.substr(a + 1);
    if (!a || a > 32 || word.size() > 63 || (!word.empty() && word.size() < 8) || rest.find('\n') != std::string::npos) return answer("ERR:network and password"), true;
    if (!trialUntil) beforeNetwork = network, beforePassword = password;
    network = rest.substr(0, a), password = word, trialUntil = (millis() + TRIAL_MS) | 1;
    memory.putString("place", ""), placeChannel = 0;
    answer("OK:wifi");
    return joinWifi(), true;
  }
  if (kind == "HOUSE") {
    if (!allowsHome || (!knowsLightUsher && house.empty())) return answer("ERR:Home Assistant is off"), true;
    std::string hello = helloLine();
    return answer("HOUSE:%s:%s:%s", houseKey().c_str(), hello.substr(hello.find(':', 22) + 1, 12).c_str(), onWifi() ? wifiAddress().c_str() : ""), true;
  }
  if (kind == "APP") {
    bool on = rest.size() > 3 && !rest.compare(rest.size() - 3, 3, ":on");
    if (rest == "home:on" || rest == "home:off") {
      if (!on) house.clear();
      else if (!knowsLightUsher && house.empty()) house = randomHex(32);
      memory.putString("house", house.c_str());
      memory.putBool("ha", allowsHome = on);
      if (!on) for (auto &c : callers) if (c.home) drop(c);
    } else if (rest == "lightusher:off") {
      if (allowsHome && knowsLightUsher && house.empty()) house = proof("home-assistant"), memory.putString("house", house.c_str());  // its code goes on working
      ownKey();
      for (auto &c : callers) if (c.proven && !c.home && !c.page) drop(c);
      hostAt = 0;
    } else {
      return answer("ERR:which app?"), true;
    }
    return sayAll(appsLine()), true;
  }
  if (kind == "RESET" && rest == "apps") return forgetApps(), true;
  if (kind == "RESET" && rest == "all") return answer("OK:hold"), armErase(), true;
  return answer("ERR:not from here"), true;
}

static void servicePage() {
  uint32_t now = millis();
  if (restartAt && (int32_t)(now - restartAt) >= 0) Serial.flush(), ESP.restart();
  if (pageUntil && (int32_t)(now - pageUntil) >= 0) closePage();
  if (eraseUntil && !heldFor && (int32_t)(now - eraseUntil) >= 0) eraseUntil = 0;
  if (restartAt) return;
  bool there = onWifi() && (hasFront || network == WiFi.SSID().c_str());
  onSince = !there ? 0 : onSince ? onSince : now | 1;
  int32_t on = onSince ? now - onSince : -1;  // onSince may be a moment ahead
  // It counts once it has held for a moment. The hub's own network goes a little later, so that the page there still hears how it went.
  if (trialUntil && on > 1500) endTrial(true), sayAll(wifiLine());
  else if (trialUntil && (int32_t)(now - trialUntil) >= 0) sayAll(wifiLine()), endTrial(false), joinWifi();
  if (ownWifi && !trialUntil && on > 60000) setOwnWifi(false);
  if (scanning && !hasFront) {
    int found = WiFi.scanComplete();
    if (found == WIFI_SCAN_RUNNING) return;
    scanning = false;
    for (int i = 0; i < std::min(found, 20); i++) seen(WiFi.SSID(i).c_str() + std::string("\t") + std::to_string(WiFi.RSSI(i)) + "\t" + (WiFi.encryptionType(i) == WIFI_AUTH_OPEN ? "0" : "1"));
    seen(""), WiFi.scanDelete();
  }
}

static void onWifiLine(Caller &c, const std::string &line) {
  asking = &c;
  if (c.page) {
    std::string said = unsealed(c, line);
    if (said.empty()) drop(c);
    else onLine(said);
  } else if (c.proven) {
    onLine(line);
  } else if (!line.compare(0, 5, "PAGE:") || !line.compare(0, 5, "OPEN:")) {
    openSession(c, line);
  } else {
    // KEY:<64 hex>:<32 hex>
    std::string proven = line.size() == 101 ? line.substr(4, 64) : "", theirs = line.size() == 101 ? line.substr(69) : "";
    std::string rest = c.challenge + ":" + wifiAddress();
    bool host = same(proven, proof("hub:" + rest));
    std::string home = proof("home-assistant");
    if (!host && !house.empty() && same(proven, proof("ha:" + rest, house))) home = house;
    c.home = !host && allowsHome && same(proven, proof("ha:" + rest, home));
    c.panel = c.home || (!host && same(proven, proof("room:" + rest)));
    if (line.compare(0, 4, "KEY:") || !isHex(theirs, 32) || (!host && !c.panel)) {
      answer("ERR:wrong key");
      drop(c);
    } else {
      c.proven = true;
      if (c.wired) tellFront("K" + whoIs(c));
      homeSeen |= c.home;
      answer("OK:key:%s", proof("house:" + theirs, c.home ? home : key).c_str());
    }
  }
  asking = nullptr;
}

/** Somebody has called: they hear who this is, and what to prove the key with. */
static void welcome(Caller &c) {
  uint8_t random[16];
  esp_fill_random(random, sizeof random);
  c.challenge = hexOf(random, sizeof random);
  c.there = true;
  c.since = c.heardAt = millis();
  sendTo(c, helloLine() + "CHALLENGE:" + c.challenge + "\n");
}

static void seen(const std::string &line) {
  for (auto &c : callers) if (c.page) sendTo(c, "SEEN:" + line + "\n");
}

static void onFront(const std::string &m) {
  char what = m[0];
  if (what == 'F') {
    std::string part[6];
    for (size_t at = 1, i = 0, end; i < 6; i++, at = end + 1) {
      end = m.find('\t', at);
      part[i] = m.substr(at, end == std::string::npos ? end : end - at);
      if (end == std::string::npos) break;
    }
    // Word of the network before this one, still on its way when it was told of another.
    if (atoi(part[0].c_str()) >= 4 && part[5] != network) part[2] = "joining", part[3].clear(), part[4].clear();
    bool news = part[0] != frontVersion || part[1] != frontBoard, moved = part[2] != frontState || part[3] != frontAddress;
    frontVersion = part[0], frontBoard = part[1], frontState = part[2], frontAddress = part[3], frontSignal = part[4];
    if (news) sayAll(frontLine());
    if (moved) sayAll(wifiLine());
    return;
  }
  if (what == 'T') {
    timeval now = {(time_t)strtoll(m.c_str() + 1, nullptr, 10), 0};
    if (now.tv_sec > 1700000000 && now.tv_sec < 4100000000) settimeofday(&now, nullptr), netClockAt = millis() | 1, clockKnown = true;
    return;
  }
  if (what == 'W') return seen(m.substr(1));
  size_t n = m.size() > 2 ? m[1] - '0' : 99;
  if (n >= std::size(callers)) return;
  Caller &c = callers[n];
  if (what == 'O') {
    if (c.there && c.wired) c.there = false;  // that one has gone; there is nobody to hang up on
    drop(c);
    c.wired = true, c.number = m[2];
    return welcome(c);
  }
  if (!c.there || !c.wired || uint8_t(m[2]) != c.number) return;
  if (what == 'C') return c.there = false, drop(c);
  c.heardAt = millis();
  if (what == 'B') { if (programHere && asking == &c) programPart.append(m, 3); }
  if (what != 'L' || m.size() - 3 > (c.proven ? LINE_MOST : STRANGER_MOST)) return;
  // While a program comes in, lights are still switched for the others; everything else has to wait.
  if (programHere && (asking == &c || !c.proven || m.compare(3, 4, "SET:"))) return;
  Caller *before = asking;
  onWifiLine(c, m.substr(3));
  asking = before;
}

static void serviceFront() {
  static uint32_t sessions, shoutAt;
  if (!front) return;
  front->service(millis());
#ifdef FRONT_TX_PIN
  // Nobody there yet: perhaps on the other pins. Never once somebody has spoken, and not for good on either pair.
  static uint32_t openedAt;
  if (!hasFront && !front->up() && !front->sessions() && millis() - openedAt > 1100) openedAt = millis(), openWires();
#endif
  if (front->sessions() != sessions) {  // a new board, or it has started again: it knows nothing any more
    sessions = front->sessions();
    for (auto &c : callers) { if (c.wired) c.there = false; drop(c); }
    programLost = true;
    if (!hasFront) {
      server.end();
      WiFi.disconnect(true), WiFi.mode(WIFI_OFF);
      hasFront = true;
    }
    frontState = "joining", frontAddress.clear(), frontVersion.clear();
    tellFront("J" + network + "\t" + password);
    ownTold = false;  // either board may have started again while it was open
    sayAll(wifiLine());
  }
  if (!hasFront) return;
  if (front->up()) {
    frontGone = 0;
    if (!ownTold) ownTold = tellFront(ownWifi ? "P" + ownName() + "\t" + pageCode : "P");
  } else {
    if (!frontGone) {
      frontGone = millis() | 1, frontState = "joining", frontAddress.clear(), programLost = true;
      for (auto &c : callers) { if (c.wired) c.there = false; drop(c); }
      sayAll(wifiLine());
    } else if (millis() - frontGone > FRONT_GONE_MS) {  // better one board that does both than a hub nobody can reach
      hasFront = false, frontGone = 0, frontVersion.clear(), frontBoard.clear();
      sayAll(frontLine());
      joinWifi();
      return;
    }
  }
  std::string message;
  while (front->next(message))
    if (!message.empty()) onFront(message);
  bool on = onWifi();
  if (on && millis() - shoutAt > SHOUT_MS) {
    shoutAt = millis();
    std::string hello = helloLine();
    tellFront("N" + hello.substr(0, hello.size() - 1));
  }
  if (programHere) return;
  for (auto &c : callers)
    if (c.there && c.wired && ((!on && !ownWifi) || millis() - c.heardAt > CALLER_MS || (!c.proven && millis() - c.since > PROVE_MS))) drop(c);
}

/** A free place. When it is full, the one who has gone longest without proving the key makes room: strangers cannot keep LightUsher out. */
static Caller *roomFor() {
  Caller *room = nullptr;
  for (auto &c : callers)
    if (!c.there) room = &c;
  if (!room)
    for (auto &c : callers)
      if (!c.proven && (!room || (int32_t)(c.since - room->since) < 0)) room = &c;
  if (room) drop(*room);
  return room;
}

static void serviceWifi() {
  static bool wasOn;
  static uint32_t shoutAt, listenAt;
  static NetworkUDP udp;
  static web::Door door;
  if (hasFront || (network.empty() && !ownWifi)) return door.close();
  bool on = WiFi.isConnected();
  door.service(on || ownWifi, ownWifi ? pageCode : "");
  if (NetworkClient talker; door.next(talker)) {
    if (Caller *room = roomFor()) room->net = talker, room->web = true, welcome(*room);
    else talker.stop();
  }
  for (auto &c : callers) {
    if (!c.there || !c.web) continue;
    bool stays = web::hear(c.net, c.raw, [&](const std::string &line) { c.heardAt = millis(); if (c.there && line.size() <= (c.proven ? LINE_MOST : STRANGER_MOST)) onWifiLine(c, line); });
    if (c.there && (!stays || millis() - c.heardAt > CALLER_MS || (!c.proven && millis() - c.since > PROVE_MS))) drop(c);
  }
  if (on != wasOn) {
    wasOn = on, joinAt = millis(), joinTry = 0, looking = searching = false, sayAll(wifiLine());
    if (on) rememberPlace();
  }
  static bool asksTime;
  if (on && !asksTime) {
    asksTime = true;
    sntp_set_time_sync_notification_cb([](timeval *) { netClockAt = millis() | 1, clockKnown = true; });
    configTzTime(memory.getString("zone", "UTC0").c_str(), "pool.ntp.org");
  }
  if (!on) {
    for (auto &c : callers) if (!c.web || !ownWifi) drop(c);
    if (server) server.end();  // a new one for the new connection
    if (network.empty() || scanning) return;
    if (looking) return afterLook();
    bool busy = !jobs.empty() || pairUntil;
    if (busy && searching && placeChannel) searching = false, WiFi.disconnect();  // it can look again later
    if (!busy && millis() - joinAt > (joinTry ? REJOIN_MS : 2000)) WiFi.disconnect(), seekWifi();
    return;
  }
  if (!server) {  // begin() does not say when it fails
    if (listenAt && millis() - listenAt < 1000) return;
    listenAt = millis() | 1;
    server.end();  // begin() leaves its socket behind when it fails
    server.begin(), server.setNoDelay(true);
    if (!server) return;
  }
  if (millis() - shoutAt > SHOUT_MS) {
    shoutAt = millis();
    std::string hello = helloLine();
    if (udp.beginPacket(WiFi.broadcastIP(), WIFI_PORT)) udp.write((const uint8_t *)hello.data(), hello.size()), udp.endPacket();
  }
  if (NetworkClient visitor = server.accept()) {
    if (Caller *room = roomFor()) room->net = visitor, welcome(*room);
    else visitor.stop();
  }
  for (auto &c : callers) {
    if (!c.there || c.web) continue;
    // One line at a time: what follows UPDATE is the program, and belongs to takeProgram().
    char b;
    int n = 0;
    for (int most = 600; most && c.there && (n = recv(c.net.fd(), &b, 1, MSG_DONTWAIT)) == 1; most--) {
      c.heardAt = millis();
      if (b == '\r') continue;
      if (b != '\n') {
        if (c.line.size() < (c.proven ? LINE_MOST : STRANGER_MOST)) c.line += b;
        else c.tooLong = true;
        continue;
      }
      std::string line;
      std::swap(line, c.line);
      bool whole = !c.tooLong && !line.empty();
      c.tooLong = false;
      if (whole) onWifiLine(c, line);
    }
    if (!c.there) continue;
    bool gone = n == 0 || (n < 0 && errno != EAGAIN && errno != EWOULDBLOCK);
    if (gone || millis() - c.heardAt > CALLER_MS || (!c.proven && millis() - c.since > PROVE_MS)) drop(c);
  }
}

/** One light after another, so that every one is asked now and then without crowding the radio. */
static void askOne() {
  static uint32_t at;
  static size_t next;
  if (!Zigbee.connected() || (!isMain && mainThere())) return;
  Light l;
  {
    std::lock_guard<std::mutex> hold(listLock);
    if (list.empty() || millis() - at < ASK_MS / list.size()) return;
    l = list[next++ % list.size()];
  }
  at = millis();
  lightsFirst(300);
  askState(l);
}

void setup() {
  Serial.setTxTimeoutMs(5);
  Serial.setRxBufferSize(2 * LINE_MOST);  // it comes with 256, and what is longer than that lost its end (real board, 31 Dec 2026)
  Serial.begin(115200);
#ifdef FRONT_TX_PIN
  openWires();
  front = new Link(wires, esp_random());
#endif
  memory.begin("hub");
  name = memory.getString("name", "Hub").c_str();
  isMain = memory.getBool("main", true);
  network = memory.getString("network", "").c_str();
  password = memory.getString("password", "").c_str();
  readPlace();
  key = memory.getString("key", "").c_str();
  loadPage();
  loadList("lights", list);
  loadList("gone", gone);
  loadTimes();
  useZone(memory.getString("zone", "UTC0").c_str());
  // The chip's clock goes on through a restart, though not through a power cut. Right when it fits the last minute done, which is kept the same way:
  // without a Mac or the internet nobody else would tell the time, and no set time would come any more.
  int64_t since = int64_t(time(nullptr)) / 60 - doneMinute;
  if ((doneMinute ^ DONE_MARK) == doneCheck && since >= -60 && since <= 10) clockKnown = true;
#ifdef PAIR_BUTTON_PIN
  pinMode(PAIR_BUTTON_PIN, INPUT_PULLUP);
#endif
  startScreen();
  serviceScreen();

  if (isMain) {
    lights.setManufacturerAndModel("LightUsher", "Hub");
    lights.allowMultipleBinding(true);
    lights.onLightStateChangeWithSource(heard);
    Zigbee.addEndpoint(&lights);
  } else {
    mainAt = millis() | 1;  // after a power cut both start at once: the main one gets its time to speak first
    helper.setManufacturerAndModel("LightUsher", "Helper hub");
    Zigbee.addEndpoint(&helper);
  }
  if (memory.getBytesLength("as") == 8) {
    uint8_t as[8];
    memory.getBytes("as", as, 8);
    std::reverse(as, as + 8);
    esp_iface_mac_addr_set(as, ESP_MAC_IEEE802154);
  }
  jump = memory.getBool("jump", false);
  // Without Zigbee it still answers and takes updates.
  zigbeeRuns = Zigbee.begin(isMain ? ZIGBEE_COORDINATOR : ZIGBEE_ROUTER);
  if (zigbeeRuns) {
    ZigbeeStill still;
    // Some switches and plugs never ask for a key of their own, the plugs we tried among them. Such a one was sent away again 15 seconds after it
    // joined, while the hub went on showing it. It may stay, as on other makes of hub: what it says is still locked with the network's key.
    esp_zb_secur_link_key_exchange_required_set(false);
  }
  if (!isMain && zigbeeRuns) esp_zb_aps_data_indication_handler_register(arrived);
  if (!zigbeeRuns) notice = "No Zigbee";

  WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t info) { joinFailure = info.wifi_sta_disconnected.reason; },
               ARDUINO_EVENT_WIFI_STA_DISCONNECTED);
  WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t) { joinFailure = 0; }, ARDUINO_EVENT_WIFI_STA_GOT_IP);
  // The other board speaks five times a second until it is answered. With it, this one's Wi-Fi never starts, and the radio is not shared at all.
  // After a power cut it starts at the same moment, and faster.
  for (uint32_t from = millis(); front && !hasFront && millis() - from < 2500; delay(5)) serviceFront();
  if (!network.empty() && !hasFront) joinWifi();
}

void loop() {
  static uint32_t helloAt;
  // Every word on Wi-Fi takes the radio from the lights: there it says so less often.
  if (millis() - helloAt > HELLO_MS) helloAt = millis(), Serial.print(helloLine().c_str());
  for (auto &c : callers)
    if (c.proven && millis() - c.helloAt > (c.panel && !c.home ? PANEL_HELLO_MS : WIFI_HELLO_MS)) {
      c.helloAt = millis();
      sendTo(c, c.home && !isMain ? helloLine() + standbyLine() : helloLine());
    }
  if (pairUntil && (int32_t)(millis() - pairUntil) >= 0) pairUntil = 0;
  serviceUsb();
  serviceFront();
  serviceWifi();
  trustProgram(false);
  takeNew();
  tellNews();
  saveList();
  serviceStandIn();
  serviceJump();
  serviceCopy();
  serviceTimes();
  doJobs();
  askOne();
  serviceDeaf();
  servicePage();
  serviceButton();
  serviceScreen(), serviceStatusLight();
  delay(5);
}
