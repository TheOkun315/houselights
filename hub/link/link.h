// The line between the two boards of a hub: messages of any bytes, each delivered once and in order, or the whole session starts again.
// Both boards use this file. Tried by hub/link/test_link.cpp over a line that loses, garbles and stalls.
//
// A frame: kind, session (2), number, next number expected from the other side, message, CRC-16 (2); bytes 7E and 7D are written as 7D and the
// byte XOR 20, and 7E ends it. Kinds: H hello (own start number and the one last heard from the other side), D a message, A only the numbers.
//
// Each side takes a new start number whenever it starts or has lost the other. The two together are the session, so nothing from before a
// restart is ever taken for something new, and both sides know that everything they had agreed on is gone (`sessions()` goes up).
#pragma once
#include <cstddef>
#include <cstdint>
#include <deque>
#include <string>

class Link {
 public:
  struct Port {
    virtual int read() = 0;  // -1: nothing there
    virtual size_t room() = 0;
    virtual void write(const uint8_t *bytes, size_t count) = 0;
    virtual ~Port() = default;
  };

  static const size_t MOST = 1500, QUEUE_MOST = 16384;
  static const uint32_t GONE_MS = 4000;

  Link(Port &port, uint16_t start) : port(port), own(start ? start : 1) {}

  /** False when it cannot go: nobody there, too long, or too much is waiting already. */
  bool send(const std::string &message) {
    if (!linked || message.size() > MOST || waitingBytes + message.size() > QUEUE_MOST) return false;
    out.push_back(message), waitingBytes += message.size();
    return true;
  }
  bool next(std::string &message) {
    if (in.empty()) return false;
    message = std::move(in.front());
    in.pop_front(), inBytes -= message.size();
    return true;
  }
  bool up() const { return linked; }
  /** How often the two have begun anew: compare to see that everything agreed on is gone. */
  uint32_t sessions() const { return begun; }
  size_t waiting() const { return waitingBytes; }

  /** Call often; never waits. */
  void service(uint32_t now) {
    for (int c, most = 8192; most && (c = port.read()) >= 0; most--) take(uint8_t(c), now);
    if ((linked || other) && now - heardAt > GONE_MS) {
      if (++own == 0) own = 1;
      other = 0;
      clear();
    }
    if (!helloAt || now - helloAt > (linked ? 1000u : 200u)) hello(now);
    if (linked) {
      if (flying && now - progressAt > 40 + flyingBytes / 20) flying = 0, flyingBytes = 0, progressAt = now;  // all of them once more
      while (flying < out.size() && flying < WINDOW && port.room() > 2 * out[flying].size() + 20) {
        if (!flying) progressAt = now;
        flyingBytes += out[flying].size() + 9;
        frame('D', uint8_t(base + flying), out[flying]);
        flying++, ackDue = false;
      }
      if (ackDue && port.room() > 20) frame('A', 0, ""), ackDue = false;
    }
  }

 private:
  static const size_t WINDOW = 6;
  Port &port;
  uint16_t own, other = 0;
  bool linked = false, escaped = false, tooLong = false, ackDue = false, hurried = false;
  uint32_t heardAt = 0, helloAt = 0, progressAt = 0, begun = 0;
  std::deque<std::string> out, in;
  size_t waitingBytes = 0, inBytes = 0, flying = 0, flyingBytes = 0;
  uint8_t base = 0, expected = 0;
  std::string part;

  uint16_t session() const { return own ^ other; }
  void clear() {
    linked = ackDue = hurried = false;
    out.clear(), in.clear();
    waitingBytes = inBytes = flying = flyingBytes = 0;
    base = expected = 0;
  }
  static uint16_t crc(const std::string &s, size_t count) {
    uint16_t v = 0xFFFF;
    for (size_t i = 0; i < count; i++) {
      v ^= uint16_t(uint8_t(s[i])) << 8;
      for (int b = 0; b < 8; b++) v = v & 0x8000 ? (v << 1) ^ 0x1021 : v << 1;
    }
    return v;
  }
  void frame(char kind, uint8_t number, const std::string &message, bool plain = false) {
    uint16_t s = plain ? 0 : session();
    std::string raw{kind, char(s), char(s >> 8), char(number), char(expected)};
    raw += message;
    uint16_t sum = crc(raw, raw.size());
    raw += char(sum), raw += char(sum >> 8);
    std::string out;
    out.reserve(raw.size() + 16);
    for (char c : raw)
      if (c == 0x7E || c == 0x7D) out += 0x7D, out += char(c ^ 0x20);
      else out += c;
    out += 0x7E;
    port.write(reinterpret_cast<const uint8_t *>(out.data()), out.size());
  }
  void hello(uint32_t now) {
    if (port.room() < 40) return;
    helloAt = now ? now : 1;
    frame('H', 0, std::string{char(own), char(own >> 8), char(other), char(other >> 8)}, true);
  }
  void take(uint8_t c, uint32_t now) {
    if (c != 0x7E) {
      if (c == 0x7D) return void(escaped = true);
      if (part.size() < MOST + 7) part += char(escaped ? c ^ 0x20 : c);
      else tooLong = true;
      escaped = false;
      return;
    }
    bool whole = !tooLong && !escaped && part.size() >= 7 && crc(part, part.size() - 2) == uint16_t(uint8_t(part[part.size() - 2]) | uint8_t(part.back()) << 8);
    tooLong = escaped = false;
    if (whole) part.resize(part.size() - 2), got(part, now);
    part.clear();
  }
  static uint16_t two(const std::string &s, size_t at) { return uint16_t(uint8_t(s[at]) | uint8_t(s[at + 1]) << 8); }
  void begin() { linked = true, begun++; }
  void got(const std::string &f, uint32_t now) {
    if (f[0] == 'H') {
      if (f.size() != 9) return;
      uint16_t theirs = two(f, 5), mine = two(f, 7);
      heardAt = now;
      if (theirs != other) clear(), other = theirs, hello(now);
      else if (mine != own && linked) clear(), hello(now);  // it has lost this side
      if (mine == own && !linked) begin();
      return;
    }
    if (!other || two(f, 1) != session()) return;
    heardAt = now;
    if (!linked) begin();  // only somebody who knows both start numbers can say this one
    size_t arrived = uint8_t(uint8_t(f[4]) - base);
    if (arrived && arrived <= out.size() && arrived <= WINDOW) {
      for (size_t i = 0; i < arrived; i++) waitingBytes -= out.front().size(), out.pop_front();
      hurried = false, base += arrived, flying -= arrived < flying ? arrived : flying, flyingBytes = 0, progressAt = now;
      for (size_t i = 0; i < flying; i++) flyingBytes += out[i].size() + 9;
    }
    if (f[0] == 'A' && !arrived && flying && !hurried) hurried = true, flying = 0, flyingBytes = 0;  // something came there, but not what was due
    if (f[0] != 'D') return;
    ackDue = true;
    if (uint8_t(f[3]) != expected || inBytes + f.size() > QUEUE_MOST + MOST) return;  // it comes again
    expected++, in.push_back(f.substr(5)), inBytes += in.back().size();
  }
};
