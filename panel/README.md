## LightUsher program 49: finding the Mac again (26 Dec)

A panel on Wi-Fi keeps the Mac's address. While nobody answers there, it asks the network for LightUsher
(`include/mac.h`, `src-tauri/engine/src/whereis.rs`):

    HOUSELIGHTS?:<panel id>:<32 random hex digits>                                        UDP, port 7704
    HOUSELIGHTS:<web port>:<HMAC-SHA256(panel key, "mac:<those digits>:<the Mac's address>:<web port>")>

Only a LightUsher with the panel key can answer, and only for the address it answers from. If a question to everyone is
not passed on, every address nearby is asked by itself. The address can also be typed on the panel (menu, **Mac's IP**).
`python3 panel/tests/test_mac.py` runs it against a stand-in on a Mac. Tried on a real 2.8" panel: a wrong address typed
on it, and it found the Mac again in 7 seconds; the same on the 4" panel (8 seconds). UNTESTED: a real network that blocks
the question to everyone, and on the 2.4" panel (it runs program 49 on Wi-Fi).

## LightUsher program 48: a room with the Mac off (26 Dec)

A room panel (its buttons are named after lights, `l_00158d0001a2b3c4_1`) switches them through a building hub when LightUsher has not
answered for a few seconds. `include/rooms.h` does the talking, over TCP 7703 with the panel key, in a task of its own (`hubTask`); the
hub's lines are described at the top of `hub/firmware/src/main.cpp`. LightUsher sends `HUBAT:<address>` with a room panel's heartbeat,
and the panel keeps it; it also listens for the hubs' calls. The top bar says **Hub**. `python3 panel/tests/test_rooms.py` runs it
against the hub's real program on a Mac.

## LightUsher program 47: messages from the booth (24 Dec)

With every heartbeat (USB or Wi-Fi) LightUsher sends `MSG:<number><tab><text>` while there is a message for that panel, and
`MSG:` when there is none, so nothing depends on one answer arriving. The panel shows it full screen (`Mode::Note`,
`ui::note`), at full brightness, over whatever was there, its lock and clock included; the frame flashes every 0.6 seconds.
A tap closes it at once and sends `BTN:@seen=<number>`; while LightUsher still sends that number, the panel says so again
every 1.5 seconds. A tap in the first 0.7 seconds is ignored (that finger was on its way to a button), and for 0.4 seconds
after closing no button is pressed. A locked panel goes back to its lock. Numbers grow with the time of day, so a panel never
takes a new message for one it closed. Preview: `k-message-*`.

## LightUsher program 52: the faders of Live (26 Dec)

`@stage` and `@f.<8 hex digits>` (a group; the number comes from its id) are tiles like `@house` below: same sheet, same
`BTN:<tile>=<level>` and `LEVEL:<tile>:<0-100>`, each with its own level (`Button::level`). One sheet is open at a time (`levelTile`).
LightUsher offers them when ticked, while the fader is on Live, to program 52 and later. Preview: `h-faders`, `i-fader-sheet`.
Also: the 4" screen loads its smallest lettering now. Without it, a word too wide for its button crashed the panel (Spanish menu, sideways).
Tried on 27 Dec over USB on a 2.4", a 2.8" and a 4" panel: every tile, its sheet, the levels it sends and a refused press, with test presses
sent over USB (not a finger), Stage lights also in the layout LightUsher sent; and the Spanish menu on the 4" lying sideways.
Program 53: no second sheet opens while a press is on its way (tried on the same three boards), and LightUsher gives two groups with the same
number different tiles.

## LightUsher program 46: the house lights (24 Dec)

A tile with the id `@house` opens a sheet over the buttons (`Mode::House`, `ui::houseSheet`) with 0, 25, 50, 75 and 100.
A tap there sends `BTN:@house=<level>` over USB, or the same id to `/api/panel/press` over Wi-Fi; the answer names the
tile (`ACK:@house` or `ERR:@house:<reason>`). LightUsher sends `LEVEL:@house:<0-100>` with every heartbeat: where the
house lights are set, or going. The tile shows that number where its icon would be, or after its name on a low, wide
tile, and as a strip along the bottom. The panel ignores `LEVEL` while a tap is on its way, so the number never jumps
back. The sheet closes six seconds after the last touch, with a tap above it, or with **Close** (upright screens only).
LightUsher offers the tile only when it was ticked, the show has house lights, and the panel runs 46 or later. Drawn in
the preview as `h-house-*`, `i-house-*` and `j-house-of-*`, for all sizes, in English and Spanish.

On all five home panels since 24 Dec, by Wi-Fi update. The level was changed every second for 45 seconds on a 2.4", a
2.8" and a 4" panel without one missed ping, so redrawing the tile neither crashes nor stalls them. Then all
five levels were tapped on a 2.4" (lying down) and a 2.8" (upright) with `tests/bench.py`: each reached LightUsher over
Wi-Fi; closing (the Close key, a tap above, six seconds) works, a tap within half a second of opening is ignored, and
without LightUsher the sheet does not open. The taps were sent by USB, so a finger on the glass is the one thing left.

## LightUsher program 44: Blackout and Panic breathe red (24 Dec)

A lit `@blackout` or `@panic` (LightUsher now lights `@panic` while Panic's look is on) is drawn on a red tile that
breathes from 18% to 100% red over 2.4 seconds; `breathe()` in main.cpp redraws only those buttons, ten times a
second, on the page shown. Panic also fills the top bar ("Panic is on" / "En uso: Pánico"). Preview: `g-on-breath-in`
and `g-on-breath-out`.

## LightUsher program 43: Find this panel, and the ear's level (23 Dec)

`FIND:1` (over USB to one device, or once to one chip id in its next Wi-Fi answer) flashes the screen white and blue
at full brightness for five seconds with "Here" ("Aquí") and the panel's name; a touch ends it without pressing a
button, and the light sensor is not read meanwhile. While the 4" panel's ear runs, `ear::level()` (0 to 5, 9 dB a step
from -54 dBFS, or -1 when not listening) drives five small bars in the top bar beside the link dot, redrawn on their
own about eight times a second (`ui::earMeter`). Drawn in the preview as `f-listening` and `f-listening-loud`.

## LightUsher program 42: the 2.8" panel dims in the dark (23 Dec)

The 2.8" board's LDR (GPIO 34, read at 0 dB attenuation) is read every quarter second and smoothed over a few seconds;
the backlight goes from the show's brightness in a lit room down to a third of it in the dark (`LIGHT_LIT` and
`LIGHT_DARK` in `board.h`: 0 measured in a lit room, the dark end a typical figure, UNTESTED). LightUsher sends
`DIM:0` or `DIM:1` with each heartbeat (the panel's own default is on). Over USB the panel prints
`#light raw=… dark=… level=…` every ten seconds, to measure a sensor: cover it and read the raw value.

## LightUsher program 41: Wi-Fi signal and the next cue (23 Dec)

Over Wi-Fi a panel adds `&rssi=<dBm>` to each `GET /api/panel`, so Remote can say whether its signal is strong, fair or
weak (from -67 and -75 dBm) and **Ready for service?** can name weak ones. A panel with a GO button gets
`NEXT:<name>\t<note>` (or `NEXT:` at the end of the list) with every heartbeat, over USB and Wi-Fi, and its top bar
shows "Next: <name> - <note>" in place of the show's name ("Siguiente:" and "Fin de la lista" in Spanish). Drawn in the
preview as `e-next-cue`.

## LightUsher program 40: the 4" panel's ear (every panel's program from 0.19.10; UNTESTED with a band)

Built into the 4" program (`PANEL_EAR=1` in the `es3c40p` build); the 2.8" and 2.4" programs are as in 39.
The panel's own microphone becomes Follow's ear: when LightUsher sends `EAR:1` (at least every five seconds), the
panel starts its ES8311 codec, reads the microphone over I2S at 16 kHz and sends `EAR:<count>:<gain>:<hex>` lines, 50
pairs of half-decibel figures (how sharply the sound changes, how loud it is) every half second, over USB or posted to
`/api/panel/ear` over Wi-Fi. Never sound. It steps its gain down when the sound clips and up after two quiet seconds,
and powers the microphone down five seconds after LightUsher stops asking. Wiring from an earlier project's tests on
the same board (the maker's table swaps the microphone and speaker data pins): codec at 0x18 on the touch chip's I2C bus
(16/15), MCLK 4, BCLK 5, WS 7, microphone data in on 6; the speaker amplifier (1) stays off. The engine side is
`src-tauri/engine/src/ear.rs`.

Tried on the Backstage panel by USB (23 Dec): the board's microphone is quiet. At full gain (42 dB) a quiet room reads
about -57 dB and a song from a laptop's speakers nearby only a few decibels more, yet its beat is clear; so LightUsher
reads the figures as if at full gain and judges by the beat, not the loudness (see `FollowCore::for_panel`). Recordings
of that try are engine tests (`src-tauri/engine/tests/data/panel-ear-*.txt`).

Checked against the Chat bot project's microphone guide for this board (23 Dec), which comes from firmware that has run
on its 4" boards for months: the same pins, left slot, unmuted data ports and 42 dB gain. Two differences, kept on
purpose: it adds +12 dB of digital volume (0x17 = 0xD7), which only scales the figures and does not lift music above
the noise, and it starts MCLK (the I2S channel) before setting up the codec, while ear.h sets up the codec first and
starts the channel in its task. From 0.19.10 the ear does both, as the guide says (the I2S
channel, and so MCLK, stays on once started). The guide also places the microphone's hole on
the board's left strip by the "MIC" marking, about 13 mm from the edge: a case must leave it open, or the ear hears far
less.

## LightUsher program 39: the program every panel runs (23 Dec)

Fixes from ChatGPT's seventh review, and the base for everything below. On all five working panels since 23 Dec.

## LightUsher program 38: the settings page in Spanish (UNTESTED on a real panel)

The panel's settings web page (and its Wi-Fi rescue page) swaps its words in the browser when the phone's language is
Spanish; the panel's text replies are translated the same way. The menu's Wi-Fi lines follow the panel's language.
The Lightkey helper sends `LANG:` too, from `"language"` in `config.json`.

## LightUsher program 37: the panel's words in Spanish (UNTESTED on a real panel)

LightUsher sends `LANG:<en|es>` with every heartbeat (USB and Wi-Fi). Program 37 draws its own words in that language
(`include/words.h`: Tap again, the top bar, the swipe-up menu, Settings, the PIN pad, the lock screen's date, problems
with a press, updates) and keeps it for the next start-up. Button names come from the show and are not translated; for a
program-37 panel in Spanish, LightUsher names the Panic button **Pánico**. Older programs ignore the line and stay in
English. `PANEL_LANG=es preview/render.sh sample` draws the Spanish screens on the Mac; all fit on 320×240 and 240×320.

## LightUsher program 36 (after-sunday, UNTESTED on a real panel)

LightUsher supplies Blackout and Panic first, then scene buttons. Automatic keeps 8 house / 12 booth buttons total;
Choose buttons can tick or untick either action. Both count toward 36. Programs before 36 receive scenes only.
Blackout-on and Panic arm on one tap, then act on a second tap of the same button on that panel within 3 seconds.
Blackout-off is immediate. The amber **Tap again** prompt expires after 3 seconds. Blackout is lit while on; since
program 44 Panic is lit too until the look changes, and both breathe red (program 45: "Tap to undo"). USB and Wi-Fi share confirmation by chip id (otherwise the connection address).

Protocol addition: `ARM:<id>` means no action yet; display the confirmation prompt for 3 seconds. `ACK:<id>` means
LightUsher completed the action before its deadline, and `ERR:<id>:<reason>` means it failed. Reserved ids are
`@blackout` and `@panic`; scene wire ids never start with `@`. Normal `STATE:<id>:<0|1>` lines report their lit state.

The factory layout now contains only **Blackout** and **Panic**, with no church scene names. These factory buttons
are unassigned until LightUsher supplies its layout. The separate Lightkey helper keeps its conventional ids
(`blackout`, `panic`) and has no LightUsher Panic or confirmation support; configure its OSC messages explicitly
if using that separate mode. No guessed Lightkey commands ship in the default config.

Rebuild all four board programs and bundled images before release. Verify USB/Wi-Fi confirmation, expiration,
independent panels, blackout recovery, touch response and the watchdog on real boards. No hardware validation has
been performed for this change.

> **In LightUsher:** this is the touch panel project, copied from the church's SD card on 21 Dec 2026 (the card's copy
> stays untouched in `reference/sd-card`). LightUsher drives the panels itself over USB (`src-tauri/engine/src/panel.rs`),
> speaking the same protocol as `helper/helper.py`, and fills the buttons from the open show. This helper is still the
> way to use a panel with **Lightkey**. Lightkey's manual (`lightkey-docs/`) was left out; it is in `reference/sd-card`.

# Lightkey touch panels

Two small touch screens, a 4" and a 2.8", with buttons for the church lights. Tap a button and Lightkey changes the
lights in the background; ProPresenter stays in front. Only one is needed: they work the same and can be swapped at any time.

![The 4-inch panel](screens-4inch.png)
![The 2.8-inch panel](screens-2.8inch.png)

How it works: **panel → USB cable → helper on the Mac → Lightkey**. The helper is a small program with no window that
starts by itself when you log in.

| At the top of the screen | Meaning |
|---|---|
| Green dot, "Ready" | The panel, the helper and Lightkey are all there. |
| Amber dot, "Lightkey is not open" | Open Lightkey, or turn on its OSC setting (below). |
| Red dot, "Not connected" | The cable is out, or the helper is not installed or not running. |

A tap shows a check mark when the message has gone to Lightkey, and **Not sent** in red when it has not. The button that
stays lit is the last one pressed in its group. The panel cannot ask Lightkey what is really on, so a change made in
Lightkey itself does not show here. If a cue's name is wrong, Lightkey ignores the message: try every button once after
setting up.

**Blackout** is on/off. It pulls Lightkey's Master Dimmer to 0, and the top bar turns red until you tap it again, which
puts the Master Dimmer at 100%. Other buttons still work during a blackout, but you will not see them until you undo it.

## Set up the church Mac

Copy this whole folder from the card to the Mac, for example into your home folder.

### 1. Lightkey

1. **Lightkey > Settings > External Control**: make sure **Enable OSC** is ticked.
2. In the Live view you need cues with exactly these names (capital letters matter):
   `House Full`, `House 50`, `Walk-in`, `Worship`, `Sermon`. Or keep your own names and
   [change the buttons](#change-what-a-button-does) instead.
3. **Attach the buttons that replace each other.** In Lightkey's Live view, drag House Full and House 50
   together until their borders touch. Do the same with Walk-in, Worship and Sermon, and give each group the same fade time. Only one button in an attached group can be on, so tapping Worship turns Walk-in
   off. Without this, the cues pile up.

### 2. The helper

1. Open **Terminal** (press Command-Space, type `Terminal`, press Return).
2. Type `bash` and a space, drag the file `install.sh` from the `helper` folder into the window, and press Return.
3. If it says this Mac has no Python 3, install it from the link it shows, then do step 2 again.
4. It should end with **Done. The helper is running**.

### 3. The panel

Plug in the one you want to use. The 2.8" needs a **USB-A to USB-C cable** that carries data (a C-to-C cable may not power it). If the Mac
asks to allow the accessory, click **Allow**. The dot turns green within about 5 seconds.

### 4. Try every button

In Lightkey open **Window > External Control Log** and click **OSC**, then tap each button. The log shows what arrived and
whether Lightkey understood it. It only records while its window is open.

## Change the buttons

Names, order, icons, colors and what they do are all in one file. No flashing and no restart: save it, and the panels
change within a second or two. In Terminal on the church Mac:

```bash
open -e "$HOME/Library/Application Support/LightkeyPanel/config.json"
```

Each line is one button, in the order they are on the screen:

```
{ "id": "worship", "label": "Worship", "icon": "music", "color": "purple", "group": "look", "send": "/live/selected/cue/Worship/activate" },
```

- **send** is the message for Lightkey. **Let Lightkey write it for you:** Control-click the cue or preset in Lightkey,
  choose **External Control > Copy OSC Address**, and paste it between the quotes.
  - Write spaces in names as `_`: the cue "Front Lights" is `Front_Lights`.
  - `selected` means the Live page that is showing. If you switch pages during a service, put the page's name there
    instead, for example `/live/Main_Page/cue/Worship/activate`.
  - A number at the end is the fade time in seconds: `/live/selected/cue/Worship/activate 3`.
  - A preset: `/palette/Group_Name/Preset_Name/activate`. The Master Dimmer at 40%: `/output/master 0.4`.
  - Several messages from one button: `["/first/message", "/second/message"]`.
- **send_off** makes an on/off button, like Blackout. It is sent on the second tap.
- **label** is the name on the screen. About 10 letters fit on one line.
- **icon** is a name from the picture below. **color** is amber, orange, red, pink, purple, blue, teal, green, grey or
  white, or a code like `#FF8800`.
- **group**: buttons with the same group light up one at a time.
- **id** must be different for every button: small letters, numbers and `_`.
- There can be up to 12 buttons. Every line except the last ends with a comma.

At the top of the file, `title` is the text in the corner, `brightness` goes from 1 to 100, and `upside_down` can be
`true` if the cable should come out of the other side.

**On the panel itself** (program version 5, easier in 10): swipe up from the bottom of the screen, or hold the top bar for a second, for a menu that shows the connection and
Wi-Fi, with **Settings**. There each panel can be set to **Landscape** (on a desk) or **Portrait** (on a wall, with the
4" board's USB port at the bottom), and **Upside down**. A panel keeps these in its own memory, whatever the show says.
Version 7 adds a **PIN lock** (4 digits, chosen on the panel) and **Lock** after some minutes without a touch, and
**Lock** in the menu. Locked, the screen is a dimmed clock (the time comes from LightUsher); a touch asks for the PIN,
or without one brings the buttons back with taps ignored for 2 seconds.

With Wi-Fi set up from LightUsher (version 6 and later), the same settings are on a page at the panel's address
(LightUsher shows it under **Remote > Touch panel**), behind the web remote's PIN.

![Icons](icons.png)

If you made a typing mistake, the panels keep the last good version and the helper's log says what is wrong. To check the file and see every button:

```bash
python3 "$HOME/Library/Application Support/LightkeyPanel/helper.py" --check
```

To press a button without the panel:

```bash
python3 "$HOME/Library/Application Support/LightkeyPanel/helper.py" --send worship
```

## If something is wrong

| What you see | What to do |
|---|---|
| Screen stays dark | Use a USB-A to USB-C cable, or a different charger or port. |
| "Not connected" or "No connection to the Mac" | Unplug and replug the cable. Try another cable: charge-only ones look the same. Run `install.sh` again. |
| "Lightkey is not open", but it is | Lightkey > Settings > External Control > Enable OSC. The port must be 21600. |
| "Nothing assigned yet" | That button's `send` is empty in `config.json` (Spare's is, on purpose). |
| "Sent", but the lights do not change | Look in the External Control Log. Usually the cue's name is different, or another Live page is showing. Also check that Blackout is off. |
| Blackout needs two taps | Someone moved the Master Dimmer in Lightkey, so the panel's idea of it was out of date. |
| Garbled or frozen screen | Unplug it and plug it back in. If it stays, plug in only that panel and run `bash flash.sh`. |
| Taps land in the wrong place | See HARDWARE.md, "Good to know". |

The helper's log (what was pressed, and every problem):

```bash
open "$HOME/Library/Logs/LightkeyPanel/helper.log"
```

## Remove it

`bash uninstall.sh` in the `helper` folder stops the helper and keeps your buttons. Add ` --all` to delete those too.

## Flashing

Both panels are already flashed. If one ever needs it again, plug in only that one and run `bash flash.sh` (with several plugged in, add `--port` and its port). It finds out
which board it is. The first time on a Mac it downloads a small tool, so it needs internet.

## Optional: Wi-Fi backup

Off, and not in the ready-made programs. With it, a panel sends straight to Lightkey over Wi-Fi whenever the helper is
not answering. Copy `firmware/include/wifi_secrets.example.h` to `wifi_secrets.h`, fill in the Wi-Fi and the Mac's
address, and run `bash flash.sh --wifi`. "Sent" cannot be confirmed in this mode, and the panel then contains the Wi-Fi
password. Not tested on real hardware.

## For developers

Start with [HARDWARE.md](HARDWARE.md).

- `python3 tests/test_panel.py` runs the helper against fake panels and a real OSC listener.
- `python3 tests/test_mac.py` has a panel look for a Mac whose address changed (LightUsher panels).
- `python3 helper/fake_lightkey.py` prints incoming OSC when Lightkey is not installed.
- `firmware/preview/render.sh` draws the real screens on the Mac.
- `firmware/tools/make_fonts.py` makes the fonts and icons. A new icon subset comes from
  `https://fonts.googleapis.com/css2?family=Material+Symbols+Rounded:opsz,wght,FILL,GRAD@48,500,1,0&icon_names=…`
  (names in alphabetical order, separated by commas). Add new names to `ICONS` in `helper.py` too.
- OSC addresses are from the Lightkey User Guide (December 2026 edition), chapter External control, pages 306-319.
- Typeface: Inter (SIL Open Font License). Icons: Material Symbols (Apache License 2.0).
