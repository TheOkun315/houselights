#pragma once
#include <string.h>
enum { ESP_MAC_WIFI_STA };
inline int esp_read_mac(uint8_t *mac, int) { return memcpy(mac, "\xA1\xB2\xC3\xD4\xE5\xF6", 6), 0; }
