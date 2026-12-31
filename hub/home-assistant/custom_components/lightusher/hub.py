"""Talks to LightUsher's building hubs. Nothing in here knows Home Assistant, so that it can be tried by itself (test_hub_client.py).

One connection to every hub that LightUsher told of. The main hub does what is asked; while it is silent a repeater that stands in does. A hub is
only believed once it has proved the key, and the key itself is never sent. See hub/firmware/src/main.cpp for the words they speak.
"""

from __future__ import annotations

import asyncio
from collections.abc import Callable
from dataclasses import dataclass, field
import hashlib
import hmac
import ipaddress
import json
import logging
import re
import secrets
import time

PORT = 7703
MARK = "LightUsher-1-"  # what LightUsher copies begins with it
LIGHT = re.compile(r"[0-9A-F]{16}:\d{1,3}")
HUB = re.compile(r"[0-9A-F]{12}")
KEY = re.compile(r"[0-9a-f]{64}")

REACH_WITHIN = 8  # seconds for a hub to answer the call and prove the key
SILENT_AFTER = 25  # it says who it is every few seconds
SPEAK_EVERY = 8  # and hangs up on who says nothing for half a minute
LIST_EVERY = 60
DONE_WITHIN = 8  # the light's own answer
ASK_TOO = 2.5  # by then another hub is asked too
STILL_TRYING = 20  # for so long a hub may go on trying what it was asked
LONGEST_LINE = 4096
MOST_LIGHTS = 64  # a hub has room for no more

_LOGGER = logging.getLogger(__name__)


class CodeError(ValueError):
    """Not what LightUsher copies."""


class RefusedError(Exception):
    """The hub does not know this key."""


class NotDoneError(Exception):
    """The light did not say that it did it."""


@dataclass
class Setup:
    """What LightUsher copies: the key for lights only, where the hubs are, and what the lights are called."""

    key: str
    hubs: dict[str, str] = field(default_factory=dict)
    names: dict[str, tuple[str, str]] = field(default_factory=dict)

    @classmethod
    def read(cls, code: str) -> Setup:
        """Reads it, and lets nothing through that is not as it should be."""
        code = "".join(code.split())
        if not code.startswith(MARK) or len(code) > 100_000:
            raise CodeError
        try:
            data = json.loads(bytes.fromhex(code[len(MARK) :]))
            hubs = {str(i): str(ipaddress.IPv4Address(a)) for i, a in data["hubs"].items()}
            names = {str(i): (str(n)[:80], str(r)[:80]) for i, (n, r) in data["lights"].items()}
            key = str(data["key"])
        except (ValueError, KeyError, TypeError, AttributeError) as err:
            raise CodeError from err
        if not KEY.fullmatch(key) or not hubs or not all(map(HUB.fullmatch, hubs)) or not all(map(LIGHT.fullmatch, names)):
            raise CodeError
        return cls(key, hubs, names)

    @property
    def building(self) -> str:
        """The same for every code of one building, and says nothing of the key."""
        return hashlib.sha256(f"lightusher:{self.key}".encode()).hexdigest()[:24]

    def proof(self, text: str) -> str:
        """Shows that we have the key."""
        return hmac.new(self.key.encode(), text.encode(), hashlib.sha256).hexdigest()


class Hub:
    """One hub, called again and again until it answers."""

    def __init__(self, building: Building, chip: str, address: str) -> None:
        self.building, self.chip, self.address = building, chip, address
        self.reached = self.main = self.stands_in = self.refused = False
        self.lights: dict[str, bool | None] = {}
        self.name = ""
        self.listing = False  # its list was asked for and is not here yet
        self._coming: dict[str, bool | None] = {}
        self._hello = 0.0
        self._writer: asyncio.StreamWriter | None = None
        self._moved = asyncio.Event()

    def move(self, address: str) -> None:
        """It was heard at another address. Only of use while it is not reached; and there it has to prove the key first."""
        if address != self.address and not self.reached:
            self.address = address
            self._moved.set()

    async def run(self) -> None:
        """For as long as the building is there."""
        wait = 1
        while True:
            try:
                await self._call()
            except RefusedError:
                self.refused = True
            except (OSError, TimeoutError, ValueError, asyncio.IncompleteReadError, asyncio.LimitOverrunError) as err:
                _LOGGER.debug("Hub %s at %s: %r", self.chip, self.address, err)
            except Exception:  # whatever it is, the lights must not stay away for good
                _LOGGER.exception("Hub %s at %s", self.chip, self.address)
            finally:
                wait = 1 if self.reached else min(wait * 2, 30)
                self.reached = self.main = self.stands_in = False
                if self._writer:
                    self._writer.close()
                    self._writer = None
                self.building.changed()
            self._moved.clear()
            try:
                await asyncio.wait_for(self._moved.wait(), 30 if self.refused else wait)
            except TimeoutError:
                pass

    async def _call(self) -> None:
        async with asyncio.timeout(REACH_WITHIN):
            reader, self._writer = await asyncio.open_connection(self.address, PORT, limit=LONGEST_LINE)
            await prove(self.building.setup, reader, self._writer, self.chip, self.address)
        self.refused = False
        self.say("HELLO")
        self.ask_list()
        self._hello = asyncio.get_running_loop().time()
        self.reached = True
        speaking = asyncio.create_task(self._speak())
        try:
            while True:
                # Only its own name counts as a sign of life. With it comes whether it is the main one, or stands in.
                async with asyncio.timeout_at(self._hello + SILENT_AFTER):
                    self.hear(await line(reader))
        finally:
            speaking.cancel()
            await asyncio.gather(speaking, return_exceptions=True)

    async def _speak(self) -> None:
        turn = 0
        while True:
            await asyncio.sleep(SPEAK_EVERY)
            turn += SPEAK_EVERY
            self.say("HELLO")
            if turn >= LIST_EVERY and not self.building.busy:
                turn = 0
                self.ask_list()

    def ask_list(self) -> None:
        """Until it is here, what a line says of a light may be old. Not asked for while an order is under way, whose answer would be lost in it."""
        self.listing, self._coming = True, {}
        self.say("LIGHTS")

    def say(self, text: str) -> None:
        """One line. A hub that takes in nothing is hung up on, rather than let its orders pile up."""
        if not self._writer or self._writer.is_closing():
            raise ConnectionError("not reached")
        if self._writer.transport.get_write_buffer_size() > LONGEST_LINE:
            self._writer.transport.abort()
            raise ConnectionError("takes in nothing")
        self._writer.write(f"{text}\n".encode())

    def hear(self, said: str) -> None:
        """One line from the hub."""
        kind, _, rest = said.partition(":")
        before = (self.main, self.stands_in, dict(self.lights))
        if kind == "HELLO":
            part = said.split(":", 5)
            if len(part) == 6:
                self.main, self.name = part[4] == "main", part[5]
                self._hello = asyncio.get_running_loop().time()
        elif kind == "STANDBY":
            self.stands_in = rest.endswith(":0") and not rest.startswith("0:")
        elif kind == "LIGHT":
            light, _, state = rest.rpartition(":")
            if LIGHT.fullmatch(light) and state in ("on", "off", "?") and (light in self.lights or len(self.lights) < MOST_LIGHTS):
                self.lights[light] = self._coming[light] = {"on": True, "off": False}.get(state)
                self.building.said(self, light, self.lights[light])
        elif kind == "LIGHTS":
            # Those that were not named have been taken off the hub's list.
            self.lights = {light: self.lights.get(light) for light in self._coming}
            self.listing = False
        if before != (self.main, self.stands_in, self.lights):
            self.building.changed()


class Building:
    """All of its hubs as one."""

    def __init__(self, setup: Setup, changed: Callable[[], None]) -> None:
        self.setup, self.changed = setup, changed
        self.hubs = [Hub(self, chip, address) for chip, address in setup.hubs.items()]
        self._also: dict[str, float] = {}
        self._orders: dict[str, tuple[bool, asyncio.Future[bool]]] = {}
        self._stopping = False
        self._tasks: list[asyncio.Task[None]] = []
        self._ear: asyncio.DatagramTransport | None = None

    async def start(self) -> None:
        """Calls every hub, and listens for one that got another address."""
        try:
            self._ear, _ = await asyncio.get_running_loop().create_datagram_endpoint(
                lambda: _Ear(self), local_addr=("0.0.0.0", PORT), reuse_port=True, allow_broadcast=True
            )
        except (OSError, ValueError):
            _LOGGER.debug("Port %s is taken here: a hub's new address is only learnt from a new code", PORT)
        self._tasks = [asyncio.create_task(hub.run(), name=f"lightusher {hub.chip}") for hub in self.hubs]

    async def stop(self) -> None:
        """Hangs up. Who still waits for a light is told that nothing came of it."""
        self._stopping = True
        for _, done in self._orders.values():
            if not done.done():
                done.set_result(False)
        if self._ear:
            self._ear.close()
        for task in self._tasks:
            task.cancel()
        await asyncio.gather(*self._tasks, return_exceptions=True)

    @property
    def hub(self) -> Hub | None:
        """The one to ask: the main one, or else the one that stands in for it."""
        there = [hub for hub in self.hubs if hub.reached]
        return next((h for h in there if h.main), None) or next((h for h in there if h.stands_in), None)

    @property
    def refused(self) -> bool:
        """No hub is reached, and one of them does not know this key."""
        return self.hub is None and any(hub.refused for hub in self.hubs)

    @property
    def lights(self) -> dict[str, bool | None]:
        """Each light there is now; None for one that has not said how it is."""
        return self.hub.lights if self.hub else {}

    @property
    def busy(self) -> bool:
        """An order is under way."""
        return bool(self._orders)

    async def switch(self, light: str, on: bool) -> None:
        """Returns when the light itself has said so, or when somebody has asked it for something else since: what is asked for last counts."""
        hub = self.hub
        if self._stopping or not hub or light not in hub.lights:
            raise NotDoneError
        if before := self._orders.get(light):
            if not before[1].done():
                before[1].set_result(True)
        done: asyncio.Future[bool] = asyncio.get_running_loop().create_future()
        order = self._orders[light] = (on, done)
        text = f"SET:{light}:{'on' if on else 'off'}"
        try:
            # Another hub that was asked just now may still be trying the opposite.
            if self._also.get(light, -STILL_TRYING) > time.monotonic() - STILL_TRYING:
                self._ask_others(hub, light, text)
            hub.say(text)
            await asyncio.wait([done], timeout=ASK_TOO)
            if not done.done():
                # After a while away the main hub may need half a minute to find the way to a far light. A repeater near it knows it all along.
                self._ask_others(hub, light, text)
                await asyncio.wait([done], timeout=DONE_WITHIN - ASK_TOO)
        except OSError as err:
            raise NotDoneError from err
        finally:
            if self._orders.get(light) is order:
                del self._orders[light]
        if not done.done() or not done.result():
            raise NotDoneError

    def _ask_others(self, hub: Hub, light: str, text: str) -> None:
        for other in self.hubs:
            if other is not hub and other.reached and light in other.lights:
                try:
                    other.say(text)
                except OSError:
                    continue
                self._also[light] = time.monotonic()

    def said(self, hub: Hub, light: str, on: bool | None) -> None:
        """A light has spoken, through this hub. A repeater asks no light how it is while the main hub is there, so what it lists may be long past:
        its word counts for what it was asked to do."""
        wanted, done = self._orders.get(light, (None, None))
        answer = done is not None and on is wanted and not hub.listing
        if self.hub and hub is not self.hub:
            if not answer or light not in self.hub.lights or self._also.get(light, -STILL_TRYING) < time.monotonic() - STILL_TRYING:
                return
            self.hub.lights[light] = on
            self.changed()
        if answer and not done.done():
            done.set_result(True)


class _Ear(asyncio.DatagramProtocol):
    """Every hub says who it is to the whole network, every few seconds."""

    def __init__(self, building: Building) -> None:
        self._building = building

    def datagram_received(self, data: bytes, addr: tuple[str, int]) -> None:
        part = data[:200].decode("utf-8", "replace").split(":")
        if part[:2] == ["HELLO", "houselights-hub"] and len(part) > 4:
            for hub in self._building.hubs:
                if hub.chip == part[3]:
                    hub.move(addr[0])


async def line(reader: asyncio.StreamReader) -> str:
    """The next line. A hub that has hung up is an error."""
    return (await reader.readuntil(b"\n")).decode("utf-8", "replace").strip()


async def prove(setup: Setup, reader: asyncio.StreamReader, writer: asyncio.StreamWriter, chip: str, address: str) -> None:
    """Each side shows the other that it has the key. The address is part of it, so that nobody in between can pass it on."""
    challenge = ""
    while not challenge:
        said = await line(reader)
        if said.startswith("HELLO:") and said.split(":")[3:4] != [chip]:
            raise ValueError("another hub has this address now")
        if said.startswith("CHALLENGE:"):
            challenge = said[10:]
    ours = secrets.token_hex(16)
    writer.write(f"KEY:{setup.proof(f'ha:{challenge}:{address}')}:{ours}\n".encode())
    while True:
        said = await line(reader)
        if said.startswith("ERR:"):
            raise RefusedError
        if said.startswith("OK:key:"):
            if not hmac.compare_digest(said[7:], setup.proof(f"house:{ours}")):
                raise RefusedError
            return


async def reach(setup: Setup) -> None:
    """Tries every hub once. Fine when one of them takes the key."""

    async def one(chip: str, address: str) -> None:
        writer = None
        try:
            async with asyncio.timeout(REACH_WITHIN):
                reader, writer = await asyncio.open_connection(address, PORT, limit=LONGEST_LINE)
                await prove(setup, reader, writer, chip, address)
        finally:
            if writer:
                writer.close()

    said = await asyncio.gather(*(one(*hub) for hub in setup.hubs.items()), return_exceptions=True)
    if any(s is None for s in said):
        return
    if any(isinstance(s, RefusedError) for s in said):
        raise RefusedError
    raise ConnectionError
