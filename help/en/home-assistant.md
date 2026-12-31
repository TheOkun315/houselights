title: Home Assistant
group: Connections
tab:
words: smart home, HA, automation, integration, access token
---
Home Assistant and LightUsher can work together in two directions. This is for the person who looks after the building's lights.

## Home Assistant's lights in LightUsher
1. On **Building**, press **Connect Home Assistant**.
2. Type the **Address of Home Assistant** and an **Access token**. In Home Assistant, open your profile, then Security, and create a long-lived access token.
3. Press **Connect**, then **Choose lights…**.

The token stays on this Mac. LightUsher's set times do not switch these lights; set them in Home Assistant.

## The hub's lights in Home Assistant
This works even with the Mac off.
1. Update the hubs on **Building**.
2. Put the LightUsher add-on folder into Home Assistant's `custom_components` and restart it.
3. In LightUsher press **Copy the code for Home Assistant**.
4. In Home Assistant, open **Settings › Devices & services › Add integration**, choose **LightUsher building hub** and paste the code.

The add-on is at https://lightusher.com/lightusher-home-assistant.zip.

## When it does not work
- **Home Assistant is not reached:** check the address, and that both are on the same network.
- **Access token not accepted:** make a new one.
- **A light shows unavailable:** it is not answering, or the main hub is being replaced by a repeater.

Keep the code to yourself: it can switch these lights.
