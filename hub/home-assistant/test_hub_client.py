"""Tries the part that talks to the hubs with the real hub program, on this computer (no Home Assistant needed).

    HUB_PORT=7713 bash hub/firmware/host/run.sh --build && python3 hub/home-assistant/test_hub_client.py
"""
import asyncio, importlib.util, json, os, sys, time, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../firmware/host"))
import test_hub as real

spec = importlib.util.spec_from_file_location("hub", os.path.join(HERE, "custom_components/lightusher/hub.py"))
hub = sys.modules["hub"] = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hub)
hub.PORT = real.PORT
hub.SPEAK_EVERY = 1
HOME_KEY = real.proof("home-assistant")
CHIP = "A1B2C3D4E5F6"


def code(key=HOME_KEY, hubs=None, lights=None):
    data = {"key": key, "hubs": hubs or {CHIP: "127.0.0.1"}, "lights": lights or {"00158D0001A2B3C4:1": ["Ceiling", "Lobby"]}}
    return hub.MARK + json.dumps(data).encode().hex()


class TheCode(unittest.TestCase):
    def test_only_what_lightusher_copies_is_read(self):
        setup = hub.Setup.read(f"  {code()[:40]}\n{code()[40:]} ")
        self.assertEqual((setup.hubs, setup.names), ({CHIP: "127.0.0.1"}, {"00158D0001A2B3C4:1": ("Ceiling", "Lobby")}))
        self.assertNotIn(setup.building, HOME_KEY)
        for wrong in ("", "abc", hub.MARK, hub.MARK + "abc", code()[:-9], code(key=real.KEY), code(hubs={CHIP: "example.com"}), code(hubs={"../x": "127.0.0.1"}),
                      code(lights={"light": ["a", "b"]}), code(lights={"00158D0001A2B3C4:1": "a"}), hub.MARK + b"[]".hex()):
            with self.assertRaises(hub.CodeError, msg=wrong):
                hub.Setup.read(wrong)


class TwoHubs(unittest.IsolatedAsyncioTestCase):
    """The main one and a repeater, both there, only on paper."""

    async def asyncSetUp(self):
        self.light, other = "00158D0001A2B3C4:1", "B1B2C3D4E5F6"
        self.building = hub.Building(hub.Setup.read(code(hubs={CHIP: "127.0.0.1", other: "127.0.0.2"})), lambda: None)
        self.main, self.helper = self.building.hubs
        for h in self.building.hubs:
            h.reached, h.orders = True, []
            h.say = h.orders.append
            h.hear(f"HELLO:houselights-hub:19:{h.chip}:{'main' if h is self.main else 'extra'}:Hub")
            h.hear(f"LIGHT:{self.light}:off")
        self.helper.hear("STANDBY:1:1")
        self.before = hub.ASK_TOO, hub.DONE_WITHIN
        hub.ASK_TOO, hub.DONE_WITHIN = 0.1, 0.4

    async def asyncTearDown(self):
        hub.ASK_TOO, hub.DONE_WITHIN = self.before

    def order(self, on):
        return asyncio.create_task(self.building.switch(self.light, on))

    async def test_the_other_is_asked_too(self):
        light, building, main, helper = self.light, self.building, self.main, self.helper
        self.assertIs(building.hub, main)
        helper.hear(f"LIGHT:{light}:on")
        self.assertIs(building.lights[light], False, "what it lists may be long past")
        asked = self.order(True)
        await asyncio.sleep(0.05)
        self.assertEqual((main.orders, helper.orders), ([f"SET:{light}:on"], []))
        await asyncio.sleep(0.1)
        self.assertEqual(helper.orders, [f"SET:{light}:on"])
        helper.listing = True
        helper.hear(f"LIGHT:{light}:on")
        self.assertFalse(building.lights[light], "that is its list")
        helper.hear("LIGHTS:1")
        helper.hear(f"LIGHT:{light}:on")
        await asked
        self.assertIs(building.lights[light], True)
        building._also[light] -= hub.STILL_TRYING - 0.2
        asked = self.order(False)
        await asyncio.sleep(0.01)
        self.assertEqual(helper.orders[1:], [f"SET:{light}:off"], "at once now: it may still be trying the opposite")
        self.assertGreater(building._also[light], time.monotonic() - 1, "and from now on again")
        with self.assertRaises(hub.NotDoneError):
            await asked
        self.assertIs(building.lights[light], True, "nobody has said otherwise")

    async def test_what_is_asked_for_last_counts(self):
        first = self.order(True)
        await asyncio.sleep(0.05)
        second = self.order(False)
        await asyncio.sleep(0.01)
        self.assertTrue(first.done())
        await first
        self.main.hear(f"LIGHT:{self.light}:off")
        await second
        await asyncio.sleep(0.2)
        self.assertEqual((self.main.orders, self.helper.orders), ([f"SET:{self.light}:{on}" for on in ("on", "off")], []), "the old one goes nowhere any more")
        self.assertFalse(self.building.busy)

    async def test_nobody_waits_for_what_has_been_stopped(self):
        asked = self.order(True)
        await asyncio.sleep(0.02)
        await self.building.stop()
        with self.assertRaises(hub.NotDoneError):
            await asyncio.wait_for(asked, 0.05)
        with self.assertRaises(hub.NotDoneError):
            await self.building.switch(self.light, True)
        self.assertEqual(self.helper.orders, [])

    async def test_no_more_lights_than_a_hub_can_have(self):
        for n in range(500):
            self.main.hear(f"LIGHT:{n:016X}:1:on")
        self.assertEqual(len(self.building.lights), hub.MOST_LIGHTS)


class OddHub(unittest.IsolatedAsyncioTestCase):
    """One that has the key, and then does not behave."""

    async def test_it_is_called_again(self):
        calls, hub.SILENT_AFTER = [], 0.5
        setup = hub.Setup.read(code())

        async def odd(reader, writer):
            calls.append(time.monotonic())
            writer.write(f"HELLO:houselights-hub:19:{CHIP}:main:Odd\nCHALLENGE:{'ab' * 16}\n".encode())
            ours = (await reader.readline()).decode().strip().split(":")[2]
            writer.write(f"OK:key:{setup.proof('house:' + ours)}\nHELLO:houselights-hub:19:{CHIP}:main:Odd\n".encode())
            try:
                if len(calls) == 1:
                    writer.write(b"x" * 10000 + b"\n")  # a line without an end
                    await asyncio.sleep(5)
                while len(calls) == 2 and not writer.is_closing():  # talks and talks, and never says who it is
                    writer.write(b"nonsense\n")
                    await asyncio.sleep(0.05)
                await asyncio.sleep(5)
            except OSError:
                pass
            finally:
                writer.close()

        port, hub.PORT = hub.PORT, real.PORT + 20
        server = await asyncio.start_server(odd, "127.0.0.1", hub.PORT)
        building = hub.Building(setup, lambda: None)
        await building.start()
        try:
            async with asyncio.timeout(12):
                while len(calls) < 3:
                    await asyncio.sleep(0.05)
            self.assertGreater(calls[2] - calls[1], 0.4)
        finally:
            await building.stop()
            server.close()
            hub.PORT, hub.SILENT_AFTER = port, 25


class TheClient(real.TheHub):
    """Borrows the way to start a hub; the tests of the hub itself are run in their own place."""

    def talk(self, what, setup=None):
        async def all_of_it():
            self.news = 0

            def changed():
                self.news += 1

            building = hub.Building(hub.Setup.read(setup or code()), changed)
            await building.start()
            try:
                await what(building)
            finally:
                await building.stop()

        asyncio.run(all_of_it())

    async def until(self, true, seconds=6):
        end = time.time() + seconds
        while not true():
            self.assertLess(time.time(), end, "in time")
            await asyncio.sleep(0.02)

    def with_lights(self, **env):
        self.on_wifi(HUB_KEEP="1", **env)
        self.type("PAIR:2")
        light = self.usb.until("LIGHT:")[6:].rsplit(":", 1)[0]
        time.sleep(0.8)
        return light

    def test_lights_switch_and_say_so(self):
        light = self.with_lights()
        chip = Chip.of(self)

        async def what(building):
            self.assertIsNone(building.hub)
            with self.assertRaises(hub.NotDoneError):
                await building.switch(light, True)
            await self.until(lambda: len(building.lights) == 2)
            self.assertTrue(building.hub.main)
            for on in (True, False, True, True):
                await building.switch(light, on)
                self.assertEqual(building.lights[light], on)
            before = self.news
            self.type(f"SET:{light}:off")  # somebody else
            await self.until(lambda: building.lights[light] is False)
            self.assertGreater(self.news, before)
            with self.assertRaises(hub.NotDoneError):
                await building.switch("00158D0001A2B3C9:1", True)
            # Taken off the hub's list: gone here too, at the next look.
            self.type(f"FORGET:{light}")
            building.hub.ask_list()
            await self.until(lambda: light not in building.lights)

        self.talk(what, code(hubs={chip: "127.0.0.1"}))

    def test_another_key_gets_nowhere(self):
        self.with_lights()
        wrong = hub.Setup.read(code(key="f" * 64, hubs={Chip.of(self): "127.0.0.1"}))
        with self.assertRaises(hub.RefusedError):
            asyncio.run(hub.reach(wrong))
        asyncio.run(hub.reach(hub.Setup.read(code(hubs={Chip.of(self): "127.0.0.1"}))))
        with self.assertRaises(OSError):  # another hub answers there
            asyncio.run(hub.reach(hub.Setup.read(code(hubs={"FFFFFFFFFFFF": "127.0.0.1"}))))

        async def what(building):
            await self.until(lambda: building.refused)
            self.assertEqual(building.lights, {})

        self.talk(what, code(key="f" * 64, hubs={Chip.of(self): "127.0.0.1"}))

    def test_it_may_only_switch_lights(self):
        light = self.with_lights()
        caller = real.Caller(prove=False)
        caller.say(f"KEY:{real.proof('ha:' + caller.challenge + ':127.0.0.1', HOME_KEY)}:{'ab' * 16}")
        self.assertEqual(caller.until("OK:key:"), "OK:key:" + real.proof("house:" + "ab" * 16, HOME_KEY))
        for line in ("PAIR:60", "FORGET:" + light, "COPY", "RETIRE", "MAIN:0", "TIMES:abc:0", "CLOCK:1800000000:UTC0", "SKIP:0", "NAME:x", "KNOW:", "ZIGBEE", "HEALTH", "TAKE:now",
                     "UPDATE:100:" + "a" * 64 + ":" + "a" * 64, "FRONT:100:" + "a" * 64 + ":" + "a" * 64, "NET:a\tb\tc"):
            caller.say(line)
            self.assertEqual(caller.until("ERR:"), "ERR:only for LightUsher", line)
        caller.say(f"SET:{light}:on")
        self.assertTrue(caller.until(f"LIGHT:{light}:on"))
        # Nor does its key open the other two doors.
        for door in ("hub:", "room:"):
            other = real.Caller(prove=False)
            other.say(f"KEY:{real.proof(door + other.challenge + ':127.0.0.1', HOME_KEY)}:{'ab' * 16}")
            self.assertEqual(other.until("ERR:"), "ERR:wrong key")

    def test_it_comes_back_after_the_hub_does(self):
        light = self.with_lights()

        async def what(building):
            await self.until(lambda: building.lights)
            self.stop()
            await self.until(lambda: not building.lights)
            self.start(self.folder, HUB_KEEP="1")
            await self.until(lambda: building.lights, 12)
            await building.switch(light, True)

        self.talk(what, code(hubs={Chip.of(self): "127.0.0.1"}))

    def test_a_hub_that_stands_in_is_asked(self):
        light = "00158D0001A2B3C4:1"
        self.on_wifi(HUB_KEEP="1")
        self.type("MAIN:0")
        self.hub.wait(3)
        self.stop()
        self.start(self.folder, HUB_KEEP="1")
        self.type(f"KNOW:{light}")
        self.assertTrue(self.usb.until("OK:knows"))
        silent = os.path.join(self.folder, "silent")

        async def what(building):
            await self.until(lambda: building.hubs[0].reached)
            await asyncio.sleep(1.5)
            self.assertIsNone(building.hub, "the main hub is there, only not for us")
            open(silent, "w").close()
            await self.until(lambda: building.hub and building.lights)
            await building.switch(light, True)
            os.remove(silent)
            await self.until(lambda: building.hub is None)

        self.talk(what, code(hubs={Chip.of(self): "127.0.0.1"}))


class Chip:
    @staticmethod
    def of(test):
        test.type("HELLO")
        return test.usb.until("HELLO:").split(":")[3]


for name in dir(real.TheHub):  # not a second time
    if name.startswith("test_"):
        setattr(TheClient, name, None)
del real.TheHub

if __name__ == "__main__":
    unittest.main()
