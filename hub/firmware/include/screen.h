// What the hub's little screen shows: 128x64 dots, one bit each. Drawn here for the real one (SSD1306, I2C) and for the
// pictures in preview/. The top 16 lines are yellow on Sam's screens, the rest blue, so the name gets the top to itself.
#pragma once
#include <stdio.h>
#include <string.h>
#include "font.h"

namespace screen {
static const int W = 128, H = 64;
static uint8_t dots[W * H / 8];  // as the SSD1306 wants them: eight lines at a time, lowest bit on top

static void dot(int x, int y, bool on = true) {
  if (x < 0 || y < 0 || x >= W || y >= H) return;
  if (on) dots[x + y / 8 * W] |= 1 << (y % 8);
  else dots[x + y / 8 * W] &= ~(1 << (y % 8));
}

static int width(const char *text, int size) { return (int)strlen(text) * 6 * size - size; }

/** Letters the font does not have show as "?". Text that is too long is cut, never wrapped. */
static void write(int x, int y, const char *text, int size = 1, int limit = W) {
  for (; *text && x + 5 * size <= limit; text++, x += 6 * size) {
    char c = *text < ' ' || *text > '~' ? '?' : *text;
    for (int col = 0; col < 5; col++)
      for (int row = 0; row < 8; row++)
        if (FONT[(c - ' ') * 5 + col] >> row & 1)
          for (int i = 0; i < size * size; i++) dot(x + col * size + i % size, y + row * size + i / size);
  }
}

/** A filled dot: there. A ring: missing. */
static void lamp(int x, int y, bool on) {
  for (int dy = -3; dy <= 3; dy++)
    for (int dx = -3; dx <= 3; dx++) {
      int d = dx * dx + dy * dy;
      if (d <= 10 && (on || d > 4)) dot(x + dx, y + dy);
    }
}

struct State {
  const char *name;      // "Hallway"
  bool main;             // the hub that lets new switches in
  bool linked;           // in the building's Zigbee network
  int hubs;              // other hubs heard
  int lights;            // switches and bulbs it knows
  bool houselights;      // LightUsher has spoken in the last few seconds
  int pairing;           // seconds left to let a new switch in, 0 when closed
  const char *problem;   // shown instead of the lines below the name, or nullptr
};

static void line(int y, bool on, const char *text) {
  lamp(5, y + 3, on);
  write(14, y, text);
}

static void draw(const State &s) {
  memset(dots, 0, sizeof dots);
  char text[32];
  write(0, 0, s.name, width(s.name, 2) <= W ? 2 : 1);
  if (s.pairing > 0) {
    write(0, 20, "Hold the switch's");
    write(0, 30, "button to add it");
    snprintf(text, sizeof text, "%d s", s.pairing);
    write((W - width(text, 2)) / 2, 46, text, 2);
    return;
  }
  if (s.problem) return write(0, 28, s.problem);
  // A helper only passes messages on: it has no lights of its own and need not hear LightUsher.
  if (!s.main) {
    const char *what = s.linked ? "Repeater" : "Looking for hubs";
    int size = s.linked ? 2 : 1;
    return write((W - width(what, size)) / 2, 34, what, size);
  }
  if (!s.linked) snprintf(text, sizeof text, "Starting Zigbee");
  else if (s.hubs == 0) snprintf(text, sizeof text, "Zigbee is on");
  else snprintf(text, sizeof text, s.hubs == 1 ? "%d hub linked" : "%d hubs linked", s.hubs);
  line(20, s.linked, text);
  snprintf(text, sizeof text, s.lights == 1 ? "%d light" : "%d lights", s.lights);
  line(34, s.lights > 0, text);
  line(48, s.houselights, s.houselights ? "LightUsher" : "LightUsher closed");
}
}  // namespace screen
