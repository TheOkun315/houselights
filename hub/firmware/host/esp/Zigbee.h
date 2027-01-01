#pragma once
#include "Arduino.h"
#include "esp_mac.h"
#include "esp_partition.h"
#include <array>
#include <list>
typedef uint8_t esp_zb_ieee_addr_t[8];
enum { ESP_ZB_ZCL_ADDR_TYPE_IEEE, ESP_ZB_ZCL_ADDR_TYPE_SHORT, ZIGBEE_COORDINATOR = 0, ZIGBEE_ROUTER };
struct esp_zb_zcl_addr_t { int addr_type; union { uint16_t short_addr; esp_zb_ieee_addr_t ieee_addr; } u; };
/** The one plug has 1 for its short address. */
inline int esp_zb_ieee_address_by_short(uint16_t shortAddress, uint8_t *to) {
  static const uint8_t plug[] = {0xC4, 0xB3, 0xA2, 0x01, 0x00, 0x8D, 0x15, 0x00};
  return shortAddress == 1 ? memcpy(to, plug, 8), 0 : 1;
}
/** The stack's own lock. Taking it twice, or touching the library's list without it, is a mistake that ends the program here. */
#define portMAX_DELAY 0
inline bool zigbeeStill;
inline void esp_zb_lock_acquire(int) { if (zigbeeStill) abort(); zigbeeStill = true; }
inline void esp_zb_lock_release() { zigbeeStill = false; }
struct zb_device_params_t { esp_zb_ieee_addr_t ieee_addr; uint8_t endpoint; uint16_t short_addr; };
/** One plug joins as soon as pairing opens, and does as it is told. */
struct ZigbeeSwitch {
  std::list<zb_device_params_t *> bound;
  std::map<int, bool> state;
  void (*said)(bool, uint8_t, esp_zb_zcl_addr_t) = nullptr;
  ZigbeeSwitch(int) {}
  std::list<zb_device_params_t *> getBoundDevices() { if (!zigbeeStill) abort(); return bound; }
  void removeBoundDevice(zb_device_params_t *d) { if (!zigbeeStill) abort(); bound.remove(d); }
  void addBoundDevice(zb_device_params_t *d) { bound.push_back(d); }
  void setManufacturerAndModel(const char *, const char *) {}
  void allowMultipleBinding(bool) {}
  void onLightStateChangeWithSource(void (*f)(bool, uint8_t, esp_zb_zcl_addr_t)) { said = f; }
  // HUB_DEAF=<n>: the second light does nothing the first n times.
  int deaf = getenv("HUB_DEAF") ? atoi(getenv("HUB_DEAF")) : 0;
  void set(uint8_t e, bool on) {
    if (e != 2 || deaf-- <= 0) state[e] = on;
  }
  void getLightState(uint8_t e, uint8_t *a) {
    esp_zb_zcl_addr_t from{};
    memcpy(from.u.ieee_addr, a, 8);
    if (said && !(e == 2 && std::ifstream("unplugged"))) said(state[e], e, from);  // a file of that name: the second light is dead
  }
};
struct ZigbeeRangeExtender {
  ZigbeeRangeExtender(int) {}
  void setManufacturerAndModel(const char *, const char *) {}
};
/** A plain frame that arrives. */
struct esp_zb_apsde_data_ind_t {
  uint8_t status, dst_endpoint;
  uint16_t src_short_addr;
  uint8_t src_endpoint;
  uint16_t profile_id, cluster_id;
  uint32_t asdu_length;
  uint8_t *asdu;
};
struct FakeZigbee {
  // An extra hub speaks to the plug itself, and to the main hub at address 0. A file "silent": the main hub is not there.
  bool (*indication)(esp_zb_apsde_data_ind_t) = nullptr;
  bool plugOn = false;
  std::list<uint16_t> plain;  // clusters asked for
  ZigbeeSwitch *own = nullptr;
  bool keyNeeded = true;  // the plug has no key of its own to swap, as the real ones: a hub that insists on it sends it away again
  // HUB_LOST=<n>: so many orders never arrive.
  int lost = getenv("HUB_LOST") ? atoi(getenv("HUB_LOST")) : 0;
  std::list<std::pair<uint8_t, std::array<uint8_t, 8>>> asked;
  void deliver() {
    auto now = std::move(asked);
    asked.clear();
    if (std::ifstream("deaf")) return;  // it sends, but throws away whatever comes in, until it starts again
    for (auto &[endpoint, from] : now) own->getLightState(endpoint, from.data());
  }
  // The network counter: every look at it is a frame sent, and it is saved, a step ahead, as it passes a multiple of 1024.
  uint32_t counter = [] { uint32_t n; zigbeeFile().copy((char *)&n, 4, 1024); return n == UINT32_MAX ? 1024 : n; }();
  void count() {
    if (++counter % 1024) return;
    std::string all = zigbeeFile();
    uint32_t next = counter + 1024;
    all.replace(1024, 4, (const char *)&next, 4), keepZigbee(all);
  }
  bool connected() {
    if (own) deliver();
    auto now = std::move(plain);
    plain.clear();
    for (uint16_t cluster : now) {
      uint8_t answer[] = {0x18, 1, 0x01, 0, 0, 0, uint8_t(cluster ? 0x10 : 0x20), uint8_t(cluster ? plugOn : 8)};
      if (indication && !(cluster ? std::ifstream("unplugged") : std::ifstream("silent"))) indication({0, 1, uint16_t(cluster ? 1 : 0), 1, 0x0104, cluster, 8, answer});
    }
    static esp_zb_ieee_addr_t plug = {0xC4, 0xB3, 0xA2, 0x01, 0x00, 0x8D, 0x15, 0x00};
    // A file "wall" is a hand on the first light's switch: it goes on, and says so by itself.
    if (own && !::remove("wall")) own->state[1] = true, own->getLightState(1, plug);
    return !getenv("HUB_NO_ZIGBEE");
  }
  void openNetwork(int) {
    if (keyNeeded || !own) return;
    join(), readTable();
    if (getenv("HUB_KEEP") && !getenv("HUB_NO_TABLE")) if (std::string all = zigbeeFile(); all[0] != 'T') all[0] = 'T', keepZigbee(all);
  }
  /** A file "ghost": something in the stack's table that is no light, and joins no more. The library reads the table at the start, and when something joins. */
  static zb_device_params_t *ghost() { static zb_device_params_t g = {{1, 1, 1, 1, 1, 1, 1, 0}, 1, 0xFFFF}; return &g; }
  void readTable() { if (std::ifstream("ghost")) own->bound.remove(ghost()), own->bound.push_back(ghost()); }
  void closeNetwork() {}
  void factoryReset(bool) { ::remove("zigbee"), ESP.restart(); }
  void addEndpoint(ZigbeeSwitch *s) { own = s; }
  void addEndpoint(ZigbeeRangeExtender *) {}
  /** HUB_KEEP=1: a double switch, and the stack's own table brings back after a restart whatever once joined, as the real one does. */
  void join() {
    static zb_device_params_t plugs[2] = {{{0xC4, 0xB3, 0xA2, 0x01, 0x00, 0x8D, 0x15, 0x00}, 1, 1}, {{0xC4, 0xB3, 0xA2, 0x01, 0x00, 0x8D, 0x15, 0x00}, 2, 1}};
    for (int i = 0; i < (getenv("HUB_KEEP") ? 2 : 1); i++) {
      own->bound.remove(&plugs[i]);
      own->bound.push_back(&plugs[i]);
    }
  }
  /** HUB_NO_ZIGBEE=1: it does not start, and its lock does not exist. */
  bool begin(int) {
    // As the real one: its list is what the stack's table holds, and empty when that holds nothing.
    if (!getenv("HUB_STAYS_DEAF")) ::remove("deaf");
    if (!own) return true;  // a helper
    own->bound.clear();
    if (zigbeeFile()[0] == 'T') join();
    readTable();
    return !(zigbeeStill = getenv("HUB_NO_ZIGBEE"));
  }
};
inline FakeZigbee Zigbee;
inline uint32_t esp_zb_nwk_get_frame_counter() { if (!zigbeeStill) abort(); return Zigbee.count(), Zigbee.counter; }
inline int esp_zb_nwk_set_frame_counter(uint32_t to) { if (!zigbeeStill) abort(); return Zigbee.counter = to, 0; }
inline int esp_zb_get_pan_id() { return 0xF00D; }
inline int esp_zb_get_current_channel() { return 24; }
inline int esp_zb_get_short_address() { return 0; }
inline int esp_zb_secur_primary_network_key_get(uint8_t *key) { return memset(key, 7, 16), 0; }
typedef int esp_zb_nwk_info_iterator_t;
enum { ESP_ZB_NWK_INFO_ITERATOR_INIT = 0 };
struct esp_zb_nwk_neighbor_info_t { esp_zb_ieee_addr_t ieee_addr; uint16_t short_addr; int8_t rssi; uint8_t age; };
inline int esp_zb_nwk_get_next_neighbor(esp_zb_nwk_info_iterator_t *at, esp_zb_nwk_neighbor_info_t *n) {
  if (!zigbeeStill || (*at)++) return 1;
  *n = {{0xC4, 0xB3, 0xA2, 0x01, 0x00, 0x8D, 0x15, 0x00}, 1, -40, 0};
  return 0;
}
inline void esp_zb_get_long_address(uint8_t *to) { for (int i = 0; i < 8; i++) to[i] = zigbeeMac[7 - i]; }
enum esp_zb_zdp_status_t { ESP_ZB_ZDP_STATUS_SUCCESS };
enum { ESP_ZB_ZDO_BIND_DST_ADDR_MODE_64_BIT_EXTENDED = 3 };
struct esp_zb_zdo_bind_req_param_t {
  esp_zb_ieee_addr_t src_address; uint8_t src_endp; uint16_t cluster_id; uint8_t dst_addr_mode;
  union { uint16_t addr_short; esp_zb_ieee_addr_t addr_long; } dst_address_u;
  uint8_t dst_endp; uint16_t req_dst_addr;
};
inline void esp_zb_zdo_device_unbind_req(esp_zb_zdo_bind_req_param_t *r, void (*said)(esp_zb_zdp_status_t, void *), void *with) {
  if (!zigbeeStill) abort();
  if (!memcmp(r->dst_address_u.addr_long, FakeZigbee::ghost()->ieee_addr, 8) && r->dst_endp == 1 && r->cluster_id == 6) ::remove("ghost");
  said(ESP_ZB_ZDP_STATUS_SUCCESS, with);
}

// Speaking to one light by its address, with the lock held.
enum { ESP_ZB_APS_ADDR_MODE_16_ENDP_PRESENT = 2, ESP_ZB_ZCL_CLUSTER_ID_BASIC = 0, ESP_ZB_ZCL_ATTR_BASIC_ZCL_VERSION_ID = 0 };
enum { ESP_ZB_APS_ADDR_MODE_64_ENDP_PRESENT = 3, ESP_ZB_ZCL_CMD_ON_OFF_OFF_ID = 0, ESP_ZB_ZCL_CMD_ON_OFF_ON_ID, ESP_ZB_ZCL_ATTR_ON_OFF_ON_OFF_ID = 0,
       ESP_ZB_ZCL_CLUSTER_ID_ON_OFF = 6 };
struct esp_zb_zcl_basic_cmd_t { union { uint16_t addr_short; esp_zb_ieee_addr_t addr_long; } dst_addr_u; uint8_t dst_endpoint, src_endpoint; };
struct esp_zb_zcl_read_attr_cmd_t { esp_zb_zcl_basic_cmd_t zcl_basic_cmd; int address_mode; uint16_t clusterID; uint8_t attr_number; uint16_t *attr_field; };
inline void esp_zb_zcl_read_attr_cmd_req(esp_zb_zcl_read_attr_cmd_t *c) {
  if (!zigbeeStill) abort();
  Zigbee.asked.push_back({c->zcl_basic_cmd.dst_endpoint, {}});
  memcpy(Zigbee.asked.back().second.data(), c->zcl_basic_cmd.dst_addr_u.addr_long, 8);
}
enum { ESP_ZB_AF_HA_PROFILE_ID = 0x0104 };
struct esp_zb_apsde_data_req_t {
  uint8_t dst_addr_mode;
  union { uint16_t addr_short; esp_zb_ieee_addr_t addr_long; } dst_addr;
  uint8_t dst_endpoint; uint16_t profile_id, cluster_id; uint8_t src_endpoint; uint32_t asdu_length; uint8_t *asdu; uint8_t tx_options, radius;
};
inline int esp_zb_aps_data_request(esp_zb_apsde_data_req_t *c) {
  if (!Zigbee.own && zigbeeStill && c->asdu_length == 5 && c->asdu[0] == 0x10 && !c->asdu[2]) return Zigbee.plain.push_back(c->cluster_id), ESP_OK;
  // With a receipt asked for, the stack would repeat it seconds later, after what was sent meanwhile.
  if (!zigbeeStill || c->tx_options || c->profile_id != 0x0104 || c->cluster_id != 6 || c->asdu_length != 3 || c->asdu[0] != 0x11 || c->asdu[2] > 1) abort();
  if (Zigbee.lost-- <= 0) Zigbee.own ? Zigbee.own->set(c->dst_endpoint, c->asdu[2]) : void(Zigbee.plugOn = c->asdu[2]);
  return ESP_OK;
}
inline void esp_zb_aps_data_indication_handler_register(bool (*f)(esp_zb_apsde_data_ind_t)) { Zigbee.indication = f; }
inline void esp_zb_secur_link_key_exchange_required_set(bool on) { Zigbee.keyNeeded = on; }
