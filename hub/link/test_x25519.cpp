// The numbers of RFC 7748, 5.2 and 6.1:  clang++ -std=c++20 -O1 -fsanitize=address,undefined hub/link/test_x25519.cpp -o /tmp/x && /tmp/x
#include <cassert>
#include <cstdio>
#include <string>
#include "x25519.h"

static std::string un(const char *hex) {
  std::string out;
  for (; *hex; hex += 2) out += (char)std::stoi(std::string(hex, 2), nullptr, 16);
  return out;
}
static std::string times(const std::string &k, const std::string *u = nullptr) {
  std::string out(32, 0);
  assert(x25519::times((uint8_t *)out.data(), (const uint8_t *)k.data(), u ? (const uint8_t *)u->data() : nullptr));
  return out;
}
int main() {
  std::string u = un("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c");
  assert(times(un("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4"), &u) == un("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552"));
  std::string a = un("77076d0a7318a57d3c16c17251b26645df4c2f92ebc0992ac177fba51db92c2a"), b = un("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
  std::string A = times(a), B = times(b);
  assert(B == un("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f"));
  assert(times(a, &B) == times(b, &A));
  std::string k = un("0900000000000000000000000000000000000000000000000000000000000000"), v = k;
  for (int i = 0; i < 1000; i++) { std::string r = times(k, &v); v = k, k = r; }
  assert(k == un("684cf59ba83309552800ef566f2f4d3c1c3887c49360e3875f2eb94d99532c51"));
  uint8_t zero[32] = {}, out[32];
  assert(!x25519::times(out, (const uint8_t *)a.data(), zero));
  puts("OK");
}
