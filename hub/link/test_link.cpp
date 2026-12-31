// The line between a hub's two boards, over a wire that loses, garbles and stalls. Run: c++ -std=c++17 -O1 -fsanitize=address,undefined hub/link/test_link.cpp -o t && ./t
#include "link.h"
#include <cassert>
#include <cstdio>
#include <memory>
#include <random>
static std::mt19937 rnd(7);
static bool chance(double p) { return std::uniform_real_distribution<>(0, 1)(rnd) < p; }
struct Wire {  // 46 bytes a millisecond, as 460800 baud
  std::deque<uint8_t> sending, arrived;
  double lose = 0, garble = 0;
  bool cut = false;
  void run() {
    for (int i = 0; i < 46 && !sending.empty(); i++) {
      uint8_t c = sending.front();
      sending.pop_front();
      if (cut || chance(lose) || arrived.size() >= 4096) continue;
      arrived.push_back(chance(garble) ? uint8_t(rnd()) : c);
    }
  }
};
struct End : Link::Port {
  Wire &to, &from;
  End(Wire &to, Wire &from) : to(to), from(from) {}
  int read() override { if (from.arrived.empty()) return -1; int c = from.arrived.front(); from.arrived.pop_front(); return c; }
  size_t room() override { return 4096 - to.sending.size(); }
  void write(const uint8_t *b, size_t n) override { assert(n <= room()); to.sending.insert(to.sending.end(), b, b + n); }
};
struct Two {
  Wire ab, ba;
  End pa{ab, ba}, pb{ba, ab};
  std::unique_ptr<Link> a = std::make_unique<Link>(pa, 11), b = std::make_unique<Link>(pb, 22);
  uint32_t now = 0, stallB = 0;
  void run(uint32_t ms) { for (; ms; ms--) { now++, ab.run(), ba.run(), a->service(now); if (now >= stallB) b->service(now); } }
};
static std::string message(int i) { std::string s = std::to_string(i) + "\x7E\x7D\n"; s += '\0'; while (s.size() < size_t(20 + i * 37 % 1400)) s += char(i + s.size()); return s; }
/** `count` messages each way under these conditions; every one arrives once and in order. Gives the milliseconds. */
static uint32_t exchange(Two &t, int count, uint32_t stallEvery = 0) {
  int toB = 0, toA = 0, atB = 0, atA = 0;
  uint32_t from = t.now, sessions = t.a->sessions();
  while (atB < count || atA < count) {
    while (toB < count && t.a->send(message(toB))) toB++;
    while (toA < count && t.b->send(message(toA + 5))) toA++;
    if (stallEvery && t.now % stallEvery == 0) t.stallB = t.now + 300;  // as when it erases its flash
    t.run(1);
    for (std::string m; t.b->next(m); atB++) assert(m == message(atB));
    for (std::string m; t.a->next(m); atA++) assert(m == message(atA + 5));
    assert(t.now - from < 600000);
  }
  assert(t.a->sessions() == sessions);
  return t.now - from;
}
int main() {
  { Two t; assert(!t.a->send("x")); t.run(50); assert(t.a->up() && t.b->up()); printf("clean: 600 messages each way in %u ms\n", exchange(t, 600)); }
  { Two t; t.ab.lose = t.ba.lose = 0.0002, t.ab.garble = t.ba.garble = 0.0002; t.run(2000); printf("losing and garbling: %u ms\n", exchange(t, 300)); }
  { Two t; t.run(50); printf("stalling: %u ms\n", exchange(t, 300, 700)); }
  { // One restarts in the middle: both notice, and nothing old arrives as something new.
    for (int i = 0; i < 200; i++) {
      Two t; t.run(50);
      for (int k = 0; k < 9; k++) t.a->send("old"), t.b->send("old");
      t.run(rnd() % 12);
      uint32_t before = t.a->sessions();
      t.b = std::make_unique<Link>(t.pb, uint16_t(100 + i));
      std::string m;
      t.run(60);
      while (t.a->next(m)) {}
      for (int k = 0; k < 400; k++) { t.run(1); while (t.b->next(m)) assert(m != "old"); }
      assert(t.a->up() && t.b->up() && t.a->sessions() == before + 1);
      assert(t.a->send("new")); t.run(20); assert(t.b->next(m) && m == "new");
    }
  }
  { // The wires are pulled, one way or both, and put back.
    for (int which = 1; which < 4; which++) {
      Two t; t.run(50);
      t.ab.cut = which & 1, t.ba.cut = which & 2;
      t.a->send("lost"); t.run(9000);
      assert(!t.a->up() || !t.b->up());
      t.ab.cut = t.ba.cut = false; t.run(5000);
      assert(t.a->up() && t.b->up()); exchange(t, 50);
    }
  }
  { // Only rubbish, and nobody there.
    Two t; t.ab.garble = 1; t.run(20000); assert(!t.b->up());
    std::string much(2000, 'x'); t.ab.garble = 0; t.run(3000); assert(t.a->up() && !t.a->send(much));
    int n = 0; while (t.a->send(std::string(1000, 'y'))) n++; assert(n == 16);
  }
  { // A receiver that does not collect holds the sender back, and loses nothing.
    Two t; t.run(50); int in = 0, out = 0;
    for (int k = 0; k < 20000; k++) { while (in < 60 && t.a->send(message(in))) in++; t.run(1); }
    for (std::string m; out < 60;) { while (t.b->next(m)) assert(m == message(out++)); while (in < 60 && t.a->send(message(in))) in++; t.run(1); }
  }
  puts("link: fine");
}
