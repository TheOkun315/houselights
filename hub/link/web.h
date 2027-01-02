// The door for a browser: port 80, on whichever board of a hub does the Wi-Fi. It hands out one page (hub/page) and nothing else; what the page then says
// goes over a WebSocket as the same lines that LightUsher says on port 7703, and the hub decides what it may do (main.cpp, "The hub's own page").
// Used by hub/firmware and hub/front alike, and tried with both by hub/firmware/host/test_hub.py.
//
// While the hub has no Wi-Fi yet it opens a network of its own, with the code on its screen as the password. There every name leads to the page, so a phone
// shows it by itself, and whoever got onto that network has typed the code already: /code tells it to them, and only to them.
#pragma once
#include <Arduino.h>
#include <WiFi.h>
#include <lwip/sockets.h>
#include <mbedtls/sha1.h>
#include <string>

#include "page.h"

namespace web {
#ifndef WEB_PORT  // another one where the program is tried on a Mac
#define WEB_PORT 80
#define WEB_NAME_PORT 53
#endif
static const uint16_t PORT = WEB_PORT, NAME_PORT = WEB_NAME_PORT;
static const uint32_t ASK_WITHIN_MS = 5000, TAKE_WITHIN_MS = 15000;
static const size_t REQUEST_MOST = 2048, FRAME_MOST = 1500;

static std::string base64(const uint8_t *d, size_t n) {
  static const char *L = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out;
  for (size_t i = 0; i < n; i += 3) {
    uint32_t v = d[i] << 16 | (i + 1 < n ? d[i + 1] << 8 : 0) | (i + 2 < n ? d[i + 2] : 0);
    out += {L[v >> 18], L[v >> 12 & 63], i + 1 < n ? L[v >> 6 & 63] : '=', i + 2 < n ? L[v & 63] : '='};
  }
  return out;
}

/** What stands behind this name in a request, or nothing. */
static std::string header(const std::string &request, const char *name) {
  for (size_t at = request.find("\r\n"); at != std::string::npos && at + 2 < request.size(); at = request.find("\r\n", at + 2)) {
    size_t from = at + 2, end = request.find("\r\n", from), n = strlen(name);
    if (end == std::string::npos || strncasecmp(request.c_str() + from, name, n) || request[from + n] != ':') continue;
    from = request.find_first_not_of(' ', from + n + 1);
    return from < end ? request.substr(from, end - from) : "";
  }
  return "";
}

/** One message to a browser. Text only, and never more than FRAME_MOST. */
static std::string frame(const std::string &text, int kind = 1) {
  std::string out = {char(0x80 | kind)};
  if (text.size() < 126) out += char(text.size());
  else out += {126, char(text.size() >> 8), char(text.size())};
  return out + text;
}

/** Takes one whole message out of what has come from a browser: its kind, 0 for not there yet, -1 for nothing we can read. */
static int unframe(std::string &raw, std::string &text) {
  if (raw.size() < 2) return 0;
  uint8_t first = raw[0], second = raw[1];
  size_t size = second & 127, at = 2;
  if (!(first & 0x80) || first & 0x70 || !(second & 0x80) || size == 127) return -1;  // in pieces, or not hidden as browsers do
  if (size == 126) {
    if (raw.size() < 4) return 0;
    size = uint8_t(raw[2]) << 8 | uint8_t(raw[3]), at = 4;
  }
  if (size > FRAME_MOST) return -1;
  if (raw.size() < at + 4 + size) return 0;
  text.clear();
  for (size_t i = 0; i < size; i++) text += raw[at + 4 + i] ^ raw[at + i % 4];
  raw.erase(0, at + 4 + size);
  return first & 15;
}

/** The answer to a question for an address, on our own network: always ours. Empty for anything else. */
static std::string nameAnswer(const uint8_t *ask, size_t n, const uint8_t own[4]) {
  if (n < 17 || n > 300 || ask[2] & 0x80 || ask[4] || ask[5] != 1) return "";
  size_t end = 12;
  while (end < n && ask[end]) end += ask[end] + 1;
  end += 5;
  if (end > n) return "";
  bool address = !ask[end - 4] && ask[end - 3] == 1;
  std::string out((const char *)ask, end);
  out[2] = char(0x84), out[3] = 0, out[6] = 0, out[7] = address, out[8] = out[9] = out[10] = out[11] = 0;
  if (address) out += std::string("\xC0\x0C\0\1\0\1\0\0\0\x0A\0\4", 12) + std::string((const char *)own, 4);
  return out;
}

/** Hands on what has come from a browser since the last time. False when it has gone, or says what no browser would. */
template <class Say> static bool hear(NetworkClient &net, std::string &raw, Say say) {
  char part[512];
  int got = recv(net.fd(), part, sizeof part, MSG_DONTWAIT);
  bool lost = got == 0 || (got < 0 && errno != EAGAIN && errno != EWOULDBLOCK);
  if (got > 0) raw.append(part, got);
  std::string text;
  for (int kind; (kind = unframe(raw, text));) {
    if (kind < 0 || kind == 8) return false;
    if (kind == 1 && !text.empty()) say(text);
    if (kind == 9) {
      std::string pong = frame(text, 10);
      if (send(net.fd(), pong.data(), pong.size(), MSG_DONTWAIT) != (ssize_t)pong.size()) return false;
    }
  }
  return !lost;
}

struct Visitor {
  NetworkClient net;
  bool there = false;
  uint32_t since = 0;
  std::string asked, head;
  const uint8_t *body = nullptr;
  size_t size = 0, sent = 0;
};

class Door {
 public:
  /** Call often; never waits. `code`: the password of our own network while that is open, else nothing. */
  void service(bool open, const std::string &code) {
    names(open && !code.empty());
    if (!open) return close();
    if (!server) {
      if (listenAt && millis() - listenAt < 1000) return;
      listenAt = millis() | 1;
      server.end(), server.begin(), server.setNoDelay(true);
      if (!server) return;
    }
    Visitor *room = nullptr;
    for (auto &v : visitors) {
      if (v.there) serve(v, code);
      if (!v.there) room = &v;
    }
    if (room)
      if (NetworkClient net = server.accept()) *room = Visitor(), room->net = net, room->there = true, room->since = millis();
  }
  /** Somebody whose page wants to talk from now on. */
  bool next(NetworkClient &net) {
    if (!waiting) return false;
    net = talker, waiting = false;
    return true;
  }
  void close() {
    for (auto &v : visitors) if (v.there) v.net.stop(), v.there = false;
    if (waiting) talker.stop(), waiting = false;
    if (server) server.end();
    names(false);
  }

 private:
  NetworkServer server{PORT};
  Visitor visitors[4];
  NetworkClient talker;
  bool waiting = false;
  uint32_t listenAt = 0;
  int nameSocket = -1;

  static void gone(Visitor &v) { v.net.stop(), v.there = false, v.asked.clear(), v.head.clear(); }

  /** From our own network: both ends of the line are on it. */
  static bool isOurs(int fd) {
    sockaddr_in a = {}, b = {};
    socklen_t n = sizeof a, m = sizeof b;
    if (getsockname(fd, (sockaddr *)&a, &n) || getpeername(fd, (sockaddr *)&b, &m)) return false;
    uint32_t own = inet_addr(WiFi.softAPIP().toString().c_str());
    return a.sin_addr.s_addr == own && (b.sin_addr.s_addr & htonl(0xFFFFFF00)) == (own & htonl(0xFFFFFF00));
  }

  void reply(Visitor &v, const char *status, const char *kind, const std::string &more, const uint8_t *body = nullptr, size_t size = 0) {
    v.head = std::string("HTTP/1.1 ") + status + "\r\nContent-Type: " + kind + "\r\nContent-Length: " + std::to_string(size ? size : 0) +
             "\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nConnection: close\r\n" + more + "\r\n";
    v.body = body, v.size = size, v.sent = 0;
  }

  void serve(Visitor &v, const std::string &code) {
    if (v.head.empty()) {
      char part[512];
      int got = recv(v.net.fd(), part, sizeof part, MSG_DONTWAIT);
      if (got > 0) v.asked.append(part, got);
      bool lost = got == 0 || (got < 0 && errno != EAGAIN && errno != EWOULDBLOCK);
      if (v.asked.find("\r\n\r\n") == std::string::npos) {
        if (lost || v.asked.size() > REQUEST_MOST || millis() - v.since > ASK_WITHIN_MS) gone(v);
        return;
      }
      answer(v, code);
      if (!v.there) return;
    }
    // The head and the page as one row of bytes, as far as the line takes them now.
    while (v.sent < v.head.size() + v.size) {
      bool head = v.sent < v.head.size();
      const void *from = head ? (const void *)(v.head.data() + v.sent) : v.body + (v.sent - v.head.size());
      int n = send(v.net.fd(), from, std::min<size_t>(1400, head ? v.head.size() - v.sent : v.head.size() + v.size - v.sent), MSG_DONTWAIT);
      if (n > 0) { v.sent += n; continue; }
      if (errno != EAGAIN && errno != EWOULDBLOCK) return gone(v);
      if (millis() - v.since > TAKE_WITHIN_MS) gone(v);
      return;
    }
    gone(v);
  }

  void answer(Visitor &v, const std::string &code) {
    std::string path = v.asked.substr(0, v.asked.find("\r\n"));
    if (path.compare(0, 4, "GET ")) return reply(v, "405 Method Not Allowed", "text/plain", "");
    path = path.substr(4, path.find(' ', 4) - 4);
    std::string secret = header(v.asked, "Sec-WebSocket-Key");
    if (path == "/talk" && !secret.empty()) {
      if (waiting) return gone(v);
      uint8_t sum[20];
      std::string both = secret + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
      mbedtls_sha1((const uint8_t *)both.data(), both.size(), sum);
      std::string yes = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " + base64(sum, sizeof sum) + "\r\n\r\n";
      if (send(v.net.fd(), yes.data(), yes.size(), MSG_DONTWAIT) != (ssize_t)yes.size()) return gone(v);
      talker = v.net, waiting = true;
      v.net = NetworkClient(), v.there = false, v.asked.clear();
      return;
    }
    if (path == "/code") {
      if (code.empty() || !isOurs(v.net.fd())) return reply(v, "204 No Content", "text/plain", "");
      told = code;
      return reply(v, "200 OK", "text/plain", "", (const uint8_t *)told.data(), told.size());
    }
    // On our own network a phone asks for other places, to see whether the internet is there: this leads it here, and it shows the page.
    std::string host = header(v.asked, "Host"), own = WiFi.softAPIP().toString().c_str();
    if (!code.empty() && isOurs(v.net.fd()) && host.compare(0, own.size(), own))
      return reply(v, "302 Found", "text/plain", "Location: http://" + own + "/\r\n");
    if (path != "/" && path.compare(0, 2, "/?")) return reply(v, "404 Not Found", "text/plain", "");
    // Nothing but this page itself may run in it, and it may only talk to this hub.
    reply(v, "200 OK", "text/html; charset=utf-8",
          "Content-Encoding: gzip\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; "
          "connect-src 'self' ws:; img-src data:\r\n",
          PAGE, sizeof PAGE);
  }
  std::string told;

  void names(bool open) {
    if (!open) {
      if (nameSocket >= 0) ::close(nameSocket), nameSocket = -1;
      return;
    }
    if (nameSocket < 0) {
      nameSocket = socket(AF_INET, SOCK_DGRAM, 0);
      sockaddr_in a = {};
      a.sin_family = AF_INET, a.sin_port = htons(NAME_PORT), a.sin_addr.s_addr = inet_addr(WiFi.softAPIP().toString().c_str());
      if (nameSocket >= 0 && bind(nameSocket, (sockaddr *)&a, sizeof a)) ::close(nameSocket), nameSocket = -1;
      if (nameSocket < 0) return;
    }
    uint8_t ask[300];
    sockaddr_in from = {};
    socklen_t size = sizeof from;
    for (int most = 4; most--;) {
      int n = recvfrom(nameSocket, ask, sizeof ask, MSG_DONTWAIT, (sockaddr *)&from, &size);
      if (n <= 0) return;
      uint32_t own = inet_addr(WiFi.softAPIP().toString().c_str());
      std::string out = nameAnswer(ask, n, (const uint8_t *)&own);
      if (!out.empty()) sendto(nameSocket, out.data(), out.size(), MSG_DONTWAIT, (sockaddr *)&from, size);
    }
  }
};
}  // namespace web
