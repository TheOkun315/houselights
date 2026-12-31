title: Devices: making a light type
group: Setting up
tab: Devices
words: fixture profile, custom light, channels, manual, library, not found, model
---
**Devices** is where you make a light type that the built-in library does not have. Most volunteers running a show never need it. The library has many lights and works without internet.

## Make a light type
1. Find the light's manual. It has a list of channels for each mode.
2. Press **New device**, or find a similar one and press **Make an editable copy**.
3. Type the maker and name, then press **Add channel** for each channel, in the order of the manual.
4. For each channel, give its **Channel name**, **Role** and **Value when idle**. A channel that fine-tunes another is set under **Fine part of**.
5. Press **Save**, then add the light in [Patch](#patch).

**Import file…** reads an Open Fixture Library file.

The value when idle is where a light rests while no scene sets it.

## When it does not work
- **A row is marked:** a channel has no name, a name is used twice, or a fine channel has no coarse channel. Fix it before saving.
- **A built-in type will not change:** that is on purpose. Make an editable copy first.
- **The light does the wrong thing:** check that the mode on the light itself matches the mode you chose, and the order of the channels.
- **You cannot edit:** the padlock at the top is closed. Press it and choose **Unlock editing**.

If a light is missing or behaves oddly during a service, write down which one and tell the person who looks after the lights. Do not change its type mid-service.
