#pragma once
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
enum { ESP_MAC_WIFI_STA, ESP_MAC_IEEE802154 };
inline uint8_t zigbeeMac[8] = {0xA1, 0xB2, 0xC3, 0xFF, 0xFE, 0xD4, 0xE5, 0xF6};  // the first letter first
inline int esp_iface_mac_addr_set(const uint8_t *mac, int) {
  printf("#address ");
  for (int i = 0; i < 8; i++) printf("%02X", mac[i]);
  puts(""), fflush(stdout);
  return memcpy(zigbeeMac, mac, 8), 0;
}
inline int esp_read_mac(uint8_t *mac, int) {
  memcpy(mac, "\xA1\xB2\xC3\xD4\xE5\xF6", 6);
  if (getenv("HUB_OTHER")) mac[5]++;  // a second board
  return 0; }
