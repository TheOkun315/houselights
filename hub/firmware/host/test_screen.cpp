// No picture of the hub's screen loses a dot as it moves about. c++ -std=c++17 -I../include test_screen.cpp && ./a.out
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

#include "screen.h"

static int lit() {
  int n = 0;
  for (uint8_t b : screen::dots) n += __builtin_popcount(b);
  return n;
}

int main() {
  std::vector<screen::State> all;
  // The longest name there is in both sizes, and the widest letters.
  for (const char *name : {"Hub", "WWWWWWWWWW", "WWWWWWWWWWWWWWWWWWWW", "gggggggggg"})
    for (bool is_main : {true, false})
      for (bool linked : {true, false}) {
        screen::State s{name, is_main, linked, 12, 250, linked, 0, nullptr};
        all.push_back(s);
        for (int home : {1, 2}) s.home = home, all.push_back(s);
        s.home = 0, s.fresh = true, all.push_back(s), s.fresh = false;
        s.pairing = 120, all.push_back(s), s.pairing = 0;
        s.problem = "Main hub only", all.push_back(s), s.problem = nullptr;
        for (int holding : {10, -1}) s.holding = holding, all.push_back(s);
        s.erase = 20, s.holding = 0, all.push_back(s), s.holding = 3, all.push_back(s), s.erase = s.holding = 0;
        s.code = "WWWWWWWW", s.at = "192.168.168.168", all.push_back(s), s.own = true, s.at = "LightUsher-WWWW", all.push_back(s);
      }
  for (auto &s : all) {
    screen::draw(s);
    int whole = lit();
    for (int place = 0; place < screen::PLACES; place++) {
      screen::draw(s), screen::drift(place);
      if (lit() != whole) return printf("%s loses %d dots at place %d\n", s.name, whole - lit(), place), 1;
    }
  }
  // Each place is another one, a dot from the last.
  screen::State s{"Hub", true, true, 0, 4, true, 0, nullptr};
  std::vector<std::string> seen;
  for (int place = 0; place < screen::PLACES; place++) {
    screen::draw(s), screen::drift(place);
    std::string now((char *)screen::dots, sizeof screen::dots);
    for (auto &other : seen)
      if (other == now) return puts("two places are the same"), 1;
    seen.push_back(now);
  }
  printf("%zu pictures, whole in all %d places\n", all.size(), screen::PLACES);
}
