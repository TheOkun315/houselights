title: Connecting the lights
group: Setting up
tab:
words: cable, USB, DMX interface, DMXking, Enttec, Art-Net, sACN, network box, no lights, output
---
LightUsher sends the lighting signal through a **DMX interface**: a USB box or a network box.

## USB interface
A DMXking or Enttec Pro connects by itself. Plug it in and watch the status at the top: green with **DMX running**. An Open DMX cable is fine at home, not for services, since lights may go dark when LightUsher stops.

## Choose it yourself
Click the status at the top, or open **Monitor**, and pick under **DMX interface**. For a **Network box, Art-Net** or **Network box, sACN**, type the address. macOS asks once to use the local network: press **Allow**. **Also send to** copies the signal to a second box.

## First time: a five-minute test
1. Quit your other lighting app. Plug in the interface and open LightUsher.
2. On **Monitor**, pick a used channel and press **Hold at full**. That light reacts. From this first press LightUsher controls all channels, so other lights go dark. Press **Return to show**.
3. Press a scene. Check the colours.
4. Unplug the interface for five seconds and plug it back. The lights hold and the status turns green.
5. Press **Panic**. The house lights come on.

## When it does not work
- **No DMX interface:** check the USB cable.
- **Another app is using it:** quit that app. If it still says so, restart the Mac.
- **Nothing at all:** see [When something is wrong](#trouble).

LightUsher cannot see whether a network box receives anything, so check the lights.
