"""Tries the real hub program (run.sh) from outside: what it lets in, what it refuses, and how it takes a new program.

    python3 hub/firmware/host/test_hub.py        (about half a minute; LightUsher may stay open: its port is not used)
"""
import calendar, gzip, hashlib, hmac, math, os, socket, subprocess, sys, tempfile, time, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PORT = int(os.environ.setdefault("HUB_PORT", "7713"))
WEB = int(os.environ.setdefault("WEB_PORT", "7790"))
HUB = os.path.join(HERE, f"../.pio/host/hub{PORT}")
KEY = "00112233445566778899aabbccddeeff"
ALL = []


def proof(text, key=KEY):
    return hmac.new(key.encode(), text.encode(), hashlib.sha256).hexdigest()


def sun(north, east, near, rise):
    """Sunrise or sunset about that UTC day, by NOAA's equations (https://gml.noaa.gov/grad/solcalc/calcdetails.html)."""
    day = near // 86400
    moment = day * 86400 + 43200 - east * 240
    for _ in range(3):
        c = (moment / 86400 + 2440587.5 - 2451545) / 36525
        mean = (280.46646 + c * (36000.76983 + c * 0.0003032)) % 360
        anomaly = math.radians(357.52911 + c * (35999.05029 - 0.0001537 * c))
        round_ = 0.016708634 - c * 0.000042037
        centre = math.sin(anomaly) * (1.914602 - c * 0.004817) + math.sin(2 * anomaly) * 0.019993 + math.sin(3 * anomaly) * 0.000289
        node = math.radians(125.04 - 1934.136 * c)
        along = math.radians(mean + centre - 0.00569 - 0.00478 * math.sin(node))
        lean = math.radians(23.439291 - 0.0130042 * c + 0.00256 * math.cos(node))
        tilt = math.asin(math.sin(lean) * math.sin(along))
        y, m = math.tan(lean / 2) ** 2, math.radians(mean)
        late = 4 * math.degrees(y * math.sin(2 * m) - 2 * round_ * math.sin(anomaly) + 4 * round_ * y * math.sin(anomaly) * math.cos(2 * m)
                                - y * y / 2 * math.sin(4 * m) - 1.25 * round_ ** 2 * math.sin(2 * anomaly))
        half = math.degrees(math.acos(math.cos(math.radians(90.833)) / (math.cos(math.radians(north)) * math.cos(tilt)) - math.tan(math.radians(north)) * math.tan(tilt)))
        moment = day * 86400 + (720 - 4 * (east + (half if rise else -half)) - late) * 60
    return moment


class Lines:
    def __init__(self, read):
        self.read, self.rest = read, b""

    def until(self, start, seconds=4):
        end = time.time() + seconds
        while time.time() < end:
            while b"\n" in self.rest:
                line, self.rest = self.rest.split(b"\n", 1)
                if line.decode().startswith(start):
                    return line.decode()
            more = self.read()
            if more is None:
                return None
            self.rest += more
        return None


class Caller(Lines):
    def __init__(self, key=KEY, prove=True):
        self.net = socket.create_connection(("127.0.0.1", PORT), 3)
        self.net.settimeout(0.05)
        ALL.append(self.net)
        super().__init__(self.receive)
        self.hello = self.until("HELLO:")
        self.challenge = self.until("CHALLENGE:")[10:]
        if prove:
            self.say(f"KEY:{proof('hub:' + self.challenge + ':127.0.0.1', key)}:{'ab' * 16}")

    def receive(self):
        try:
            return self.net.recv(4096) or None
        except TimeoutError:
            return b""
        except OSError:
            return None

    def say(self, line):
        self.net.sendall(line.encode() + b"\n")


def curve(k, u=9):
    """X25519, RFC 7748."""
    p = 2 ** 255 - 19
    k = int.from_bytes(k, "little") & ~7 & (1 << 255) - 1 | 1 << 254
    a, b, c, d = 1, u, 0, 1
    for t in range(254, -1, -1):
        if k >> t & 1:
            a, b, c, d = b, a, d, c
        e, f, g, h = a + c, a - c, b + d, b - d
        ee, ff, i, j = e * e % p, f * f % p, h * e % p, g * f % p
        w = ee - ff
        b, d, a, c = (i + j) ** 2 % p, u * (i - j) ** 2 % p, ee * ff % p, w * (ee + 121665 * w) % p
        if k >> t & 1:
            a, b, c, d = b, a, d, c
    return (a * pow(c, p - 2, p) % p).to_bytes(32, "little")


class Browser(Lines):
    """A browser with the hub's own page open: a WebSocket, and after the code everything under seal."""

    def __init__(self, code=None):
        self.net = socket.create_connection(("127.0.0.1", WEB), 3)
        self.net.settimeout(0.05)
        ALL.append(self.net)
        self.net.sendall(b"GET /talk HTTP/1.1\r\nHost: hub\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n")
        self.raw, self.session, self.sent, self.got = b"", None, 0, 0
        while b"\r\n\r\n" not in self.raw:
            self.raw += self.net.recv(1000)
        head, self.raw = self.raw.split(b"\r\n\r\n", 1)
        assert b"s3pPLMBiTxaQ9kYGzzhZRbK+xOo=" in head, head  # the example of the standard
        super().__init__(self.receive)
        self.challenge = self.until("CHALLENGE:")[10:]
        if code:
            k = self.mac(code.encode(), self.challenge.encode())
            for _ in range(1000):
                k = self.mac(code.encode(), k)
            mine = os.urandom(32)
            self.send(f"PAGE:{curve(mine).hex()}")
            door = self.until("DOOR:", 2)
            self.answer = None
            if door:
                halves = f"{curve(mine).hex()}:{door[5:]}".encode()
                self.send(f"OPEN:{self.mac(k, b'page:' + halves).hex()}")
                self.answer = self.until("OK:page:", 2)
            if self.answer:
                assert self.answer[8:] == self.mac(k, b"house:" + halves).hex()
                shared = curve(mine, int.from_bytes(bytes.fromhex(door[5:]), "little") & (1 << 255) - 1)
                self.session = self.mac(k, b"session:" + shared.hex().encode())
                early, self.rest = self.rest, b""  # what it said in the same breath is under seal already
                self.rest = self.open(early)

    @staticmethod
    def mac(key, text):
        return hmac.new(key, text, hashlib.sha256).digest()

    def hide(self, to, number, text):
        out = b""
        for i in range(0, len(text), 32):
            out += bytes(a ^ b for a, b in zip(text[i:i + 32], self.mac(self.session, f"{to}:{number}:{i // 32}".encode())))
        return out

    def seal(self, to, number, hidden):
        return self.mac(self.session, f"seal:{to}:{number}:{hidden}".encode()).hex()[:32]

    def receive(self):
        try:
            more = self.net.recv(4096)
            if not more:
                return None
            self.raw += more
        except TimeoutError:
            pass
        except OSError:
            return None
        out = b""
        while len(self.raw) > 1:
            size, at = self.raw[1], 2
            if size == 126:
                size, at = int.from_bytes(self.raw[2:4], "big"), 4
            if len(self.raw) < at + size:
                break
            text, self.raw = self.raw[at:at + size], self.raw[at + size:]
            if self.session is None:
                out += text
                continue
            out += self.open(text)
        return out

    def open(self, text):
        out = b""
        for line in text.splitlines():  # the tests' lines fit in one message
            _, hidden, seal = line.decode().split(":")
            assert seal == self.seal("h", self.got, hidden)
            out += self.hide("h", self.got, bytes.fromhex(hidden))
            self.got += 1
        return out

    def send(self, text):
        text, mask = text.encode(), os.urandom(4)
        size = bytes([0x80 | len(text)]) if len(text) < 126 else bytes([0xFE]) + len(text).to_bytes(2, "big")
        self.net.sendall(b"\x81" + size + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(text)))

    def say(self, line):
        hidden = self.hide("p", self.sent, line.encode()).hex()
        self.send(f"SEAL:{hidden}:{self.seal('p', self.sent, hidden)}")
        self.sent += 1


def get(path, **more):
    with socket.create_connection(("127.0.0.1", WEB), 3) as net:
        net.settimeout(3)
        net.sendall(f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n".encode())
        all = b""
        while more := net.recv(4096):
            all += more
    head, body = all.split(b"\r\n\r\n", 1)
    return head.decode(), body


class TheHub(unittest.TestCase):
    program = HUB
    PATIENCE = 10

    def start(self, folder=None, **env):
        self.folder = folder or tempfile.mkdtemp()
        self.hub = subprocess.Popen([self.program], stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=self.folder, env={**os.environ, **env})
        os.set_blocking(self.hub.stdout.fileno(), False)
        self.usb = Lines(lambda: self.hub.stdout.read() or (time.sleep(0.02) or b""))
        self.addCleanup(self.stop)

    def stop(self):
        while ALL:
            ALL.pop().close()
        self.hub.kill(), self.hub.wait(), self.hub.stdin.close(), self.hub.stdout.close()

    def type(self, line):
        self.hub.stdin.write(line.encode() + b"\n"), self.hub.stdin.flush()

    def on_wifi(self, **env):
        self.start(**env)
        self.type(f"NET:Church\tlong enough\t{KEY}")
        self.assertEqual(self.usb.until("OK:wifi"), "OK:wifi")
        time.sleep(0.2)

    def test_the_screens_picture_moves_without_loss(self):
        here = os.path.dirname(os.path.abspath(__file__))
        program = here + "/../.pio/host/test_screen"
        subprocess.run(["c++", "-std=c++17", "-I", here + "/../include", here + "/test_screen.cpp", "-o", program], check=True)
        self.assertIn("whole in all 9 places", subprocess.run([program], check=True, capture_output=True, text=True).stdout)

    def test_usb_sets_up_wifi_and_says_how_it_went(self):
        self.start()
        self.type("HELLO")
        self.assertEqual(self.usb.until("WIFI:"), "WIFI:xiao\toff\t\t\t")
        with self.assertRaises(OSError):
            socket.create_connection(("127.0.0.1", PORT), 1)
        for network, password, state in (("Elsewhere", "long enough", "no-network"), ("Church", "wrong", "wrong-password")):
            self.type(f"NET:{network}\t{password}\t{KEY}\nHELLO")
            self.assertEqual(self.usb.until("WIFI:"), f"WIFI:xiao\t{state}\t\t\t{network}")
        self.type("NET:Church\tlong enough\tnot a key")
        self.assertTrue(self.usb.until("ERR:network"))
        self.type(f"NET:Church\tlong enough\t{KEY}\nHELLO")
        self.assertEqual(self.usb.until("WIFI:"), "WIFI:xiao\ton\t127.0.0.1\t-58\tChurch")

    def test_nobody_gets_in_without_the_key(self):
        self.on_wifi()
        self.type("PAIR:60")
        light = self.usb.until("LIGHT:").rsplit(":", 1)[0][6:]
        for caller in (Caller(key="f" * 32), Caller(prove=False)):
            try:
                caller.say(f"SET:{light}:on")
            except OSError:
                pass  # hung up already
            self.assertEqual(caller.until("ERR:"), "ERR:wrong key")
            self.assertIsNone(caller.until("LIGHT", 1), "closed, and told nothing")
        # A proof made for one connection is no good on the next.
        first, second = Caller(prove=False), Caller(prove=False)
        self.assertNotEqual(first.challenge, second.challenge)
        second.say(f"KEY:{proof('hub:' + first.challenge + ':127.0.0.1')}:{'ab' * 16}")
        self.assertEqual(second.until("ERR:"), "ERR:wrong key")
        # A room's panel switches lights and does nothing else.
        panel = Caller(prove=False)
        panel.say(f"KEY:{proof('room:' + panel.challenge + ':127.0.0.1')}:{'ab' * 16}")
        self.assertTrue(panel.until("OK:key:"))
        for line in ("MAIN:0", "PAIR:60", "FORGET:00158D0001A2B3C4", "TIMES:x:0", "CLOCK:1800000000:UTC0", "SKIP:0", "NAME:x", "NET:a\tb\tc", "UPDATE:1:x:y"):
            panel.say(line)
            self.assertEqual(panel.until("ERR:"), "ERR:only for LightUsher", line)
        panel.say("LIGHTS")
        self.assertTrue(panel.until("LIGHTS:"))
        # Nor is a proof any good that was made for somebody at another address, who passes on this hub's question.
        first.say(f"KEY:{proof('hub:' + first.challenge + ':127.0.0.2')}:{'ab' * 16}")
        self.assertEqual(first.until("ERR:"), "ERR:wrong key")
        # Silent ones are let go, so they cannot keep others out.
        crowd = [Caller(prove=False) for _ in range(9)]
        inside = Caller()
        self.assertTrue(inside.until("OK:key:"), "a full house of strangers makes room")
        crowd += [Caller(prove=False) for _ in range(9)]
        inside.say("LIGHTS")
        self.assertTrue(inside.until("LIGHTS:"), "and they cannot push out who has the key")
        time.sleep(5.5)
        self.assertIsNone(crowd[-1].until("nothing", 1))

    def test_lights_over_wifi(self):
        self.on_wifi()
        one, two = Caller(), Caller()
        for caller in (one, two):
            self.assertEqual(caller.until("OK:key:"), "OK:key:" + proof("house:" + "ab" * 16), "the hub proves it too")
        one.say("NET:Other\tpassword\t" + KEY)
        self.assertEqual(one.until("ERR:"), "ERR:only over USB")
        one.say("x" * 5000)  # too long: left out, and the next line counts again
        one.say("PAIR:60")
        self.assertEqual(one.until("OK:pairing"), "OK:pairing 60")
        light = two.until("LIGHT:")[6:].rsplit(":", 1)[0]
        two.say(f"SET:{light}:on")
        for caller in (one, two, self.usb):
            self.assertEqual(caller.until(f"LIGHT:{light}:on"), f"LIGHT:{light}:on", "everybody hears it")
        one.say("NAME:Front hall\nLIGHTS")
        self.assertEqual(one.until("LIGHTS:"), "LIGHTS:1")
        self.assertTrue(two.until("HELLO:").endswith(":main:Front hall"))
        # Forgotten means gone, until it is added again.
        one.say(f"FORGET:{light}")
        self.assertEqual(one.until("OK:forgotten"), "OK:forgotten")
        self.assertIsNone(one.until("LIGHT:", 1.5))
        one.say("LIGHTS")
        self.assertEqual(one.until("LIGHTS:"), "LIGHTS:0")
        one.say("PAIR:60")
        self.assertTrue(one.until(f"LIGHT:{light}"))

    def lights(self):
        self.type("LIGHTS")
        found = []
        while (line := self.usb.until("LIGHT")) and not line.startswith("LIGHTS:"):
            found.append(line[6:].rsplit(":", 1)[0])
        return sorted(set(found))

    def test_a_forgotten_light_stays_forgotten(self):
        self.start(HUB_KEEP="1")
        self.type("PAIR:60")
        address = self.usb.until("LIGHT:")[6:22]
        time.sleep(0.6)
        self.assertEqual(self.lights(), [address + ":1", address + ":2"])
        self.type("MAIN:0")
        self.assertTrue(self.usb.until("ERR:").startswith("ERR:it has lights"))
        self.type("PAIR:0")
        self.type(f"FORGET:{address}:1")  # half of a double switch
        time.sleep(1)
        self.assertEqual(self.lights(), [address + ":2"])
        self.stop()
        self.start(self.folder, HUB_KEEP="1")  # Zigbee's own table brings both back
        time.sleep(1)
        self.assertEqual(self.lights(), [address + ":2"])
        self.type(f"FORGET:{address}")
        time.sleep(1)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        time.sleep(1)
        self.assertEqual(self.lights(), [])
        self.type("PAIR:60")  # added again
        time.sleep(1)
        self.assertEqual(self.lights(), [address + ":1", address + ":2"])
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        time.sleep(1)
        self.assertEqual(self.lights(), [address + ":1", address + ":2"])

    def test_saved_light_works_though_zigbee_kept_no_table(self):
        """The first real plug, 29 Dec 2026: after a restart nothing was sent to it any more."""
        self.start(HUB_KEEP="1", HUB_NO_TABLE="1")
        self.type("PAIR:60")
        light = self.usb.until("LIGHT:")[6:24]
        time.sleep(1)
        self.stop()
        self.start(self.folder, HUB_KEEP="1", HUB_NO_TABLE="1")
        self.usb.until("HELLO:")
        self.type(f"SET:{light}:on")
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on"))

    def test_saved_place_of_the_network(self):
        """Searching every channel keeps the radio from the lights: a hub that knows where its network was goes straight there."""
        def tries():
            with open(os.path.join(self.folder, "tries")) as kept:
                return kept.read().split()

        self.on_wifi(HUB_KEEP="1")
        time.sleep(0.3)
        self.assertEqual(tries(), ["search"])
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        time.sleep(0.5)
        self.assertEqual(tries(), ["search", "look", "join"])
        self.stop()
        self.start(self.folder, HUB_KEEP="1", HUB_MOVED="1")  # not there any more: no search after search
        time.sleep(1)
        self.type("HELLO")
        self.assertEqual(self.usb.until("WIFI:").split("\t")[1], "no-network")
        time.sleep(2)
        self.assertEqual(tries(), ["search", "look", "join", "look"])
        time.sleep(29)  # then everywhere, once
        self.assertEqual(tries(), ["search", "look", "join", "look", "search"])

    def test_saved_order_that_got_lost_is_sent_again(self):
        self.start(HUB_LOST="3")
        self.type("PAIR:60")
        light = self.usb.until("LIGHT:")[6:24]
        self.type("PAIR:0")
        time.sleep(1)
        self.type(f"SET:{light}:on")
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on", 3))
        time.sleep(1)
        with open(os.path.join(self.folder, "turns")) as kept:  # the radio is the lights' while something is on its way, and Wi-Fi's again after it
            self.assertEqual(kept.read().split()[-2:], ["321", "432"])
        for state in ("off", "on", "off"):  # quicker than one a light answers in: the last one counts
            self.type(f"SET:{light}:{state}")
        time.sleep(1)
        self.type("LIGHTS")
        self.assertTrue(self.usb.until("LIGHTS:"))
        self.type("LIGHTS")
        self.assertEqual(self.usb.until("LIGHT:"), f"LIGHT:{light}:off")

    def test_without_zigbee_it_still_answers(self):
        self.on_wifi(HUB_NO_ZIGBEE="1")
        caller = Caller()
        self.assertTrue(caller.until("OK:key:"))
        caller.say("PAIR:60\nFORGET:00158D0001A2B3C4\nHELLO")
        self.assertEqual(caller.until("ERR:"), "ERR:no Zigbee network")
        self.assertTrue(caller.until("WIFI:"))
        # Another network and back: it listens again.
        self.type(f"NET:Elsewhere\tlong enough\t{KEY}")
        self.assertEqual(self.usb.until("OK:wifi"), "OK:wifi")
        time.sleep(0.2)
        with self.assertRaises(OSError):
            socket.create_connection(("127.0.0.1", PORT), 1)
        self.type(f"NET:Church\tlong enough\t{KEY}")
        time.sleep(1.5)
        self.assertTrue(Caller().until("OK:key:"))

    def clock(self, text, zone="UTC0"):
        """Tells the hub it is this moment, in its own zone."""
        at = calendar.timegm(time.strptime(text, "%Y-%m-%d %H:%M:%S"))
        self.type(f"CLOCK:{at}:{zone}")
        self.assertEqual(self.usb.until("OK:clock"), "OK:clock")
        return at

    def times(self):
        self.type("HELLO")
        return self.usb.until("TIMES:").split(":")[1:]

    def test_set_times_without_any_mac(self):
        self.start(HUB_KEEP="1")
        self.type("PAIR:60")
        address = self.usb.until("LIGHT:")[6:22]
        time.sleep(0.6)
        self.assertEqual(self.times(), ["-", "0", "0", "0", "0", "0", "0"])
        for wrong in ("AT:2200:7:off:*", "TIMES:x:99", "TIMES:x:1\nAT:2460:7:off:*", "TIMES:x:1\nAT:2200:8:off:*", "TIMES:x:1\nAT:2200:7:off:zz",
                      "TIMES:x:1\nAT:2200:7:maybe:*", "CLOCK:5:UTC0", "CLOCK:1800000000:"):
            self.type(wrong)
            self.assertTrue(self.usb.until("ERR:"), wrong)
        # 27 December 2026 is day 7. Everything on at ten, then one off again: the later line counts.
        self.type(f"TIMES:abc:3\nAT:2200:7:on:*\nAT:2200:67:off:{address}:1\nAT:0600:1:off:*")
        self.assertEqual(self.usb.until("OK:times"), "OK:times")
        self.assertEqual(self.times()[:3], ["abc", "0", "0"], "it does not know the time yet, so it does nothing")
        self.stop()
        self.start(self.folder, HUB_KEEP="1", HUB_DEAF="6")  # kept over a power cut
        time.sleep(0.5)
        now = self.clock("2026-12-28 04:59:57", "MST7")  # 21:59:57 on Sunday there
        self.assertEqual(self.times(), ["abc", "1", str(now + 3), "0", "0", "0", "0"])
        self.assertEqual(self.usb.until(f"LIGHT:{address}:1:off", 6), f"LIGHT:{address}:1:off")
        time.sleep(1)
        self.assertEqual(self.times(), ["abc", "1", str(now + 3 + 8 * 3600), "0", str(now + 3), "2", "0"])
        open(os.path.join(self.folder, "wall"), "w").close()  # a hand on the switch, after the light had done it: left alone
        self.assertTrue(self.usb.until(f"LIGHT:{address}:1:on"))
        # The second light missed it: it is asked again.
        self.assertEqual(self.usb.until(f"LIGHT:{address}:2:on", 14), f"LIGHT:{address}:2:on")
        self.type("LIGHTS")
        self.assertEqual(self.usb.until(f"LIGHT:{address}:1"), f"LIGHT:{address}:1:on")
        # Set back half an hour: not a second time.
        self.clock("2026-12-28 04:59:58", "MST7")
        self.assertIsNone(self.usb.until(f"LIGHT:{address}:1:off", 4))
        # Skipped once, and remembered.
        now = self.clock("2027-01-04 04:59:50", "MST7")
        self.type(f"SKIP:{now + 10}")
        self.assertTrue(self.usb.until("OK:skip"))
        self.assertEqual(self.times()[2:4], [str(now + 10)] * 2)
        self.clock("2027-01-04 04:59:58", "MST7")
        self.assertIsNone(self.usb.until(f"LIGHT:{address}:1:off", 4))
        self.assertEqual(self.times()[2], str(now + 10 + 8 * 3600))
        # None at all, and that is kept too.
        self.type("TIMES:-:0")
        self.assertTrue(self.usb.until("OK:times"))
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.assertEqual(self.times()[0], "-")

    def test_set_times_count_a_dead_light_as_missed(self):
        self.start(HUB_KEEP="1")
        self.type("PAIR:60")
        address = self.usb.until("LIGHT:")[6:22]
        for light in "12":
            self.type(f"SET:{address}:{light}:on")
            self.assertTrue(self.usb.until(f"LIGHT:{address}:{light}:on"))
        # It said on, and has no power now: that old word is not an answer.
        open(os.path.join(self.folder, "unplugged"), "w").close()
        self.type("TIMES:abc:1\nAT:2200:7:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        now = self.clock("2026-12-27 21:59:59")
        time.sleep(22.5)
        self.assertEqual(self.times()[4:], [str(now + 1), "2", "1"])
        self.type("LIGHTS")
        self.assertEqual(self.usb.until(f"LIGHT:{address}:2"), f"LIGHT:{address}:2:?")

    def test_set_times_keep_to_the_clock_on_the_wall(self):
        self.start()
        self.type("TIMES:abc:2\nAT:0230:7:on:*\nAT:0900:7:on:*\n")
        self.assertTrue(self.usb.until("OK:times"))
        zone = "MST7MDT,M3.2.0,M11.1.0"
        at = lambda text: str(calendar.timegm(time.strptime(text, "%Y-%m-%d %H:%M")))
        self.clock("2027-03-13 18:00:00", zone)
        self.assertEqual(self.times()[2], at("2027-03-14 15:00"), "half past two does not come that night, and nine is an hour earlier")
        self.clock("2027-03-21 07:00:00", zone)
        self.assertEqual(self.times()[2], at("2027-03-21 08:30"))
        # In autumn half past one comes twice: only the first counts.
        self.type("TIMES:abd:1\nAT:0130:7:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        self.clock("2027-11-07 06:00:00", zone)
        self.assertEqual(self.times()[2], at("2027-11-07 07:30"))
        self.clock("2027-11-07 08:29:58", zone)
        time.sleep(3)
        self.assertEqual(self.times()[2:5], [at("2027-11-14 08:30"), "0", "0"], "it did not run")

    def test_set_times_by_the_sun(self):
        self.start(HUB_KEEP="1")
        for wrong in ("TIMES:x:1:9100:0", "TIMES:x:1:10", "TIMES:x:1:10:20:30", "TIMES:x:1:3345:-11207\nAT:set-121:7:on:*",
                      "TIMES:x:1:3345:-11207\nAT:set+x:7:on:*"):
            self.type(wrong)
            self.assertTrue(self.usb.until("ERR:"), wrong)
        every = "1234567"
        at = lambda text: calendar.timegm(time.strptime(text, "%Y-%m-%d %H:%M"))
        # Another way to work it out (NOAA's), all over the world and the year.
        places = [(3345, -11207, "MST7"), (5151, -13, "GMT0BST,M3.5.0/1,M10.5.0"), (-3387, 15121, "AEST-10AEDT,M10.1.0,M4.1.0/3"),
                  (-1383, -17177, "<+13>-13"), (6484, -14772, "AKST9AKDT,M3.2.0,M11.1.0"), (0, 17900, "<+12>-12")]
        for north, east, zone in places:
            for rise in (True, False):
                self.type(f"TIMES:abc:1:{north}:{east}\nAT:{'rise' if rise else 'set'}+0:{every}:on:*")
                self.assertTrue(self.usb.until("OK:times"))
                for day in ("2026-12-26", "2027-03-14", "2027-06-21", "2028-02-29"):
                    now = self.clock(day + " 00:30:00", zone)
                    said = self.times()
                    self.assertEqual(said[0], "abc")
                    near = [sun(north / 100, east / 100, now + d * 86400, rise) for d in (-1, 0, 1, 2)]
                    right = min(m for m in near if m > now - 180)
                    if abs(right - now) < 180: continue  # just about now: either one is right
                    self.assertLess(abs(int(said[2]) - right), 180, (north, east, day, rise))
        # Two hours after sunset in Fairbanks is after midnight, and still belongs to Monday.
        self.type("TIMES:abc:1:6484:-14772\nAT:set+120:1:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        zone = "AKST9AKDT,M3.2.0,M11.1.0"
        now = self.clock("2027-06-14 20:00:00", zone)
        due = int(self.times()[2])
        self.assertTrue(at("2027-06-15 09:30") < due < at("2027-06-15 11:30"), due)
        self.restart()  # kept over a power cut, with the place
        self.type(f"CLOCK:{due - 2}:{zone}")
        self.assertTrue(self.usb.until("OK:clock"))
        self.assertEqual(self.times()[2], str(due))
        time.sleep(3.2)
        self.assertEqual(self.times()[4], str(due), "it ran")
        # No place, or no sunset that day: it does not come.
        self.type("TIMES:abc:1\nAT:set+0:1:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        self.assertEqual(self.times()[2], "0")
        self.type(f"TIMES:abc:1:7800:1500\nAT:set+0:{every}:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        self.clock("2027-06-14 12:00:00")
        self.assertEqual(self.times()[2], "0")

    def restart(self):
        self.stop()
        self.start(self.folder, HUB_KEEP="1")

    def test_a_set_time_that_passes_during_a_restart_is_made_up_for(self):
        for cut in (False, True):
            self.on_wifi(HUB_KEEP="1")
            self.type("PAIR:60")
            light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
            time.sleep(0.6)
            self.type("TIMES:abc:1\nAT:2200:7:on:*")
            self.assertTrue(self.usb.until("OK:times"))
            self.clock("2026-12-27 21:59:30")
            time.sleep(0.2)
            if not cut:
                caller = Caller()
                self.assertTrue(caller.until("OK:key:"))
                self.update(caller, b"x" * 100)
                self.assertEqual(self.hub.wait(4), 7)
            self.restart()
            self.clock("2026-12-27 22:00:20")
            self.assertEqual(bool(self.usb.until(f"LIGHT:{light}:on", 3)), not cut, "after a power cut it is not")
            self.stop()

    def test_new_set_times_are_not_for_a_minute_that_is_over(self):
        self.on_wifi(HUB_KEEP="1")
        self.type("PAIR:60")
        light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
        time.sleep(0.6)
        self.type("TIMES:abc:1\nAT:0300:7:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        now = self.clock("2026-12-27 21:59:50")
        time.sleep(0.2)
        # In one breath, so that the hub sees the new minute and the new times at once, as after a restart.
        self.type(f"CLOCK:{now + 130}:UTC0\nTIMES:def:2\nAT:2200:7:on:*\nAT:2203:7:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        self.assertIsNone(self.usb.until(f"LIGHT:{light}:on", 3))
        self.type(f"CLOCK:{now + 188}:UTC0")  # and the next one is
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on", 5))

    def test_what_is_forgotten_leaves_zigbees_table_too(self):
        """A hub that was once the main one stood in that table, and came back as a light whenever something joined (31 Dec 2026)."""
        self.start(HUB_KEEP="1")
        ghost, file = "0001010101010101", os.path.join(self.folder, "ghost")
        open(file, "w").close()
        self.type("PAIR:60")
        time.sleep(1)
        self.assertIn(ghost + ":1", self.lights())
        self.type(f"FORGET:{ghost}")
        self.assertTrue(self.usb.until("OK:forgotten"))
        self.assertFalse(os.path.exists(file))
        self.type("PAIR:60")
        time.sleep(1)
        self.assertNotIn(ghost + ":1", self.lights())
        # One that an earlier program only struck off its list goes at the next start.
        self.stop()
        open(file, "w").close()
        self.start(self.folder, HUB_KEEP="1")
        time.sleep(1)
        self.assertFalse(os.path.exists(file))

    def press(self, seconds=0.2):
        button = os.path.join(self.folder, "button")
        open(button, "w").close()
        time.sleep(seconds)
        os.remove(button)
        time.sleep(0.15)

    def code(self):
        """What the screen shows is also said over USB."""
        return self.usb.until("CODE:")[5:]

    def test_page_sets_the_hub_up_without_lightusher(self):
        self.start(HUB_KEEP="1")
        time.sleep(0.5)
        with self.assertRaises(OSError):
            get("/")
        self.press()
        head, body = get("/")
        self.assertIn("200 OK", head)
        self.assertIn(b"LightUsher hub", gzip.decompress(body))
        code = self.code()
        self.assertRegex(code, "^[A-HJKMNP-Z2-9]{8}$")
        self.assertEqual(get("/code")[1].decode(), code, "on its own network it tells who is there, for that took the code already")
        self.assertIn("404", get("/other")[0])
        page = Browser(code)
        page.say("HELLO")
        self.assertEqual(page.until("APPS:"), "APPS:0:0:0:0")
        self.assertRegex(page.until("HELLO:"), ":main:Hub$")
        page.say("SCAN")
        self.assertEqual([page.until("SEEN:") for _ in range(4)], ["SEEN:Church\t-50\t1", "SEEN:Elsewhere\t-65\t1", "SEEN:Café\t-80\t0", "SEEN:"])
        page.say("WIFI:Church\twrong one")
        self.assertTrue(page.until("OK:wifi"))
        time.sleep(0.5)
        page.say("HELLO")
        self.assertTrue(page.until("WIFI:xiao\twrong-password"))
        page.say("WIFI:Church\tlong enough")
        self.assertEqual(page.until("WIFI:xiao\ton", 6), "WIFI:xiao\ton\t127.0.0.1\t-58\tChurch")
        time.sleep(2)
        # LightUsher's key is not this hub's, and nobody else gets in either.
        self.assertEqual(Caller().until("ERR:"), "ERR:wrong key")
        self.assertEqual(Caller(key="").until("ERR:"), "ERR:wrong key")
        # Home Assistant gets a key of its own.
        page.say("HOUSE")
        self.assertEqual(page.until("ERR:"), "ERR:Home Assistant is off")
        page.say("APP:home:on")
        self.assertEqual(page.until("APPS:"), "APPS:0:0:1:0")
        page.say("HOUSE")
        _, house, chip, address = page.until("HOUSE:").split(":")
        self.assertTrue(len(house) == 64 and len(chip) == 12 and address == "127.0.0.1")
        home = Caller(prove=False)
        home.say(f"KEY:{proof('ha:' + home.challenge + ':127.0.0.1', house)}:{'ab' * 16}")
        self.assertEqual(home.until("OK:key:"), "OK:key:" + proof("house:" + "ab" * 16, house))
        # A light, by the page alone, with a name.
        page.say("PAIR:60")
        light = page.until("LIGHT:")[6:].rsplit(":", 1)[0]
        page.say(f"SET:{light}:on")
        self.assertTrue(page.until(f"LIGHT:{light}:on"))
        self.assertTrue(home.until(f"LIGHT:{light}:on"))
        page.say(f"CALL:{light}\tLámpara\tHall")
        self.assertEqual(page.until("CALLED:"), f"CALLED:{light}\tLámpara\tHall")
        page.say("NET:x\ty\tz")
        self.assertEqual(page.until("ERR:"), "ERR:not from here")
        page.say("APP:home:off")
        self.assertIsNone(home.until("never", 2), "hung up on")
        # After a restart all of it is still there, and the page is closed again.
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.assertTrue(self.usb.until("WIFI:xiao\ton", 6))
        time.sleep(0.5)
        self.assertEqual(Browser("ABCDEFGH").answer, None)
        self.press()
        code = self.code()
        page = Browser(code)
        page.say("NAMES")
        self.assertEqual(page.until("CALLED:"), f"CALLED:{light}\tLámpara\tHall")
        # A network that does not work is given up, and the one before comes back: also after a power cut, for only what worked is kept.
        page.say("WIFI:Elsewhere\tlong enough")
        self.assertTrue(page.until("OK:wifi"))
        self.assertTrue(self.usb.until("WIFI:xiao\tno-network", 3) or self.usb.until("WIFI:xiao\tjoining", 1))
        self.assertTrue(self.usb.until("WIFI:xiao\ton\t127.0.0.1\t-58\tChurch", 9))
        time.sleep(0.5)
        page = Browser(code)
        self.assertTrue(page.answer)
        page.say("RESET:apps")
        self.assertEqual(page.until("OK:"), "OK:restarting")
        self.hub.wait(5)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.type("LIGHTS")
        self.assertTrue(self.usb.until(f"LIGHT:{light}:"), "the lights stay")
        self.type("HELLO")
        self.assertEqual(self.usb.until("WIFI:"), "WIFI:xiao\toff\t\t\t")

    def test_page_keeps_lightusher_and_home_assistant_apart(self):
        self.on_wifi(HUB_KEEP="1")
        host = Caller()
        self.assertTrue(host.until("OK:key:"))
        derived = proof("home-assistant")
        home = Caller(prove=False)
        home.say(f"KEY:{proof('ha:' + home.challenge + ':127.0.0.1', derived)}:{'ab' * 16}")
        self.assertTrue(home.until("OK:key:"))
        self.press()
        self.assertIn("204", get("/code")[0], "on the building's network nobody is told the code")
        page = Browser(self.code())
        page.say("APPS")
        self.assertEqual(page.until("APPS:"), "APPS:1:1:1:1")
        page.say("HOUSE")
        self.assertEqual(page.until("HOUSE:").split(":")[1], derived, "the same code that LightUsher copies")
        page.say("APP:lightusher:off")
        self.assertIsNone(host.until("never", 2), "hung up on")
        self.assertEqual(Caller().until("ERR:"), "ERR:wrong key")
        home.say("LIGHTS")
        self.assertTrue(home.until("LIGHTS:"), "and Home Assistant noticed nothing")
        again = Caller(prove=False)
        again.say(f"KEY:{proof('ha:' + again.challenge + ':127.0.0.1', derived)}:{'ab' * 16}")
        self.assertTrue(again.until("OK:key:"))

    def test_page_lets_nobody_guess_or_meddle(self):
        self.on_wifi()
        self.assertEqual(Browser("ABCDEFGH").answer, None)
        self.press()
        code = self.code()
        for _ in range(4):
            self.assertIsNone(Browser("WRONGONE").answer)
        page = Browser(code)
        self.assertTrue(page.answer)
        # A line that was said before, or changed on the way, ends it.
        hidden = page.hide("p", 0, b"LIGHTS").hex()
        line = f"SEAL:{hidden}:{page.seal('p', 0, hidden)}"
        page.send(line)
        self.assertEqual(page.until("LIGHTS:"), "LIGHTS:0")
        page.send(line)
        self.assertIsNone(page.until("never", 2))
        for _ in range(5):
            self.assertIsNone(Browser("WRONGONE").answer)
        self.assertIsNone(Browser(code).answer, "five wrong ones, and the code is worth nothing")
        host = Caller()
        self.assertTrue(host.until("OK:key:"), "LightUsher has nothing to do with that")
        host.say("RESET:all")
        self.assertEqual(host.until("ERR:"), "ERR:unknown command")

    def test_erasing_everything_takes_the_button_twice(self):
        self.start(HUB_KEEP="1")
        time.sleep(0.3)
        self.type("PAIR:60")
        self.assertTrue(self.usb.until("LIGHT:"))
        # A button that is stuck is no answer to the page's question either.
        open(os.path.join(self.folder, "button"), "w").close()
        time.sleep(0.5)
        os.remove(os.path.join(self.folder, "button"))
        time.sleep(0.2)
        page = Browser(self.code())
        button = os.path.join(self.folder, "button")
        open(button, "w").close()
        time.sleep(0.5)
        page.say("RESET:all")
        time.sleep(4)
        self.assertIsNone(self.hub.poll(), "held since before it was asked")
        os.remove(button)
        time.sleep(0.5)
        self.press(1.5)
        self.assertIsNone(self.hub.poll(), "let go too soon")
        self.press(3.4)
        self.assertEqual(self.hub.wait(3), 7)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.type("LIGHTS")
        self.assertEqual(self.usb.until("LIGHT"), "LIGHTS:0")
        # And without the page: ten seconds, let go, and once more.
        self.type("PAIR:60")
        self.assertTrue(self.usb.until("LIGHT:"))
        self.press(10.5)
        time.sleep(0.3)  # quicker than anybody's finger it would be taken for a bounce
        self.assertIsNone(self.hub.poll())
        self.press(3.4)
        self.assertEqual(self.hub.wait(3), 7)

    def test_its_own_button_lets_switches_in(self):
        self.start(HUB_KEEP="1")
        button = os.path.join(self.folder, "button")

        def hold(seconds):
            open(button, "w").close()
            time.sleep(seconds)
            os.remove(button)
            time.sleep(0.1)

        time.sleep(0.5)
        hold(0.4)
        self.assertIsNone(self.usb.until("PAIRING:", 0.8), "a touch in passing does nothing")
        hold(2.4)
        self.assertEqual(self.usb.until("PAIRING:"), "PAIRING:120")
        self.assertIsNone(self.usb.until("PAIRING:", 1), "once, however long it is held")
        hold(1.3)
        self.assertEqual(self.usb.until("PAIRING:"), "PAIRING:0")
        self.stop()
        os.mkdir(os.path.join(self.folder, "other"))
        self.start(os.path.join(self.folder, "other"), HUB_KEEP="1")  # one that knows no light yet
        button = os.path.join(self.folder, "button")
        self.type("MAIN:0")
        self.hub.wait(3)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        time.sleep(0.5)
        hold(1.3)
        self.assertIsNone(self.usb.until("PAIRING:", 1), "a repeater lets nobody in")

    def test_a_deaf_hub_starts_again_while_adding(self):
        """Nobody could join it. One that has heard anything since its start waits until the adding is over."""
        env = dict(HUB_KEEP="1", HUB_DEAF_MS="2500")
        self.start(**env)
        self.type("PAIR:1")
        light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
        time.sleep(0.6)
        self.stop()
        open(os.path.join(self.folder, "deaf"), "w").close()
        self.start(self.folder, HUB_STAYS_DEAF="1", **env)
        self.type(f"PAIR:60\nSET:{light}:on")
        self.assertEqual(self.hub.wait(20), 7)
        self.start(self.folder, **env)
        self.type(f"PAIR:60\nSET:{light}:on")
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on"))
        open(os.path.join(self.folder, "deaf"), "w").close()
        self.type(f"SET:{light}:off")
        with self.assertRaises(subprocess.TimeoutExpired):
            self.hub.wait(6)

    def test_a_hub_that_hears_nobody_starts_again(self):
        """As the real one did on 31 Dec 2026: it sent, but heard nothing until its next start."""
        self.start(HUB_KEEP="1", HUB_DEAF_MS="2500")
        self.type("PAIR:1")
        light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
        time.sleep(0.6)
        self.stop()
        self.start(self.folder, HUB_KEEP="1", HUB_DEAF_MS="2500")  # while lights may join, it stays
        for on in ("on", "off", "on", "off"):
            self.type(f"SET:{light}:{on}")
            self.assertTrue(self.usb.until(f"LIGHT:{light}:{on}"))
        self.assertIsNone(self.hub.poll(), "it hears its lights: no reason to")
        for start in range(2):
            open(os.path.join(self.folder, "deaf"), "w").close()
            at = time.time()
            self.type(f"SET:{light}:on")
            self.assertEqual(self.hub.wait(20), 7)
            self.assertGreater(time.time() - at, 2)
            self.start(self.folder, HUB_KEEP="1", HUB_DEAF_MS="2500")
            self.type(f"SET:{light}:on")
            self.assertTrue(self.usb.until(f"LIGHT:{light}:on"), "and then it hears again")
        # Still nobody after that start: perhaps every light is off at the wall. It does not go on starting again.
        for start in range(2):
            open(os.path.join(self.folder, "deaf"), "w").close()
            self.type(f"SET:{light}:off")
            if not start:
                self.assertEqual(self.hub.wait(20), 7)
                self.start(self.folder, HUB_KEEP="1", HUB_DEAF_MS="2500", HUB_STAYS_DEAF="1")
        with self.assertRaises(subprocess.TimeoutExpired):
            self.hub.wait(6)

    def test_a_deaf_hub_does_what_was_due_after_its_restart(self):
        """And nobody has to tell it the time again: with the Mac off and no internet nobody could."""
        env = dict(HUB_KEEP="1", HUB_DEAF_MS="2500")
        self.start(**env)
        self.type("PAIR:1")
        light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
        self.type("TIMES:abc:1\nAT:2200:7:on:*")
        self.assertTrue(self.usb.until("OK:times"))
        self.stop()
        for wanted in ("on", "off"):  # the second time somebody asks for something else before it starts again
            self.start(self.folder, **env)
            self.type(f"SET:{light}:off")
            self.assertTrue(self.usb.until(f"LIGHT:{light}:off"))
            open(os.path.join(self.folder, "deaf"), "w").close()
            self.clock("2026-12-27 21:59:58")
            time.sleep(4)
            if wanted == "off":
                self.type(f"SET:{light}:off")
            self.assertEqual(self.hub.wait(50), 7)
            self.stop()
            self.start(self.folder, **env)
            self.assertEqual(self.times()[1], "1", "it knows the time")
            self.assertEqual(bool(self.usb.until(f"LIGHT:{light}:on", 4)), wanted == "on")
            self.stop()

    def test_a_deaf_hub_waits_with_its_restart(self):
        """For a list that is not saved yet, and while it is given the main hub's place."""
        env = dict(HUB_KEEP="1", HUB_DEAF_MS="2500")
        self.start(**env)
        self.type(f"NET:Church\tlong enough\t{KEY}\nPAIR:1")
        self.assertTrue(self.usb.until("LIGHT:"))
        time.sleep(0.6)
        parts = self.copy_of_the_main_hub()
        self.stop()

        self.start(HUB_KEEP="1", HUB_OTHER="1")
        self.type(f"NET:Church\tlong enough\t{KEY}")
        self.assertTrue(self.usb.until("OK:"))
        self.type("MAIN:0")
        self.hub.wait(3)
        self.stop()
        env["HUB_OTHER"] = "1"

        def touch(*names):
            for name in names:
                open(os.path.join(self.folder, name), "w").close()

        self.start(self.folder, **env)
        touch("deaf", "silent", "full")
        self.type("KNOW:00158D0001A2B3C4:1")
        self.assertTrue(self.usb.until("OK:knows"))
        with self.assertRaises(subprocess.TimeoutExpired):
            self.hub.wait(9)
        os.remove(os.path.join(self.folder, "full"))
        self.assertEqual(self.hub.wait(40), 7)
        self.stop()
        self.start(self.folder, **env)
        touch("deaf")
        self.type("HELLO")
        self.assertTrue(self.usb.until("STANDBY:").startswith("STANDBY:1:"), "nothing is lost")
        self.assertEqual(self.take(parts, now=False), "OK:ready")
        with self.assertRaises(subprocess.TimeoutExpired):
            self.hub.wait(28)
        self.type("TAKE:now")
        self.assertEqual(self.usb.until("OK:"), "OK:restarting")

    def test_set_times_that_cannot_be_saved_leave_the_old_ones(self):
        self.start(HUB_KEEP="1")
        full = os.path.join(self.folder, "full")
        self.type("TIMES:abc:1\nAT:2200:7:on:*")
        self.assertEqual(self.usb.until("OK:times"), "OK:times")
        open(full, "w").close()
        self.type("TIMES:def:1\nAT:2300:7:off:*")
        self.assertTrue(self.usb.until("ERR:no room"))
        self.assertEqual(self.times()[0], "abc")
        self.restart()
        self.assertEqual(self.times()[0], "abc")
        os.remove(full)
        for label in ("def", "ghi"):  # from one key to the other, and back
            self.type(f"TIMES:{label}:1\nAT:2300:7:off:*")
            self.assertEqual(self.usb.until("OK:times"), "OK:times")
            self.restart()
            self.assertEqual(self.times()[0], label)

    def test_set_times_saved_by_program_5_still_load(self):
        folder = tempfile.mkdtemp()
        with open(os.path.join(folder, "memory"), "w") as memory:  # one key, "times": Sunday at ten, everything on
            memory.write("times x" + (b"old\n" + bytes([22, 0, 64, 1, 255])).hex() + "\n")
        self.start(folder, HUB_KEEP="1")
        now = self.clock("2026-12-27 21:00:00")
        self.assertEqual(self.times()[:3], ["old", "1", str(now + 3600)])
        self.type("TIMES:new:0")
        self.assertEqual(self.usb.until("OK:times"), "OK:times")
        self.restart()
        self.assertEqual(self.times()[0], "new")

    def test_a_list_that_cannot_be_saved_is_saved_later(self):
        self.start(HUB_KEEP="1")
        full = os.path.join(self.folder, "full")

        def saved():
            with open(os.path.join(self.folder, "memory")) as memory:
                return any(line.startswith("lights ") for line in memory)

        open(full, "w").close()
        self.type("PAIR:60")
        address = self.usb.until("LIGHT:")[6:22]
        time.sleep(1)
        os.remove(full)
        time.sleep(3)
        self.assertFalse(os.path.exists(os.path.join(self.folder, "memory")) and saved(), "not tried again at once")
        time.sleep(28)
        self.assertTrue(saved())
        os.remove(os.path.join(self.folder, "zigbee"))  # only the hub's own list is left
        self.restart()
        self.assertEqual(self.lights(), [address + ":1", address + ":2"])
        # The last one forgotten: an empty list is kept too.
        self.type(f"FORGET:{address}")
        self.assertTrue(self.usb.until("OK:forgotten"))
        time.sleep(0.5)
        self.assertFalse(saved())

    def test_two_who_tell_times_at_once_are_not_mixed(self):
        self.on_wifi()
        one, two = Caller(), Caller()
        for caller in (one, two):
            self.assertTrue(caller.until("OK:key:"))
        one.say("TIMES:one:2\nAT:2200:7:on:*")
        time.sleep(0.2)
        two.say("TIMES:two:1")
        time.sleep(0.2)
        one.say("AT:2300:7:on:*")
        self.assertEqual(one.until("ERR:"), "ERR:TIMES first")
        two.say("AT:0600:1:off:*")
        self.assertEqual(two.until("OK:times"), "OK:times")
        two.say("TIMES:three:1")
        time.sleep(0.2)
        two.net.close()  # hung up in the middle: nothing changes
        time.sleep(0.2)
        one.say("AT:0600:1:off:*\nHELLO")
        self.assertEqual(one.until("ERR:"), "ERR:TIMES first")
        self.assertTrue(one.until("TIMES:").startswith("TIMES:two:"))
        one.say("SET:0000000000000001:1:on")  # nobody it knows
        self.assertEqual(one.until("ERR:"), "ERR:which light?")

    def test_a_helper_keeps_no_times(self):
        self.start(HUB_KEEP="1")
        self.type("TIMES:abc:1\nAT:0900:7:on:*\nMAIN:0")
        self.hub.wait(3)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.type("TIMES:abc:1")
        self.assertEqual(self.usb.until("ERR:"), "ERR:only the main hub keeps times")

    def test_a_helper_stands_in_while_the_main_hub_is_silent(self):
        self.start(HUB_KEEP="1")
        self.type("KNOW:00158D0001A2B3C4:1")
        self.assertEqual(self.usb.until("ERR:"), "ERR:the main hub knows its lights itself")
        self.type("MAIN:0")
        self.hub.wait(3)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        light, silent = "00158D0001A2B3C4:1", os.path.join(self.folder, "silent")
        self.type("HELLO")
        self.assertEqual(self.usb.until("STANDBY:"), "STANDBY:0:0")
        self.type(f"SET:{light}:on")
        self.assertEqual(self.usb.until("ERR:"), "ERR:which light?")
        self.type(f"KNOW:{light}")
        self.assertEqual(self.usb.until("OK:knows"), "OK:knows 1")
        time.sleep(1)
        self.type("HELLO")
        self.assertEqual(self.usb.until("STANDBY:"), "STANDBY:1:1", "it hears the main hub")
        # A set time comes: the main hub's business, as long as it is there.
        def two_minutes_before(hour):
            self.type(f"CLOCK:{calendar.timegm((2027, 1, 5, hour, 59, 58))}:UTC0")
            self.assertTrue(self.usb.until("OK:"))
        self.type("TIMES:abc:1\nAT:2200:2:on:*")
        self.assertTrue(self.usb.until("OK:"))
        two_minutes_before(21)
        self.assertIsNone(self.usb.until(f"LIGHT:{light}:on", 4))
        open(silent, "w").close()
        time.sleep(2.2)
        self.type("HELLO")
        self.assertEqual(self.usb.until("STANDBY:"), "STANDBY:1:0")
        self.type("TIMES:abd:1\nAT:2300:2:on:*")
        self.assertTrue(self.usb.until("OK:"))
        two_minutes_before(22)
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on", 5), "it does what is set, and what is asked")
        self.type(f"SET:{light}:off")
        self.assertTrue(self.usb.until(f"LIGHT:{light}:off"))
        # The main one falls silent just before a set time: that takes a while to be sure of, and then it is still done.
        os.remove(silent)
        time.sleep(1)
        self.type("HELLO")
        self.assertEqual(self.usb.until("STANDBY:"), "STANDBY:1:1")
        two_minutes_before(22)
        time.sleep(1.1)  # not a time it would do twice for anything else
        self.assertIsNone(self.usb.until(f"LIGHT:{light}:on", 2), "there it is the main hub's")
        self.type(f"CLOCK:{calendar.timegm((2027, 1, 5, 22, 59, 59))}:UTC0")
        self.assertTrue(self.usb.until("OK:clock"))
        open(silent, "w").close()
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on", 5))
        # Kept over a restart, and gone when it is told so.
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.type(f"SET:{light}:on")
        self.assertTrue(self.usb.until(f"LIGHT:{light}:on"))
        time.sleep(2)  # after a start the main hub gets its time to speak first
        self.type("KNOW:\nHELLO")
        self.assertEqual(self.usb.until("STANDBY:"), "STANDBY:0:0")

    def copy_of_the_main_hub(self):
        parts = []
        self.type("COPY")
        while not parts or parts[-1][0].split("/")[0] != parts[-1][0].split("/")[1]:
            parts.append(self.usb.until("COPY:")[5:].split(":"))
        return parts

    def take(self, parts, now=True):
        for number, part in parts:
            self.type(f"TAKE:{number}:{part}")
            said = self.usb.until(("OK:", "ERR:"))
            if said.startswith("ERR"):
                return said
        if now:
            self.type("TAKE:now")
            self.assertEqual(self.usb.until("OK:"), "OK:restarting")
            self.hub.wait(3)
            self.stop()
        return said

    def saved_counter(self):
        with open(os.path.join(self.folder, "zigbee"), "rb") as file:
            return int.from_bytes(file.read()[1024:1028], "little")

    def test_another_hub_takes_the_main_hubs_place(self):
        first, light = "00158D0001A2B3C4:1", "LIGHT:00158D0001A2B3C4"
        self.start(HUB_KEEP="1")
        self.type("COPY")
        self.assertEqual(self.usb.until("ERR:"), "ERR:no key to seal it with")
        self.type(f"NET:Church\tlong enough\t{KEY}\nPAIR:60")
        self.assertTrue(self.usb.until(light + ":2"))
        time.sleep(0.3)
        with open(os.path.join(self.folder, "zigbee"), "r+b") as file:  # as much as a real one has
            file.seek(4096)
            file.write(os.urandom(6000))
        parts = self.copy_of_the_main_hub()
        self.assertNotIn(KEY.encode().hex(), "".join(p for _, p in parts))
        self.type(f"TAKE:{parts[0][0]}:{parts[0][1]}")
        self.assertEqual(self.usb.until("ERR:"), "ERR:it is the main hub, and has lights")
        self.stop()

        # The repeater, a board of its own. It takes no copy that is garbled, short or from a hub with another key.
        self.start(HUB_KEEP="1", HUB_OTHER="1")
        repeater = self.folder
        self.type("MAIN:0")
        self.hub.wait(3)
        self.stop()
        self.start(repeater, HUB_KEEP="1", HUB_OTHER="1")
        self.type("COPY")
        self.assertEqual(self.usb.until("ERR:"), "ERR:no Zigbee network of its own")
        self.type(f"NET:Church\tlong enough\t{'0' * 32}")
        self.assertTrue(self.usb.until("OK:"))
        self.assertEqual(self.take(parts), "ERR:that copy is not from a hub with this key")
        self.type(f"NET:Church\tlong enough\t{KEY}")
        self.assertTrue(self.usb.until("OK:"))
        garbled = [list(p) for p in parts]
        garbled[1][1] = ("0" if garbled[1][1][0] != "0" else "1") + garbled[1][1][1:]
        self.assertEqual(self.take(garbled), "ERR:that copy is not from a hub with this key")
        self.assertEqual(self.take(parts[1:]), "ERR:which part?")
        self.type("TAKE:now")
        self.assertEqual(self.usb.until("ERR:"), "ERR:TAKE first")
        self.type(f"KNOW:{first}\nTIMES:abc:1\nAT:2200:7:on:*")
        self.assertTrue(self.usb.until("OK:knows"))
        self.assertTrue(self.usb.until("OK:"))
        self.take(parts)

        # It is the main hub now, with the lights and the times, and its counter is far ahead, also after a power cut.
        self.start(repeater, HUB_KEEP="1", HUB_OTHER="1")
        self.type("HELLO")
        self.assertIn(":A1B2C3D4E5F7:main:", self.usb.until("HELLO:"))
        self.assertTrue(self.usb.until("TIMES:abc:"))
        self.type("COPY")
        self.assertTrue(self.usb.until(("ERR:no Zigbee", "COPY:")))
        time.sleep(1)
        self.assertGreater(self.saved_counter(), 0x4000000)
        self.type("LIGHTS")
        self.assertEqual(self.usb.until("LIGHTS:"), "LIGHTS:2")
        self.type(f"SET:{first}:on")
        self.assertTrue(self.usb.until(light + ":1:on"))
        copied = self.copy_of_the_main_hub()
        self.stop()
        self.start(repeater, HUB_KEEP="1", HUB_OTHER="1")
        time.sleep(1)
        self.assertLess(self.saved_counter(), 0x5000000, "only once")

        # The old one comes back, is told, and can take its place again.
        self.type("RETIRE")
        self.hub.wait(3)
        self.stop()
        self.start(repeater, HUB_KEEP="1", HUB_OTHER="1")
        other = self.usb.until("#address")
        self.assertTrue(other.startswith("#address A3B2C3FFFE") and other != "#address A3B2C3FFFED4E5F7", "never the one that the new main hub has: " + other)
        self.type("LIGHTS\nHELLO")
        self.assertEqual(self.usb.until("LIGHTS:"), "LIGHTS:0")
        self.assertIn(":extra:", self.usb.until("HELLO:"))
        self.take(copied)
        self.start(repeater, HUB_KEEP="1", HUB_OTHER="1")
        self.assertNotIn(self.usb.until("#address"), (other, "#address A3B2C3FFFED4E5F7"), "and here the main hub's")
        time.sleep(1)
        self.type("LIGHTS")
        self.assertEqual(self.usb.until("LIGHTS:"), "LIGHTS:2")
        self.assertGreater(self.saved_counter(), 0x8000000)

    def update(self, caller, program, claimed=None, key=KEY, send=None):
        total = hashlib.sha256(claimed or program).hexdigest()
        caller.say(f"UPDATE:{len(program)}:{total}:{proof(f'update:{caller.challenge}:{total}', key)}")
        answer = caller.until("OK:send") if key == KEY else caller.until("ERR:")
        if answer != "OK:send":
            return answer
        caller.net.settimeout(5)
        caller.net.sendall(program if send is None else send)
        caller.net.settimeout(0.05)
        return None

    def test_a_program_arrives_whole_or_not_at_all(self):
        self.on_wifi()
        program = os.urandom(700_000)
        file = os.path.join(self.folder, "update.bin")
        caller = Caller()
        self.assertTrue(caller.until("OK:key:"))
        self.assertEqual(self.update(caller, program, key="f" * 32), "ERR:wrong key")
        self.update(caller, program, claimed=b"another one")
        self.assertEqual(caller.until("ERR:", self.PATIENCE), "ERR:the program did not arrive whole")
        self.assertFalse(os.path.exists(file))
        # The connection is cut half way: the hub goes on with its old program.
        cut = Caller()
        self.assertTrue(cut.until("OK:key:"))
        self.update(cut, program, send=program[:300_000])
        cut.net.close()
        end = time.time() + self.PATIENCE
        while os.path.exists(file) and time.time() < end:
            time.sleep(0.1)
        self.assertFalse(os.path.exists(file))
        self.assertIsNone(self.hub.poll())
        last = Caller()
        self.assertTrue(last.until("OK:key:"))
        self.update(last, program)
        self.assertEqual(last.until("OK:updated", self.PATIENCE), "OK:updated")
        self.assertEqual(self.hub.wait(5), 7, "it restarts")
        with open(file, "rb") as got:
            self.assertEqual(got.read(), program)

    def test_lights_go_on_while_a_program_arrives(self):
        self.on_wifi(HUB_KEEP="1")
        self.type("PAIR:60")
        address = self.usb.until("LIGHT:")[6:22]
        time.sleep(0.6)
        self.type("TIMES:abc:1\nAT:2200:7:on:*")
        self.assertEqual(self.usb.until("OK:times"), "OK:times")
        self.clock("2026-12-27 21:59:55")
        first, other, program = Caller(), Caller(), os.urandom(200_000)
        self.assertTrue(first.until("OK:key:") and other.until("OK:key:"))
        self.update(first, program, send=program[:100_000])
        if type(self) is TwoBoards:  # one board alone hears nobody else meanwhile
            for to in ("on", "off"):
                other.say(f"SET:{address}:1:{to}")
                self.assertEqual(other.until(f"LIGHT:{address}:1:{to}"), f"LIGHT:{address}:1:{to}")
        self.assertEqual(other.until(f"LIGHT:{address}:1:on", 9), f"LIGHT:{address}:1:on", "ten o'clock comes in the middle of it")
        first.net.settimeout(5)
        first.net.sendall(program[100_000:])
        first.net.settimeout(0.05)
        self.assertEqual(first.until("OK:updated", self.PATIENCE), "OK:updated")
        self.assertEqual(self.hub.wait(8), 7)

    def test_a_new_program_nobody_can_reach_is_given_up(self):
        subprocess.run(["bash", os.path.join(HERE, "run.sh"), "--build"], env={**os.environ, "TRUST": "3000"}, check=True)
        self.program = HUB + "3000"
        self.on_wifi(HUB_NEW="1")
        self.type("HELLO")  # a cable proves nothing about Wi-Fi
        self.assertTrue(self.usb.until("#back to the old program", 6))
        self.assertEqual(self.hub.wait(3), 8)
        self.stop()
        self.on_wifi(HUB_NEW="1")
        caller = Caller()
        self.assertTrue(caller.until("OK:key:"))
        caller.say("HELLO")
        self.assertTrue(self.usb.until("#kept the new program", 3))
        time.sleep(3)
        self.assertIsNone(self.hub.poll())
        self.stop()
        # Reached, but without Zigbee: not kept, and nothing is written over the old program meanwhile.
        self.on_wifi(HUB_NEW="1", HUB_NO_ZIGBEE="1")
        caller = Caller()
        self.assertTrue(caller.until("OK:key:"))
        caller.say("HELLO")
        self.assertTrue(caller.until("WIFI:"))
        self.assertTrue(self.update(caller, b"x" * 100, key="f" * 32).startswith("ERR:the last update has no Zigbee"))
        self.assertIsNone(self.usb.until("#kept", 0.5))
        self.assertTrue(self.usb.until("#back to the old program", 6))
        self.assertEqual(self.hub.wait(3), 8)



class TwoBoards(TheHub):
    """The same hub with a second board for the Wi-Fi: both real programs, joined by a socket. What the hub does by itself is not tried twice."""
    BAD = ""

    def start(self, folder=None, **env):
        self.folder = folder or tempfile.mkdtemp()
        self.other = tempfile.mkdtemp()
        self.ends = socket.socketpair()
        self.fronts = {k: env.pop(k) for k in list(env) if k.startswith("FRONT_")}
        self.addCleanup(self.stop)
        self.start_front()
        self.start_hub(**env)

    def start_hub(self, **env):
        self.hub = subprocess.Popen([HUB + "-wired"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=self.folder, pass_fds=[self.ends[0].fileno()],
                                    env={**os.environ, "WIRES": str(self.ends[0].fileno()), "WIRES_BAD": self.BAD, **env})
        os.set_blocking(self.hub.stdout.fileno(), False)
        self.usb = Lines(lambda: self.hub.stdout.read() or (time.sleep(0.02) or b""))

    def start_front(self, **env):
        self.front = subprocess.Popen([HUB + "-front"], stdout=subprocess.PIPE, cwd=self.other, pass_fds=[self.ends[1].fileno()],
                                      env={**os.environ, "WIRES": str(self.ends[1].fileno()), "WIRES_BAD": self.BAD, **env})
        os.set_blocking(self.front.stdout.fileno(), False)
        self.said = Lines(lambda: self.front.stdout.read() or (time.sleep(0.02) or b""))

    def stop(self):
        while ALL:
            ALL.pop().close()
        for one in (self.hub, self.front):
            one.kill(), one.wait(), one.stdout.close()
        try:
            self.hub.stdin.close()
        except BrokenPipeError:
            pass
        for end in self.ends:
            end.close()

    def on_wifi(self, **env):
        super().on_wifi(**env)
        self.assertTrue(self.usb.until("WIFI:xiao\ton\t127.0.0.1"))
        time.sleep(0.2)

    def test_usb_sets_up_wifi_and_says_how_it_went(self):
        self.start()
        for network, password, state in (("Elsewhere", "long enough", "no-network"), ("Church", "wrong", "wrong-password")):
            self.type(f"NET:{network}\t{password}\t{KEY}")
            self.assertTrue(self.usb.until(f"WIFI:xiao\t{state}"))
        self.type(f"NET:Church\tlong enough\t{KEY}")
        self.assertEqual(self.usb.until("WIFI:xiao\ton"), "WIFI:xiao\ton\t127.0.0.1\t-58\tChurch")
        self.type("HELLO")
        self.assertEqual(self.usb.until("FRONT:"), "FRONT:4\tesp32")
        self.type("NET:\t\t")
        self.assertTrue(self.usb.until("WIFI:xiao\toff"))
        self.assertTrue(self.said.until("HELLO:houselights-hub-wifi:4:esp32:none"))

    def test_either_board_may_start_again(self):
        self.on_wifi(HUB_KEEP="1")
        self.type("PAIR:60")
        light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
        for who in ("front", "hub", "front"):
            caller = Caller()
            self.assertTrue(caller.until("OK:key:"))
            if who == "front":
                self.front.kill(), self.front.wait(), self.front.stdout.close()
                self.start_front()
            else:
                self.hub.kill(), self.hub.wait(), self.hub.stdin.close(), self.hub.stdout.close()
                self.start_hub(HUB_KEEP="1")
            self.assertIsNone(caller.until("never", 5), "hung up on, not left waiting")
            again, end = None, time.time() + 8
            while not again and time.time() < end:
                try:
                    again = Caller()
                except (OSError, TypeError):
                    time.sleep(0.2)
            self.assertTrue(again.until("OK:key:"))
            for to in ("on", "off"):
                again.say(f"SET:{light}:{to}")
                self.assertTrue(again.until(f"LIGHT:{light}:{to}"))

    def test_without_the_second_board_it_does_the_wifi_itself(self):
        self.on_wifi()
        self.front.kill(), self.front.wait()
        self.assertTrue(self.usb.until("WIFI:xiao\tjoining", 6))
        self.assertTrue(self.usb.until("FRONT:\t", 9))
        time.sleep(0.5)
        self.assertTrue(Caller().until("OK:key:"))
        self.front.stdout.close()
        # It must not find the port taken: the hub gives its own Wi-Fi up when the board is back.
        self.start_front()
        self.assertTrue(self.usb.until("WIFI:xiao\tjoining", 6))
        self.assertTrue(self.usb.until("WIFI:xiao\ton", 6))
        self.assertTrue(Caller().until("OK:key:"))

    def test_the_wires_may_be_on_the_other_pins(self):
        self.start(HUB_WIRED_AT="3")
        self.assertTrue(self.usb.until("FRONT:4\tesp32", 6))
        self.type(f"NET:Church\tlong enough\t{KEY}")
        self.assertTrue(self.usb.until("WIFI:xiao\ton\t127.0.0.1", 6))
        time.sleep(0.2)
        self.assertTrue(Caller().until("OK:key:"))

    def test_strangers_make_room(self):
        self.on_wifi()
        first = Caller()
        self.assertTrue(first.until("OK:key:"))
        for _ in range(20):
            Caller(prove=False)
        self.assertTrue(Caller().until("OK:key:"))
        first.say("LIGHTS")
        self.assertTrue(first.until("LIGHTS:"), "one with the key is never put out for another")

    def test_a_program_for_the_second_board(self):
        self.on_wifi()
        program, file = os.urandom(300_000), os.path.join(self.other, "update.bin")
        def send(caller, claimed=program, key=KEY):
            self.assertTrue(caller.until("OK:key:"))
            total = hashlib.sha256(claimed).hexdigest()
            caller.say(f"FRONT:{len(program)}:{total}:{proof(f'front:{caller.challenge}:{total}', key)}")
            if caller.until("OK:send" if key == KEY else "ERR:") != "OK:send":
                return
            caller.net.settimeout(5), caller.net.sendall(program), caller.net.settimeout(0.05)
        send(Caller(), key="f" * 32)
        there, wrong = Caller(), Caller()
        send(wrong, claimed=b"another one")
        self.assertEqual(wrong.until("ERR:", self.PATIENCE), "ERR:the program did not arrive whole")
        self.assertFalse(os.path.exists(file))
        # Whoever held a place meanwhile has lost it: the hub may have hung up on them without this board hearing it.
        time.sleep(0.5)
        self.assertIsNone(there.until("never", 3))
        for caller in [Caller() for _ in range(8)]:
            self.assertTrue(caller.until("OK:key:"))
            caller.net.close()
        time.sleep(0.5)
        right = Caller()
        send(right)
        self.assertEqual(right.until("OK:updated", self.PATIENCE), "OK:updated")
        self.assertEqual(self.front.wait(5), 7, "it restarts")
        with open(file, "rb") as got:
            self.assertEqual(got.read(), program)
        self.assertIsNone(self.hub.poll())


class TwoBoardsOnBadWires(TwoBoards):
    BAD = "8000"  # far worse than any wire of a few centimetres
    PATIENCE = 40


SHARED = ("test_page", "test_nobody_gets", "test_lights_over_wifi", "test_two_who", "test_a_program_arrives", "test_lights_go_on")
for board in (TwoBoards, TwoBoardsOnBadWires):  # what the wires have nothing to do with is not tried again
    for each in dir(TheHub):
        if each.startswith("test_") and each not in vars(TwoBoards) and not each.startswith(SHARED):
            setattr(board, each, None)
for each in ("test_usb_sets_up_wifi_and_says_how_it_went", "test_without_the_second_board_it_does_the_wifi_itself", "test_strangers_make_room", "test_either_board_may_start_again", "test_lights_go_on_while_a_program_arrives"):
    setattr(TwoBoardsOnBadWires, each, None)


if __name__ == "__main__":
    if len(sys.argv) > 1:
        unittest.main()
    subprocess.run(["bash", os.path.join(HERE, "run.sh"), "--build"], check=True)
    # Those that need the port take turns; the others, over "USB" only, run beside them.
    names = [n for n in dir(TheHub) if n.startswith("test_")]
    alone = [n for n in names if any(word in n for word in ("set_times", "forgotten", "helper", "saved_l", "saved_o", "saved"))]
    groups = [[n for n in names if n not in alone]] + [[n] for n in alone]
    runs = [subprocess.Popen([sys.executable, __file__, *(f"TheHub.{n}" for n in group)]) for group in groups]
    worst = runs[0].wait()
    for boards in ("TwoBoards", "TwoBoardsOnBadWires"):  # these need the port too
        worst = max(worst, subprocess.run([sys.executable, __file__, boards]).returncode)
    sys.exit(max(worst, *(run.wait() for run in runs)))
