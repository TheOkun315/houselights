// Draws the hub's screen on the Mac: `c++ -std=c++17 -I../include main.cpp -o out/preview && out/preview`
#include <stdint.h>
#include "screen.h"
static void save(const char *file, const screen::State &s) {
  screen::draw(s);
  const int Z = 4;
  FILE *f = fopen(file, "wb");
  fprintf(f, "P6 %d %d 255\n", screen::W * Z, screen::H * Z);
  for (int y = 0; y < screen::H * Z; y++)
    for (int x = 0; x < screen::W * Z; x++) {
      bool on = screen::dots[x / Z + y / Z / 8 * screen::W] >> (y / Z % 8) & 1;
      const uint8_t yellow[] = {255, 214, 40}, blue[] = {70, 200, 255}, off[] = {8, 10, 14};
      fwrite(on ? (y / Z < 16 ? yellow : blue) : off, 1, 3, f);
    }
  fclose(f);
}
int main() {
  save("out/1-all-well.ppm", {"Booth hub", true, true, 2, 9, true, 0, nullptr});
  save("out/2-houselights-closed.ppm", {"Hallway", false, true, 2, 9, false, 0, nullptr});
  save("out/3-adding-a-switch.ppm", {"Booth hub", true, true, 0, 0, true, 147, nullptr});
  save("out/4-alone.ppm", {"Nursery wing hub", false, false, 0, 0, false, 0, nullptr});
}
