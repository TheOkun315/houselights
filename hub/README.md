# Building hub

An ESP32-C5 that speaks Zigbee to wall switches and bulbs around the building, for LightUsher. **First run on a real
XIAO ESP32-C5 on 29 Dec 2026:** it starts, starts its Zigbee network, opens pairing, keeps its name over restarts, shows its
screen, and gets its Wi-Fi from LightUsher over the cable; unplugged and on a charger it was back within 40 seconds. UNTESTED: a real switch or
plug, an update over Wi-Fi, and a second hub. It has run on a Mac with a made-up plug (below).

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

1. Put the program on it (step 1 below), and leave it plugged in with LightUsher open.
2. **Remote › Zigbee hubs › Set up hubs and rooms…** (also on **Live**, under **Rooms**), under **Hubs**: give it a name, then **Same Wi-Fi as the panels** or **Set up Wi-Fi…**.
3. When it says **ready on** your network, unplug it and hang it up. LightUsher finds it again within seconds, also when its
   address changes. **Not answering** means that it has no power or no Wi-Fi.

- **Updates** come over Wi-Fi: **Update hub** in the same place. A hub that nobody can reach within three minutes of an update goes
  back to its old program by itself, and so does one whose new program cannot start Zigbee.
- **The first hub is the main one.** Press **Make it a helper** on every other one: it joins the main hub and carries its signal
  further.
- **Only this LightUsher can use it.** Both prove a key to each other, which goes to the hub over the cable and never over Wi-Fi.
  For another Mac, or another network, plug the hub in there once.
- It has to be on the same network as the Mac, and a guest network usually keeps devices apart.
- **Keep the key to the church's own panels and Mac.** Any device that has the building's key can switch every light.
- **After a power cut** with no internet and the Mac off, set times wait until the hub learns the time.
- **Sunrise and sunset:** a set time can follow the sun, up to 120 minutes before or after. The main hub works out each day's
  times itself from the building's coordinates, also with the Mac off; it needs hub program 7. UNTESTED on a real board.
- **A helper does not replace the main hub.** That a helper can take over for a missing one is not proven (UNTESTED).

## Trying the first one with a wall switch

1. `pio run -d hub/firmware -e xiao -t upload` (16 MB boards: `-e c5-16mb`, 4 MB: `-e c5`), with only the C5 plugged in.
   LightUsher leaves a hub alone.
2. Open it at 115200 (`pio device monitor -d hub/firmware`) and type `PAIR:120`.
3. Hold the switch's button until its light blinks. `LIGHT:<address>:<endpoint>:?` means it has joined.
4. `SET:<address>:<endpoint>:on`, then `off`. The hub repeats what the switch answers.
5. Press the switch by hand. The hub should say so within 20 seconds, or at once if the switch reports by itself.
6. Unplug the hub and plug it in again: `LIGHTS` should still list the switch, and `SET` should still work.

7. Set times: in **Set up hubs and rooms… › Set times**, let the switch go on two minutes from now, close LightUsher and wait. Then once more
   with the hub's plug pulled for a few seconds first: with internet it finds the time again by itself.

With LightUsher open instead: the hub shows up on **Live** under **Rooms**, and **Set up hubs and rooms… › Add a switch or plug** does step 2.

**Without a board:** `bash hub/firmware/host/run.sh` runs the same program on a Mac with a made-up plug, and
`python3 hub/firmware/host/test_hub.py` checks what it lets in, what it refuses and how it takes an update. Only that Mac reaches it;
with `HUB_ADDRESS=<the Mac's address>` in front, real panels on the Wi-Fi do too.

**After changing the program:** raise `VERSION` in `main.cpp` and `HUB_PROGRAM` in `src-tauri/engine/src/hubs.rs`, build `xiao`, and copy
`.pio/build/xiao/firmware.bin` to `hub/prebuilt/xiao-update.bin`. LightUsher carries that file. Other boards are updated over USB.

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
