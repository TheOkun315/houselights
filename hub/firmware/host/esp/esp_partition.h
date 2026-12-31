#pragma once
#include "Arduino.h"
/** Zigbee's own memory is a file "zigbee" beside the program, and it is there once something was written. */
struct esp_partition_t { size_t size; };
enum { ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_DATA_FAT };
inline std::string zigbeeFile() {
  std::ifstream in("zigbee", std::ios::binary);
  std::string all((std::istreambuf_iterator<char>(in)), {});
  all.resize(16384, '\xFF');
  return all;
}
inline void keepZigbee(const std::string &all) { std::ofstream("zigbee", std::ios::binary) << all; }
inline const esp_partition_t *esp_partition_find_first(int, int, const char *) { static esp_partition_t one{16384}; return &one; }
inline int esp_partition_read(const esp_partition_t *, size_t at, void *to, size_t count) { return zigbeeFile().copy((char *)to, count, at), 0; }
inline int esp_partition_erase_range(const esp_partition_t *, size_t, size_t) { return keepZigbee(std::string(16384, '\xFF')), 0; }
inline int esp_partition_write(const esp_partition_t *, size_t at, const void *from, size_t count) {
  std::string all = zigbeeFile();
  all.replace(at, count, (const char *)from, count);
  return keepZigbee(all), 0;
}
