# Building hub

An ESP32-C5 that speaks Zigbee to wall switches and bulbs around the building, for LightUsher. **First run on a real
XIAO ESP32-C5 on 29 Dec 2026,** and since then with four real plugs (ThirdReality's Zigbee Smart Plug Gen2) in three rooms, day and night:
they join, switch, and say what they do. It has also run on a Mac with a made-up plug (below). UNTESTED: a wall switch, a plug's own button,
and what a repeater adds to the reach.

## Parts

- **Seeed's XIAO ESP32-C5, pre-soldered** (8 MB): nothing to solder. Its program slots are 3 MB, and the program fills half
  of one. Another ESP32-C5 board works too, 16 MB (N16R8) or 4 MB (N4), but not an S3: that has no Zigbee radio.
  [The one we bought](https://www.amazon.com/gp/product/B0GWQ8K461/).
- Its antenna: press it onto the small round gold socket **before the board gets power**. Ours is Seeed's FPC Antenna A-01, 40 x 20 mm with an
  80 mm cable.
- A 0.96" OLED screen, 128x64, SSD1306, four pins, and four female-to-female jumper wires. Or Seeed's XIAO expansion base,
  which has the same screen built in: the board plugs into it. The hub works without a screen.
  [The one we use](https://www.amazon.com/gp/product/B09C5K91H7/), on a 27 x 27 mm board, which the case below is drawn for. A newer,
  smaller board (26 mm wide, 25 mm high) has slightly smaller glass and works with the same driver (tried). Both are sold as 0.96",
  so go by the board's size. It is sold on AliExpress, and would need its own fit in the case.

| Screen | XIAO | Other C5 boards |
|---|---|---|
| GND | GND | GND |
| VCC | 3V3 | 3V3 |
| SCL | D5 | IO10 |
| SDA | D4 | IO9 |

The XIAO's labels are on its underside. Never use VBUS, the pin beside GND: it carries 5 V.

Check the order of the pins on your own screen: some are sold with GND and VCC the other way round, and that ruins them.

## The screen

![The hub's screens](screens.png)

The name on top. Then a full dot for what is there and a ring for what is missing: other hubs, lights, LightUsher.

## Putting it on Wi-Fi

A hub needs a computer once. Afterwards it hangs anywhere on any USB charger, and nothing is plugged into the Mac.

1. Plug the new board into the Mac with LightUsher open. LightUsher offers the **Building** tab when it sees a hub; for a new board turn on **Building lights (Zigbee)** under **LightUsher › Settings…**. There, press **Install the hub program**. It asks the board
   what it is first, and writes only to an ESP32-C5 with 8 MB. (UNTESTED on a board straight from the bag.)
2. In the same place give it a name, then **Same Wi-Fi as the panels** or **Set up Wi-Fi…**.
3. When it says **ready on** your network, unplug it and hang it up. LightUsher finds it again within seconds, also when its
   address changes. **Not answering** means that it has no power or no Wi-Fi.

- **Updates** come over Wi-Fi, or over USB while it is plugged into the Mac: **Update hub** in the same place. A hub that nobody can reach within three minutes of an update goes
  back to its old program by itself, and so does one whose new program cannot start Zigbee.
- **The first hub is the main one.** A board that gets its program while the main hub is connected becomes a repeater by itself; on another one press **Make it a repeater**. It joins the main hub and carries its signal
  further. A repeater does its work without Wi-Fi; give it the Wi-Fi too if it is to take over from the Mac. Unplug it and hang it between the main hub and the lights that answer slowly.
- **Only this LightUsher can use it.** Both prove a key to each other, which goes to the hub over the cable and never over Wi-Fi.
  For another Mac, or another network, plug the hub in there once.
- It has to be on the same network as the Mac, and a guest network usually keeps devices apart.
- **Keep the key to the church's own panels and Mac.** Any device that has the building's key can switch every light.
- **After a power cut** with no internet and the Mac off, set times wait until the hub learns the time. A restart without a power cut keeps the clock (hub program 18).
- **Sunrise and sunset:** a set time can follow the sun, up to 120 minutes before or after. The main hub works out each day's
  times itself from where the building is (a town picked in LightUsher, or coordinates), also with the Mac off; it needs hub program 7. UNTESTED on a real board.
- **When the main hub fails, a repeater takes over** (hub program 13). LightUsher tells it which lights there are, and the set times. It asks the main hub
  every 15 seconds whether it is there; after 50 seconds of silence it does the set times by itself, also with the Mac off. With Wi-Fi of its
  own it also does what LightUsher asks. When the main hub is back it steps back. Tried on real plugs (31 Dec 2026): with the main hub's radio off,
  14 of 14 orders were confirmed, most within 0.12 s. Meanwhile nothing new can join, and a press on a wall switch shows up to 20 seconds
  later. A set time that comes before it is sure that the main hub is gone is done as soon as it is (hub program 18; real boards: 23 seconds late).
  With a main hub held off for 42 minutes two repeaters carried out 75 of 75 orders and both set times to the second (31 Dec 2026).
  UNTESTED: days without the main hub, and room panels, which look for whichever hub is the main one.
- **Home Assistant** can switch the hubs' lights too, also with the Mac off, with the add-on in [home-assistant/](home-assistant/README.md) (hub program 19).
- **A hub that hears nobody starts again by itself** (hub program 17). After 2 of some 190 restarts the first real hub was deaf: it sent, but Zigbee threw away all that
  came in, and nobody took what it sent. The next start put it right. So a hub that has asked its lights in vain for a minute starts again; if that does not help (every
  light may be off at the wall), after ten minutes, an hour, and every six hours. The cause is not found yet, but there are fewer restarts: until 0.99.1 every time LightUsher opened a hub's USB port it started
  the hub again. Since hub program 20 it also puts itself right while something is being added. Seen on a real hub on 31 Dec 2026: lamps back 20 seconds after it began.
- **Two main hubs are one too many.** Lights listen to one of them only. Building says so when it sees two; **Keep this one** keeps the one the lights answer, and the others become repeaters, now or
  when they are plugged in again. A hub that no light answers cannot be kept: plug in the other one first. Tried on real boards (1 Jan 2027). With both plugged in, the wrong one overhears the lights'
  answers to the other, and is then not told apart: choose the one that switches them.
- **A main hub that is broken for good can be replaced without adding a single light again** (hub program 14). Once a day, and when lights have come or gone,
  the main hub gives LightUsher a copy of its place on the network: its Zigbee address, the network's key and the list of who is there. The
  hub seals it with the hubs' own key; LightUsher keeps it in `main-hub-copy.json`, which only this user of the Mac can read. **Building › Make it the
  main hub** puts it on a repeater, or on a new board without lights that has been given the Wi-Fi. It does not matter how old the copy is: lights turn away
  a hub whose counter is behind what they heard last, so the new one sets it 67 million ahead. When the old hub is plugged in again it is told to be a
  repeater, and until then the lights ignore it for the same reason. While both are there, the button changes their places.
  Tried on real boards and plugs (31 Dec 2026) with a copy that was hours and 50 restarts old: the first light answered 7 seconds after the order, then 6 of 6,
  6 of 6 again after a power cut, and the same on the way back. The button changed two real hubs' places and back, 12 of 12 orders each time.
  A hub that steps down takes a new Zigbee address (hub program 16), for the other one now has its old one, and joins as a repeater within a minute or so. From a
  C5 to a C6 it goes as well: 70 of 70 orders. UNTESTED: a copy that is months old, wall switches.

## Its own page (without LightUsher)

A short press of the BOOT button (C6: pin 9, XIAO ESP32-C5: pin 28) shows a code of eight letters and digits for ten minutes. Without a Wi-Fi the hub opens a network of its own,
`LightUsher-XXXX`, with the code as its password; its address there is `http://192.168.4.1`. On a Wi-Fi the page is at the hub's address. Over USB, `PAGE` is the same press and
`CODE:` says the code. The page (`page/page.html`, packed by `page/make.py`) speaks the same lines as LightUsher, over a WebSocket: see the top of `firmware/src/main.cpp`.

Login: both sides make a key for the visit (X25519, `link/x25519.h`) and prove the code, hashed a thousand times; five wrong codes close the page. Every line after that is hidden and
sealed. Somebody who recorded a visit and finds out its code later still cannot read it. The page itself comes over plain http, as on most devices at home: somebody who can change
what the network carries while you use it could change the page. On the hub's own network that takes the code.

## Trying the first one with a wall switch

1. `pio run -d hub/firmware -e xiao -t upload` (16 MB boards: `-e c5-16mb`, 4 MB: `-e c5`), with only the C5 plugged in.
   LightUsher leaves a hub alone.
2. Open it at 115200 (`pio device monitor -d hub/firmware`) and type `PAIR:120`.
3. Hold the switch's button until its light blinks. `LIGHT:<address>:<endpoint>:?` means it has joined.
4. `SET:<address>:<endpoint>:on`, then `off`. The hub repeats what the switch answers.
5. Press the switch by hand. The hub should say so within 20 seconds, or at once if the switch reports by itself.
6. Unplug the hub and plug it in again: `LIGHTS` should still list the switch, and `SET` should still work.

7. Set times: under **Building › Set times**, let the switch go on two minutes from now, close LightUsher and wait. Then once more
   with the hub's plug pulled for a few seconds first: with internet it finds the time again by itself.

With LightUsher open instead: the hub shows up on **Building**, and **Add a switch or plug** does step 2. So does the BOOT button on the main hub's own
board, held for a second, also with the Mac off (program 22; C6: pin 9, XIAO ESP32-C5: pin 28). Held while the power comes on, it makes the chip wait for a
program over USB instead: take the power away and give it again.

**Without a board:** `bash hub/firmware/host/run.sh` runs the same program on a Mac with a made-up plug, and
`python3 hub/firmware/host/test_hub.py` checks what it lets in, what it refuses and how it takes an update. Only that Mac reaches it;
with `HUB_ADDRESS=<the Mac's address>` in front, real panels on the Wi-Fi do too.

**After changing the program:** raise `VERSION` in `main.cpp` and `HUB_PROGRAM` in `src-tauri/engine/src/hubs.rs`, then `bash hub/build.sh`,
which builds it and puts both files LightUsher carries into `hub/prebuilt`: the program, and what a new board needs before it. Other boards
than the XIAO and the C6 "Super Mini" are updated with PlatformIO.

## One radio for Wi-Fi and Zigbee

The ESP32-C5 has one radio that takes turns. As it comes, Wi-Fi goes first, and on real plugs about one order in five came late or not at
all; with Wi-Fi off, 6 of 1648 did (a night of clicks, 30 Dec 2026). With Zigbee first all the time, lights had their orders in 20 ms, but the hub
missed a third of what Wi-Fi brought; with Zigbee before everything, Wi-Fi dropped out for good. So Zigbee goes first only while something
is on its way to a light (`lightsFirst()`), an order that got lost is sent again, the hub says less over Wi-Fi, and it does not search for a lost
network while a light waits. A repeater has its Wi-Fi off and does not have this trouble.

**That is still not enough:** with Wi-Fi in use, 16 of 166 orders were not confirmed within five seconds. Espressif [says the
same](https://docs.espressif.com/projects/esp-idf/en/latest/esp32c5/api-guides/coexist.html) and advises two chips.

## Two boards: one for Zigbee, one for Wi-Fi

A second, ordinary board does the Wi-Fi, and the hub's own radio is all for the lights. **240 of 240 orders to two plugs were confirmed within a second**
(31 Dec 2026: 120 over the Mac's USB power, 120 on a charger). Tried with a XIAO ESP32-C5 and a 30-pin ESP32 (WROOM-32); with an ESP32-C6 and an
ESP32-C3, 130 of 130, most within 0.1 s (70 on
the Mac's USB power, 60 on a charger).

| Hub (XIAO ESP32-C5) | Wi-Fi board (ESP32, 30 pins) |
|---|---|
| 5V | VIN |
| GND | GND |
| D6 | D27 |
| D7 | D26 |

- The two data wires may be swapped: the Wi-Fi board looks which one speaks.
- One USB cable for both, in the hub. **Never a cable in each while the 5V wire is in.**
- Load the Wi-Fi board first, by itself on the Mac's USB: **Building › Install the Wi-Fi program** (or `pio run -d hub/front -e esp32 -t upload
  --upload-port <port>`). It stores nothing else: the hub tells it the network after each start, and checks everybody who calls.
- What goes over the wires is at the top of `front/src/main.cpp`; how it arrives once and in order, in `link/link.h`. Both boards need programs from
  the same LightUsher: hub 12 and Wi-Fi board 2 do not understand the ones before.
- The hub finds the board by itself and then leaves its own Wi-Fi off. Without one it does both, as before.
- Its Wi-Fi sends with less power (8.5 dBm): right beside the hub, full power drowned the lights' answers.
- **Update hub** in LightUsher updates both over Wi-Fi, the Wi-Fi board first. One that cannot be reached with its new program goes back to the old one
  after three minutes. Tried on real boards (31 Dec 2026): about 70 seconds for the hub, 11 for its Wi-Fi board. Two updates that were broken off half way left
  the old program at work. Set times and lights go on meanwhile (hub program 15): 59 of 63 orders were confirmed during one. UNTESTED: a new program that
  really has to go back.
- When the Wi-Fi board has been silent for a minute, the hub does the Wi-Fi itself until it is back.

**With an ESP32-C6 and an ESP32-C3 "Super Mini"** (the smallest and cheapest pair, both with their antenna on the board; tried since 31 Dec 2026):

| C6 | goes to |
|---|---|
| 5V | C3 5V |
| GND | C3 G |
| 19 | C3 3 |
| 20 | C3 4 |
| 3V3, GND, 6, 7 | the little screen: VCC, GND, SDA, SCL |

Turn the two antennas away from each other. The C6's coloured light blinks blue while something may join, is amber when something is wrong (no network, or the main hub is silent), and dark when
all is well (the blue and the dark seen on a real board). The green light and the C3's red one hang on the power and cannot be switched: a case covers them. Each board gets its program by itself on USB, in LightUsher like any new board (UNTESTED for an
empty C6) or with `pio run -d hub/firmware -e c6mini -t upload` and `pio run -d hub/front -e c3 -t upload`. An empty C3 starts again every few seconds: if the
upload does not catch it, hold its BOOT button while plugging it in. Then **Building**: **Make it a repeater**, **Same Wi-Fi as the panels**, and **Add a switch
or plug** if it says that it is not on the lights' network yet. For the first minutes an answer of a light may not find its way to a new repeater; the light does
what it is asked.

New switches may join without swapping a key of their own with the hub: many plugs never do, and were sent away again after 15 seconds.
What they say is still locked with the network's key.

`HEALTH` says how long a hub has been on, why it last started and how much memory it has left. All commands are at the top of `firmware/src/main.cpp`. Pictures of the screen: build `firmware/preview/main.cpp`.

## A case (drawn, UNTESTED: nothing but the wire test has been printed)

`case/building-hub-case.3mf`: a base and a front cover, 34 x 62 x 16.6 mm, about 24 g of PETG and 1 h 15 min on an A1, no supports.
Four M3 x 10 screws go in from the back. The screen lies on four posts and the cover holds its bare corners; its glass, pins and
ribbon are not touched.

It hangs on two wall screws, 18 mm apart side by side, USB end down: the same keyholes as the touch panels' cases (8 mm round, 4.2 mm
slot, 7 mm of travel). Let the heads stand 2 to 2.5 mm off the wall, plug the USB cable in first, then hang it. Five air slots in each
side stay open when the wall covers those in the back.

![The back, with the two keyholes](case/hub-case-back.png)

![Where the four wires go, seen from the front](case/hub-case-wires.png)

The idea: no jumper wires. Solid 22 AWG wire, still in its jacket, presses into channels in the case, and its bare last 5 to 7 mm
rubs against the pins. `case/wire-test-strip.3mf` (PETG, no supports) finds the channel width that holds a wire by itself: 1.7 to
2.2 mm, each marked. **Result: 1.7 mm** (red PETG Basic on an A1). Its two rows of slots do the same for a bare end and a pin side by side, 1.2 to 1.55 mm: no result yet.

The XIAO ESP32-C5's sizes, read from Seeed's own board file (V1.1). Distances in mm, from the edge opposite USB:

| Part | Size or place |
|---|---|
| Board | 20.96 long, 17.78 wide, 1.21 thick |
| Pins | rows 15.24 apart, 1.27 in from the sides; the first (D6, D7) at 2.79, then one every 2.54 |
| The screen's four | D5 at 5.33 and D4 at 7.87 in one row; 3V3 at 12.95 and GND at 15.49 in the other |
| USB-C | in the middle, 8.95 wide, sticks out about 2.4 |
| Antenna socket | in the middle, 0.2 to 2.9 |
| The two buttons | 0.1 to 2.7, centers 4.2 on each side of the middle |

Seen from the front with USB pointing down, GND and 3V3 are on the left. The screen above it reads GND, VCC, SCL, SDA from left
to right, so no wires cross.

## Not there yet

Hubs that count each other, dimmers and colour.
