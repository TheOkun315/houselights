#pragma once
#include "Arduino.h"
#include <list>
typedef uint8_t esp_zb_ieee_addr_t[8];
enum { ESP_ZB_ZCL_ADDR_TYPE_IEEE, ESP_OK = 0, ZIGBEE_COORDINATOR = 0, ZIGBEE_ROUTER };
struct esp_zb_zcl_addr_t { int addr_type; union { uint16_t short_addr; esp_zb_ieee_addr_t ieee_addr; } u; };
inline int esp_zb_ieee_address_by_short(uint16_t, uint8_t *) { return 1; }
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
  void lightOn(uint8_t e, uint8_t *) { set(e, true); }
  void lightOff(uint8_t e, uint8_t *) { set(e, false); }
  void getLightState(uint8_t e, uint8_t *a) {
    esp_zb_zcl_addr_t from{};
    memcpy(from.u.ieee_addr, a, 8);
    if (said && !(e == 2 && std::ifstream("unplugged"))) said(state[e], e, from);  // a file of that name: the second light is dead
  }
};
struct FakeZigbee {
  ZigbeeSwitch *own = nullptr;
  bool connected() {
    // A file "wall" is a hand on the first light's switch: it goes on, and says so by itself.
    if (own && !::remove("wall")) own->state[1] = true, own->getLightState(1, own->bound.front()->ieee_addr);
    return !getenv("HUB_NO_ZIGBEE");
  }
  void openNetwork(int) {
    join();
    if (getenv("HUB_KEEP")) std::ofstream("table") << "bound";
  }
  void closeNetwork() {}
  void factoryReset(bool) { ESP.restart(); }
  void addEndpoint(ZigbeeSwitch *s) { own = s; }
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
    if (std::ifstream("table")) join();
    return !(zigbeeStill = getenv("HUB_NO_ZIGBEE"));
  }
};
inline FakeZigbee Zigbee;
