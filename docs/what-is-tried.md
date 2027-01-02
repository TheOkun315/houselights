# What has been tried for real

LightUsher is in beta. It has a large set of automatic tests, but a test is not a room full of lights, so this page says
which parts have met real equipment and which have not yet. **It has not run a live service yet.** Try anything in the second list on your own lights before you
rely on it in a service.

## Tried on real equipment

- A first try on a church's lights, through a DMXking ultraDMX MAX, with a show imported from other light control software.
- Touch panels (4", 2.8" and 2.4") on USB and on Wi-Fi: their buttons, lock PIN, and updates from LightUsher.
- The phone remote on phones, and updating the app from inside the app.

## UNTESTED on real equipment

- MIDI from ProPresenter, following ProPresenter's slides, and MIDI controllers.
- DMX interfaces other than the DMXking: cheap USB cables, Art-Net and sACN have only met simulated ones.
- Effects, **Check the lights**, **Prepare off stage**, the safe look, the house lights' fader and the faders for groups, in a room with people looking.
- The service view, in a real service.
- **Where lights land**, with real lights.
- **Make first scenes…**, on real lights.
- More than one universe.
- The 4" touch panel with an ESP32-32E (LCDwiki E32R40T): its program is built, but it has not been on a real one.
- The building hub: one real board has switched four real Zigbee plugs at home, none in a church. A hub of two boards (Wi-Fi on its own board) switched two plugs 240 times without a miss; one board alone misses about one order in ten while its Wi-Fi is in use. A one-board hub took one update over Wi-Fi. Updates over Wi-Fi work with two boards too, and lights went on switching during one (59 of 63 orders). A second hub switched two plugs 14 times without a miss while the main hub was silent (0.94.0), for two minutes. It then took the main hub's place for good, from a copy hours old: 12 of 12 orders, a power cut in between, and nothing was added again (0.95.0). The button for it changed two real hubs' places and back (0.96.0). A hub of an ESP32-C6 and an ESP32-C3 took the main hub's place the same way and switched real plugs 130 of 130 times, 60 of them on a charger (0.99.1). Set times came on real boards within about a second, also right after a restart, and from the second hub when the main one had just gone silent (0.97.1), each once and with one plug. Wall switches are not tried, nor set times by the sun or over days.
- The hub's own page (0.100.0): on one real hub of two boards the code, the page, the list of networks and the name worked; the login keeps the hub busy for 0.4 seconds. Choosing a Wi-Fi,
  adding lights, both resets and adding the hub to LightUsher were tried with the real programs on a Mac only. Not tried: a real phone on the hub's own little Wi-Fi.
- A dead main hub (31 Dec 2026): with the main one held off for 42 minutes, two repeaters carried out 75 of 75 orders, the slowest in 0.4 seconds, and both set times to the second. Overnight a
  hub of an ESP32-C6 and an ESP32-C3 confirmed 157 of 157 orders, the slowest in 0.2 seconds. Not tried: days without the main hub.
- Two hubs that were both set as the main one (1 Jan 2027): one button on Building kept the right one, and the other came back as a repeater. 32 of 32 orders afterwards, half of them after the update
  to the new program. An empty ESP32-C3 got its program from LightUsher's window. Not tried: an empty C5 or C6.
- The hub's lights in Home Assistant (0.98.0): 128 of 128 orders on two real plugs, through the main hub and through the second one, with LightUsher closed; just after the main hub came back, 33 of 36. Home Assistant ran on the same Mac; not tried on another computer, or over days.
- Home Assistant: a real one with make-believe lights on the same Mac switched four of them at once, within 0.02 seconds. Not tried: one on another computer, real lights, https, days of use.

Tried one of these? Telling us how it went, good or bad, is one of the most useful things you can do. The
[changelog](../CHANGELOG.md) marks each new part UNTESTED until somebody has.
