# The hub's lights in Home Assistant

LightUsher's building hubs switch Zigbee wall switches, plugs and bulbs. With this add-on (a "custom integration") Home Assistant can switch the same lights
and shows how they are, **also with the Mac off**. The lights stay on the hub; nothing is paired again, and no MQTT broker is needed.

*UNTESTED outside our own house:* tried on 31 Dec 2026 with Home Assistant 2026.12 on a Mac, two real hubs and two real plugs (see below).

## Putting it in

1. **Update the hubs** in LightUsher (hub program 19 or newer), under **Building › Hubs**.
2. **Get the add-on:** [lightusher-home-assistant.zip](https://lightusher.com/lightusher-home-assistant.zip), or the folder `custom_components/lightusher` from here.
3. Put the folder `lightusher` into the folder `custom_components` beside Home Assistant's `configuration.yaml` (make that folder if there is none; the add-ons "Samba share"
   or "File editor" of Home Assistant get you there), and restart Home Assistant.
4. In LightUsher, open **Building** and press **Copy the code for Home Assistant**.
5. In Home Assistant: **Settings › Devices & services › Add integration**, choose **LightUsher building hub**, and paste the code.

The lights appear with the names and rooms they have in LightUsher. After new names or hubs, copy the code again and choose **Reconfigure** in the
menu beside the integration. The room is taken over only when a light is new; after that you move it in Home Assistant. A light that is added to the hub later appears
by itself, only without its name.

## Good to know

- **What the code can do:** switch these lights and see how they are. It cannot add or remove lights, change set times, update a hub or touch the stage lights. It holds a key
  that is worked out from the hubs' own key; nobody can get back from it to that one. Still, keep it to yourself. What travels between Home Assistant and a hub is not
  encrypted, as between LightUsher and a hub: it belongs on the building's own network, not on one for guests.
- **Taking it back:** only by giving the hubs another key. Removing the integration in Home Assistant forgets the code there.
- **On and off only.** A light shows what it has said itself. When it does not answer, Home Assistant says so.
- **With a second hub on Wi-Fi** the lights go on working when the main hub fails. They show as unavailable for up to a minute until it stands in.
- **LightUsher does not offer these lights** under **Building › Home Assistant › Choose lights…**: it has them already.
- Home Assistant has to reach the hubs directly: the same network, TCP port 7703. It learns a hub's new address from what the hubs say on UDP 7703, when that port is free.
- To start afresh with Home Assistant and no LightUsher at all, a Zigbee stick and Home Assistant's own Zigbee is the simpler way.

## What was tried (31 Dec 2026)

With LightUsher closed, lamps on two real plugs: 80 of 80 orders with both hubs there, most within 0.2 s; with the main hub's radio off the second hub took over after 38 to 59 seconds, and
48 of 48 were done; after a restart of Home Assistant everything came back by itself. Once 3 of 12 orders to a far plug were lost
in the first half minute after the main hub came back: since then a light that does not answer within 2.5 seconds is asked through the other hub too. NOT tried: Home Assistant
on another computer or in its own box, more than four lights, days of use.

`python3 hub/home-assistant/test_hub_client.py` tries the part that talks to the hubs with the real hub program on a Mac, without Home Assistant.
