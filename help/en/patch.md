title: Patch: adding lights and addresses
group: Setting up
tab: Patch
words: address, DMX, add light, fixture, channels, universe, house light, device type, import
---
**Patch** says which light sits at which DMX address. An address is the starting channel number set on the light itself. This is where you add a light.

## Add a light
1. Choose the **Device type**: search by maker or model, and pick the mode set on the light.
2. Type a **Name**, **How many** if there are several, and the **First address**.
3. Press **Add**. The channels it takes light up on the grid.

Drag a light on the grid to change its address. That changes LightUsher only: the light itself must show the same number.

## The other parts
- **House light:** tick it for the lights over the seats. **Panic** turns these on. With none ticked, Panic turns on every light.
- **Master:** unticked lights ignore **Master** and **Blackout**.
- **Line up** places ticked lights one after another from the address you type.
- Clicking a light's device type puts another model in its place and keeps its scenes.
- **Universes…** allows more than 512 channels.
- **Import lights…** brings lights from another app or show.

Do not change addresses during a service.

## When it does not work
- **The wrong light reacts:** compare the address on the light with the one in Patch.
- **Light not found in the search:** make it in [Devices](#devices).
- **Lights share channels** (red stripes): give one of them a free address.
- **You cannot type:** editing is locked. Press the padlock and choose **Unlock editing**.
