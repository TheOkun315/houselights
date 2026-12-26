#pragma once
#include "Arduino.h"
/** HUB_NEW=1 in the environment: this program has just arrived and is on trial. */
typedef int esp_partition_t;
typedef int esp_ota_img_states_t;
enum { ESP_OTA_IMG_VALID, ESP_OTA_IMG_PENDING_VERIFY };
inline const esp_partition_t *esp_ota_get_running_partition() { return nullptr; }
inline int esp_ota_get_state_partition(const esp_partition_t *, esp_ota_img_states_t *s) { *s = getenv("HUB_NEW") ? ESP_OTA_IMG_PENDING_VERIFY : ESP_OTA_IMG_VALID; return 0; }
inline void esp_ota_mark_app_valid_cancel_rollback() { Serial.println("#kept the new program"); }
inline void esp_ota_mark_app_invalid_rollback_and_reboot() { Serial.println("#back to the old program"), exit(8); }
