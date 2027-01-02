title: Building hub
group: Setting up
tab:
words: Zigbee hub, ESP32, repeater, range, wifi board, pairing, install hub
---
A **hub** is a small board that switches the building's ordinary lights through Zigbee plugs and switches. It needs the Mac only once; after that it runs on any USB charger.

## Set up a hub
1. Turn on **Building lights (Zigbee)** under **LightUsher › Settings…**.
2. Plug the board (an ESP32-C5) into the Mac with a USB cable.
3. On **Building**, press **Install the hub program**.
4. Give it a **Hub's name**, then press **Same Wi-Fi as the panels** or **Set up Wi-Fi…**, then **Join**.
5. When it says it is ready, unplug it and hang it where there is power.

The first hub is the main one. Extra ones are repeaters that carry its signal further. A repeater with Wi-Fi takes over if the main hub fails.

## Keep it up to date
**Update hub** sends a new program over Wi-Fi.

## Add a switch without the Mac
Hold the small BOOT button on the main hub's board for a second. For two minutes a switch or plug in pairing mode can join. Hold it again to stop.

## Without LightUsher: the hub's own page
1. Press the small BOOT button on the hub's board briefly. Its screen shows a code.
2. A new hub also opens its own little Wi-Fi network; the screen shows its name, and the code is its password. Join it with your phone. A hub that is already on your Wi-Fi shows an address: open that in a browser.
3. On the page, choose the Wi-Fi network, add and name lights, and allow or disconnect LightUsher and Home Assistant. Both can use the hub at the same time.

The code is good for ten minutes. To add such a hub to LightUsher, open **Building**: it is listed there. Type a code and press **Add this hub**.

## Two ways to start over
- **Forget Wi-Fi and apps** on the hub's page keeps the lights and their names.
- **Erase everything** on that page also forgets every light. You confirm it by holding the hub's button for 3 seconds. Without the page: hold the button for 10 seconds, let go, and hold it once more for 3 seconds.

## If two hubs are both the main hub
Lights listen to only one main hub. When LightUsher sees two, it says so on Building. Press **Keep this one** on the hub your lights answer. The other becomes a repeater.

## If the main hub is broken
Press **Make it the main hub** on a repeater. It takes the old one's lights and set times.

## When it does not work
- **Not answering:** no power or no Wi-Fi.
- **Plugged in, but not answering over USB:** unplug it and plug it in again, or use **Install the hub program again**.
- **A light answers slowly:** hang a repeater between the hub and the light.
- **A hub says "Not on the lights' network yet":** press **Add a switch or plug**, and it joins by itself.
- **The network is not found:** the hub must be on the same network as the Mac; a guest network usually keeps devices apart.

Never put exit signs or emergency lights on a hub.
