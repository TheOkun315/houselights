#pragma once
#include "Arduino.h"
/** No screen: the hub has to work without one. */
struct FakeWire {
  void begin(int, int, int) {}
  void setTimeOut(int) {}
  void beginTransmission(uint8_t) {}
  void write(uint8_t) {}
  void write(const uint8_t *, size_t) {}
  int endTransmission() { return 2; }
};
inline FakeWire Wire;
