# LightUsher

Stage and house lights for churches, run from a Mac, touch panels on the wall, or a phone. Free, and made for volunteers.

**[Website and download](https://lightusher.com/)** ·
[Step-by-step tutorial](https://lightusher.com/tutorial.html) ·
[Try the phone remote](https://lightusher.com/practice/) (nothing to install) ·
[En español](https://lightusher.com/index-es.html)

![LightUsher during a made-up service: the stage, the scenes and the cue list](site/img/live.jpg)

Version 0.101.0 Beta; touch panel program 54. See [CHANGELOG.md](CHANGELOG.md) for what changed in each version. Before 1.0 the app is in beta; after that, 1.0.x is for fixes, 1.x adds features, and 2.0 is for a show file conversion. The panels have their own program number.

A Mac app that controls DMX stage lights through a DMXking ultraDMX MAX, or through other DMX interfaces (see [below](#other-dmx-interfaces)). It keeps running in the background while ProPresenter is in front, and takes button presses from the touch panel.

**It has not run a live service yet.** It was first tried on a church's lights in December 2026, through the DMXking, with a show imported from other light control software. Some parts have only been tried with a simulated interface so far: [what has been tried](docs/what-is-tried.md) lists which. Finish the [five-minute test](#first-time-at-church-five-minute-test) before relying on it in a service.

## Install

Works on Macs with Apple Silicon, from the first M1 with 8 GB, with macOS 13.3 or later.

1. Get `LightUsher.zip` from [the website](https://lightusher.com/) and double-click it. A folder opens with the app, example shows and printed guides.
2. Drag the **LightUsher** app into **Applications**.
3. Open it. The app is not registered with Apple, so macOS may refuse the first time. If it does: open **System Settings > Privacy & Security**, scroll down, and press **Open Anyway** next to LightUsher. You only do this once.

**On several Macs, from a flash drive:** copy `LightUsher.zip` and your show files onto the drive. On each Mac, double-click the zip, drag **LightUsher** into **Applications**, open it (with **Open Anyway** the first time, as above), then use **File > Open Show…** and pick your show. A show file holds the phone remote's PIN, so keep it off the web. Everything a touch panel needs is inside the app as well (see [Connect the touch panel](#connect-the-touch-panel)).

Quit your other lighting app before opening LightUsher. Only one program can use the DMX interface at a time. If LightUsher still says another app is using it, restart the Mac. Some lighting apps leave a helper program (`olad`) running.

## Set up your lights

1. **Patch:** press the device type, search for your light by maker or model, and pick the mode that is set on the light itself. Enter its DMX address and press **Add**. Drag lights on the grid to move them. To move several together, tick them in the list (or Shift-click them on the grid) and drag any one of them. **Line up** puts the ticked lights one after another from the address you type.
   - The search covers about 650 lights from the [Open Fixture Library](https://open-fixture-library.org) and works without internet. It updates itself weekly. Lights already in your show never change.
   - Light not there? Make it in **Devices** from the channel list in its manual. The heading shows the type's name, channel count, how many lights use it, and whether it is built in or belongs to this show. **Save** stays in view while you scroll. A clashing channel name or a fine channel without its coarse channel is marked on its row; fix it before saving. An unfinished design stays when you switch screens, and LightUsher asks before putting it aside.
   - Give lights a **description** of up to 80 characters, like "Pulpit wash", when their names come from an old numbering. Type it in Patch, or on Stage under the light's name when one light is selected. **Descriptions** on Stage shows them on the plan.
   - Tick **House light** for the lights the **Panic** button should turn on. If you tick none, Panic turns on every light.
2. **Stage:** press **Arrange stage** and drag the lights to where they hang. Select lights to choose their symbol: **PAR**, **Small can**, **Bar**, **Strip**, **Moving head**, **Profile spot** or **Dots**. For **Dots**, set **Across** and **Down** to show the area one light covers. **Draw it again** adds another drawing of the same light (up to 100 places); **Remove a copy** removes one. In **Arrange stage** every copy is picked by itself: click one, Shift-click more or draw a box around them, also of several lights, and drag any of them to move just those together, keeping their distances. The light itself, the one with the description, brings all its copies along; click it again, or draw the box again, and you have only what you touched. A double-click on a copy picks the whole light too, and a group's button all drawings of its lights. **Draw these 10 again** (⌘D) draws what is picked once more in the same arrangement, below it or where there is room, already picked so that you can drag it into place; **Remove 10 copies** takes the picked ones away. The arrow keys move what is picked, or an object, by a small step, with Shift by a bigger one. Bars, strips and spots can also stand up on the plan. New and imported lights get a symbol from their device type's name. Bars show one lens per section. Every symbol lights up in the colour and brightness the light has right now.
   - **From above or from the front:** a switch on Stage and Live. Left and right are the same in both; from above you set how far back a light hangs, from the front how high (floor lights at the bottom).
   - **Where lights land** (a button on Stage, in the view from above) lets you pull a spot out of a light and let it go where its light falls; Stage and Live then show it as a soft pool in the light's colour, and a phone can mark it during **Check the lights**. Nothing it changes is sent to the lights. **UNTESTED with real lights.**
3. **Stage:** click lights or a group, set brightness, colour and position, then press **Record scene**. Record only the selected lights if the scene should leave the others alone.
   - **A starting set:** with lights in Patch and no scenes yet, **Make first scenes…** on **Live** (later beside **New scene** under **Edit buttons**) makes up to five scenes: walk in, worship, prayer, message and walk out. The lights do not change until you press one. **UNTESTED on real lights.**
   - **Prepare off stage** (top of Stage) lets you make or mend a scene during a service without anybody seeing it. The lights keep their look, the plan gets a dashed frame, and brightness, colour, position and presets change only the picture. **Start from…** begins again from the stage as it is or from a scene. **Record scene** and **Update scene** save the prepared look. **Put on stage** fades the lights to it in two seconds (**Look before** takes that back); **Close** leaves the stage alone. Meanwhile scenes, cues, ProPresenter, panels and phones work the real lights as always. House lights you did not touch off stage stay where they are when it goes on.
   - Each scene has its own **fade in** and **fade out**, any number of seconds. Fade out is for the lights that go dark when you press another scene. Leave it empty and they go out as fast as the next scene comes on.
   - **Presets** are parts of a look, like "Blue" or "Front at 80%", that many scenes can share. Set some lights, then press **Save preset** and choose what it holds: brightness, colour, position or everything else. Press a preset to put it back on its lights.
   - **Edit presets** (next to **Arrange stage**) lists every preset for editing; none is picked at first, and picking one puts it on its lights.
   - **Edit…** (next to Save preset) opens preset edit mode across the bottom of Stage, with the stage plan still above it (scroll the plan to reach every light). Pick a preset from the list (search it, and see which are "not used"), and change it with the upright brightness fader, the colour box, and a joystick for moving lights. Click the preset's lights on the plan, or their names, to choose which ones the controls change. Select other lights and press **Add** to put them in the preset, or **Take out** to remove some. Tick what the preset saves; brightness can be raised just to see a colour without saving it. Changes save as you go, and every scene the preset is part of changes with it. **Delete preset** asks once more, and says which scenes use it. **Done** closes it. On Live, clicking a preset while editing buttons opens it here.
4. **Live:** your scenes are now buttons. A thin strip on each shows the colours it puts on stage (an empty dark strip: everything off). Press **Edit buttons** to change a name, colour or fade, and drag buttons to put them in order, or move scenes and macros with their ◀ ▶ arrows. Scene names, cue names, **GO** and the master percentage are sized for reading during a service.
   - While editing, drag a preset onto a scene to add it, and press × on the scene to take it out. Where two presets set the same light, the later one wins. **New scene** starts an empty scene to fill with presets.
   - **Update scene** on Stage keeps a scene's presets, and saves only what you changed on top of them.
   - **Into other scenes…** on Stage puts the selected lights, as they are now, into several scenes at once: their brightness, colour, position or the rest, as you tick. The list shows the scenes that use them, with the colour and brightness they have there. Where one of the lights is off, it stays off.
   - **New macro** makes one button that does several things in order. Start with a ready-made example or add steps yourself; each step shows its time, and **Run step on lights** and **Save and run on lights** help check it.
   - **Sound input** (Remote): where Listen and Follow hear the music: the microphone, a USB microphone, an audio interface fed from the desk, or Dante (a Dante AVIO USB adapter or Dante Virtual Soundcard appears as an input once Dante Controller routes a band mix to it). **Test** shows the level and how many channels carry sound; only those are listened to. Kept on this Mac.
   - **Follow the band:** **Follow**, beside **Tap**, listens through the microphone or a sound input and keeps the tempo on what the band plays: only within 15% of the song's own tempo, at most 3% a half second, holding whenever the beat is unclear (green dot: following; amber: holding). A song's macro counts beats, so its section changes move with the band too. **A 4" panel's microphone** (panel program 40) can be Follow's ear: it appears under Remote › Sound input; tried on one panel with music from a laptop. **Medleys:** when the band goes straight into the next song, Follow holds and, after a few seconds, offers **Next: (song)?** for the song macro with the new tempo (or **Band at 100?**); pressing a song's macro ends the song before it. It never changes songs by itself. UNTESTED with a live band.
   - **Tap on phones:** the phone remote shows **Tap** when the show has something that follows the tempo. Touch panels have no Tap button.
   - **Tap tempo:** an effect can follow the tempo (**Timing** in its window: one cycle every ½ to 32 beats) instead of its own cycle time. Then **Tap** appears in the top bar with the tempo: tap the beat (or press **T** on Live) and those effects keep time; each tap also puts their beat on it, and a new tempo never makes them jump. Macros, MIDI and OSC can **Tap tempo** or **Set tempo** too. UNTESTED on real lights.
   - **From a song…** makes a light show for a song: choose the song (MP3, M4A, FLAC, WAV, AIFF or Ogg), the lights (the stage lights at first; house lights only if ticked), up to four colours and the effects you like, and a haze machine if the show has one. LightUsher listens to the song for its tempo and its quiet, medium and loud parts, then makes a scene for each kind of part (in the song's name, using only what you chose, with effects at the song's tempo), a group of the lights and one macro that steps through them in time. Press the macro when the song starts; press it again to stop. Besides a song file, **From a link…** takes a link straight to an audio file (not YouTube or other streaming sites, whose terms forbid taking the sound out), and **Listen…** listens through the Mac's microphone or a sound input while you play the song from anywhere (a browser, a phone, the band), keeping only the tempo and the loud and quiet parts, never the sound; macOS asks the first time. Quiet parts are dim with gentle effects, loud parts are full with lively ones and split the lights between two colours; strobe only ever runs in loud parts, and haze is half in quiet parts and all of the chosen amount in loud ones. Change or delete anything it makes like any other scene or macro. Only tried on screen, never on real lights (UNTESTED).

On **Live**, the small **Stage** plan above the scene buttons shows each light at its current colour and brightness; fold it away if needed. To make an effect, press **Edit buttons**, then **New effect…**. Choose Rainbow, Chase, Pulse, Flicker, Strobe or Circle (moving heads), its lights, speed, spread and strength. Drag its chip onto a scene, or press **Edit** on the scene and pick it under **Effects**, so it runs while that scene is on; or tick **Make a button for it** to switch it on and off over any scene. **Master** and **Blackout** apply on top; **Panic** stops every effect. Strobe is capped at 10 flashes a second and warns about photosensitive epilepsy; tick **Gentle flashing** there to keep every effect in the show at 3 a second or fewer. Effects are UNTESTED on the real rig.

The preset list groups presets by colour. Right-click one to put it on its lights, edit, rename, duplicate, update it from selected lights, or delete it. Empty scene, preset and macro screens show a picture and a way to start.

LightUsher keeps every change as you make it, so nothing is lost; **File > Save** (or the **Save** button by the show's name at the top) also writes it into the show's file (see [Where things are saved](#where-things-are-saved)). A text field takes what you typed when you press Enter, click somewhere else or change screens. **Edit > Undo** (⌘Z) takes back changes to the show, up to 100, and says what it took back; a pressed scene is taken back with **Look before**.

## Move over from another app

In **Patch**, press **Import lights…** and choose one of these formats. LightUsher only reads the source file.
Each import has tick boxes for what to bring in, and anything not ticked stays as it is. If the show already has something in it, LightUsher asks whether to replace what is in both or keep everything from both, where same names get a short ID. **Another LightUsher show**
(`.json`) offers every part (lights, stage places, stage plan, groups, presets, effects, scenes, cue list, macros,
MIDI) but never its phone PIN, OSC or panel settings: useful for setting up at another church for an event. Shows
saved from 0.15.1 on start with `"app": "LightUsher"` and the version that saved them.
For a patch list, check the suggested device types and modes, review the names, addresses and stage preview, then
press **Add lights**. This adds to the current show and preserves universes 1–4; a light that cannot be read is listed
with a reason. Unknown models need you to choose a device type. No new device profiles are built from QLC+ or GDTF.

- **Spreadsheet (`.csv`, `.tsv`, `.txt`):** names, universes, addresses, manufacturer/model/mode and optional X/Y stage places; no scenes or cues.
- **QLC+ workspace (`.qxw`):** lights, device hints, addresses and 2D monitor positions; no functions, scenes or cues. **UNTESTED with real files.**
- **MVR (`.mvr`):** lights, GDTF device hints, addresses and plan positions including nested groups; no scenes or cues. **UNTESTED with real files.**
- **Lightkey:** a Fixture Manager CSV/TSV brings over the patch; a `.lightkeyproj` also brings device types, presets, cues and MIDI (steps below).

Spreadsheet titles may be in any order: **Name, Universe, Address, Manufacturer, Model, Mode, X, Y**. Only Address and
Model are required. Without Universe, a plain address uses universe 1; `2.101` or `2/101` in Address means universe 2,
address 101. CSV commas, TSV tabs and semicolons are recognised, including quoted cells and Lightkey's UTF-16 exports.
X/Y use any consistent unit and are fitted to the stage plan; blank coordinates leave that light for the usual layout.
For example:

```csv
Name,Universe,Address,Manufacturer,Model,Mode,X,Y
Front left,1,1,Generic,Dimmer,1 channel,0,0
Colour wash,2,101,Generic,RGB,3 channels,1000,500
```

QLC+ addresses and universes start at zero in the file and become one-based in LightUsher. MVR accepts absolute DMX
addresses or `universe.address` / `universe/address` text; a `break` attribute of 0 or 1 denotes the single supported
DMX break, not the universe. Multiple DMX breaks are left out with an explanation. MVR matrices use X/Y in millimetres,
with Y flipped for the plan. Embedded GDTF files supply identity and, when readable, mode channel-count hints; missing
or unreadable GDTF files fall back to the `Manufacturer@Model.gdtf` name. GDTF geometry-dependent footprints are not
inferred. Check the chosen mode and patch before use. XML inputs must be UTF-8; each XML or embedded GDTF entry is
limited to 16 MB.

### Lightkey project steps

1. Copy the Lightkey project file (`.lightkeyproj`) to this Mac. LightUsher only reads it and never changes it.
2. In **Patch**, press **Import lights…** and choose the file. LightUsher shows what it found: the lights with their addresses and stage places, the device types, the presets, and every cue, which becomes a scene with the same name and fade times, built from the same presets. Change a preset and every scene that uses it follows, as in Lightkey.
3. Press **Make the show**. If the show already has something in it, LightUsher asks whether to replace what is in both or keep everything from both, where same names get a short ID.
4. Choose **File > Save As** to give it its own file, for example `Default.json`.

Do this once for each Lightkey project, for example the weekly one and a special one for Christmas. To switch between them, use **File > Open Show**. The touch panel finds scenes by name, so its buttons work as long as the names match the Lightkey cues.

A fixture list exported from Lightkey's Fixture Manager (CSV) can be imported the same way. It brings the lights over but not the cues.

Lightkey's MIDI notes come over too, so ProPresenter can start the scenes the way it starts Lightkey's cues. See below.

## Web remote for phones and tablets

1. On the **Remote** screen, under **Phones and tablets**, type a **PIN** of 4 to 8 digits and tick **On**. A QR code there
   opens the page from a phone's camera (it holds the address only, never the PIN).
2. It shows an address like `http://192.168.1.20:7701`. Open it in Safari or Chrome on a phone or tablet on the same Wi-Fi, and enter the PIN. To keep it on the home screen like an app: on an iPhone or iPad, **Share**, then **Add to Home Screen**; on Android, the browser's menu, then **Add to Home screen** or **Install** (some Android browsers only make a shortcut), or install the **Android app** from the tutorial page (step 8), which finds the Mac by itself or by its QR code (UNTESTED on a real phone; see [android/README.md](android/README.md)). Do it at this Mac's name address (`http://….local:7701`, shown there), which stays when the address changes; it asks for the PIN once more. UNTESTED on real phones.
3. The page has large scene buttons with each scene's colour on the edge. The active scene glows and says **On**. Tapping a scene turns it on; **Off** on a lit scene turns it off. **House lights** (when the show has some), **Master** and **Blackout** stay at the bottom within thumb reach; the button with three sliders opens the faders for the stage and for groups. A show with song macros (made by **From a song…**) also gets a **Songs** section: tap a song to start it, again to stop it. **Tap** appears when something follows the tempo. Nothing else can be changed from it.

**Cues on phones:** tick **Phones may run the cue list** under the PIN, and each phone also shows the current cue, the next one with its note, **GO** and **Back**. Two people who press GO for the same cue start it once; no cue is skipped. It is saved with the show and off until ticked.

**Messages from phones:** tick **Phones may send messages to this Mac and to panels**, off at first, and each phone gets **Messages** below the scenes: somebody in the nursery can write to whoever sits at the Mac, or to the sound booth's panel. At the Mac the message stays at the top of the window, on every tab, until somebody presses **Seen** or **Somebody is coming**, which the phone then shows; the menu bar shows how many wait, never the words, and the Dock icon jumps once if another app is in front. A phone shows whether its own messages were seen, and can take them back. It never shows what others wrote, since a message may name a child. **PIN for messages only**, under that tick, is for the nursery or the door: a phone with it gets the messages and nothing about the lights, no scenes and no Blackout.

Above the scenes, the phone shows what may change the lights by itself: the next set time, with **Skip** for that one time, and what ProPresenter is showing while LightUsher follows it. A show with neither has no such lines.

The phone says **Connecting...** until its first answer. If it loses LightUsher, the buttons dim, it shows **Offline** and **Can't reach LightUsher**, and it refuses taps until it reconnects. This recovery is UNTESTED on a phone.

Easy PINs are refused: the same digit repeated (0000), digits counting up or down (1234, 4321) or a repeated pair (1212). Anyone on the same network who knows the PIN can use it. After five wrong PINs a device has to wait a minute. It is off until you turn it on. Several phones can use it at once; one slow phone does not hold up the others.

## Following ProPresenter

ProPresenter 7.9.2 or later can start scenes with no MIDI notes on its slides: LightUsher reads what it is showing over ProPresenter's own network connection, and starts the scene of the rule that fits. Set it up once:

1. In ProPresenter, turn on **Enable Network** under **Settings › Network**.
2. In LightUsher, open **Remote › ProPresenter** and tick **Follow ProPresenter**. On the same Mac it finds ProPresenter by itself. For ProPresenter on another computer, choose **another computer** and type the address and port shown under its **Settings › Network**.
3. Choose a scene for each header of the playlist (say Before the service, Worship, Message). Playlist headers are the ones to start with: they stay the same every week while the songs change.

A rule looks at one name: the playlist header, the item or presentation, the slide's group (Chorus, which also takes Chorus 2), the slide's label, or the library. Click a name under **Showing now** to make a rule from what is on screen. A rule can start a scene, or do anything else a button can (GO, a cue, a macro). If several rules fit, the one closest to the slide wins: its label, its group, the item, the header, then the library.

**Check the playlist…**, there and in **Ready for service?**, goes through the playlist as it stands and shows what each row starts, and which rules for a header or an item fit nothing in it: a quick way to see that somebody spelled a header differently this week. It only looks. Rules for groups, labels and libraries depend on the slides, so it does not show those. UNTESTED with a real ProPresenter.

How it behaves in a service:

- **By hand comes first.** A scene you press stays until ProPresenter moves to something another rule fits. **Live** shows one line with what is being followed, a switch to stop following, and **Start <scene>** to go back to ProPresenter's scene.
- **What is already on screen starts nothing** when LightUsher opens or when you turn following on, so opening LightUsher again in the middle of a service does not change the lights.
- **If ProPresenter closes or the network drops, the lights stay as they are.** LightUsher connects again by itself, and catches up unless someone changed the lights meanwhile.
- **Nothing starts while Panic is on.**
- A scene without **Only one at a time** adds to the others, and goes out when its rule no longer fits.
- LightUsher only reads from ProPresenter; it never changes anything there.

Use a rule or a MIDI note for a slide, not both. Every start is in **Incoming messages** and the service log. UNTESTED with a real ProPresenter: it was written from ProPresenter's published API and tried with a stand-in that answers the same way (`cargo run --example stand_in_propresenter` in `src-tauri/engine`).

## Scenes at set times

**Remote › Set times** starts a scene, or anything else a button can, by the Mac's clock: every week on the days you choose, or once on a date. "Walk-in look at 9:00" is what it is for.

- **Live** shows one line with what comes next, and **Skip** leaves it out that one time. Phones show the same line, with Skip.
- LightUsher has to be open and the Mac awake. A time that was missed is not made up for later.
- **Nothing starts while Panic is on.** Blackout stays on too: the scene waits under it.
- It does not know that a service runs long. Keep it for what comes before a service, or watch the line on **Live**.
- **Only by hand** on **Live** and on the phone remote is for a prayer or talk that runs long: while it is on, set times, ProPresenter and cues that follow leave the stage lights alone, a running macro stops, and presses work as always. It is off again after LightUsher restarts. The building's room lights at set times are not held.

## MIDI from ProPresenter

LightUsher takes MIDI notes much as other light control software does. It shows up as a MIDI destination called **LightUsher**, and it also listens to every other MIDI source on the Mac, including network MIDI sessions. So ProPresenter needs no change if it already sends to your previous light control software through a network session.

The **Remote** screen lists which note starts which scene, and which MIDI sources LightUsher hears. A note that is not in the list shows up under **Incoming messages** with **Map this note**. Only "note on" does something: a note turns its scene on, and never off. Under **ProPresenter and MIDI**, **Add a mapping** and **Learn** can assign a MIDI fader or knob to **Master**, the **House lights**, a group or one light, or a pad or button to a scene, GO, Back or Blackout. The last received MIDI message is shown there. MIDI faders and pads are UNTESTED with a real controller.

## During a service

- **Live** has the scene buttons, the macros and the cue list. The cue that is on has an amber edge and **On**, the next a blue edge and **Next**; earlier cues dim, and the current cue scrolls into view. **GO** names the cue it will start. The space bar is **GO**, except when you reached a button with Tab: then it presses that button. Add cues with the menu under the list, or drag a scene's button to its place in the list, or a cue up and down (a line shows where; not while the padlock is closed, and a normal click still works); **Edit buttons** renames, times, reorders or deletes them. The little arrow before a cue's number folds it to one line, and **Fold all** / **Unfold all** does every cue; this Mac remembers it, and a dragged-in scene arrives folded. The **✕** at a cue's right end takes it out after asking (not while the padlock is closed); its scene and the lights that are on stay, and **Undo** brings it back. On the last cue GO says **End of list**: click any cue to jump to it. A cue set to follow by itself shows **Next: <name> follows in N s** with **Stop auto** beside the countdown. A cue can carry a **note** of one line saying when to press GO ("after the welcome"), written under **Edit buttons**: it shows in the cue list, and the next cue's note is in amber just above **GO**. **Back to its look** restarts the current cue's scene after another was started, and a line warns of out-of-order lights in the next cue. **Command-F** (or **Find…** in a larger show) finds a scene, cue or macro by typing; **Return** starts it. Before a service, **Walk through…** at the top of the cue list shows each cue's look on the stage picture, in order, without sending anything to the lights, so it works at home without the DMX interface. Each cue's note can be written there too, except while **Live** is locked.
- **The speaker in the dark:** in **Walk through…**, tick the groups that **should always be lit**, such as Speaker. Every cue that leaves one of them dark gets a ⚠ in the list, and **Ready for service?** names those cues too. Tick **Dark on purpose** on a cue where it is meant, such as a video. A group counts as lit when one of its lights is set to a tenth or more, whatever an effect then does with it. It only tells you; no light changes.
- **Practice** (**Help › Practice**, or **Practice with the buttons** in **Walk through…**) lets a new volunteer press every scene, **GO** and fader in this Mac's window on a copy of the lights, while the real stage lights stay as they are. Phones, touch panels, set times, ProPresenter, MIDI and OSC still change the real lights. **Panic** is always real, wherever it is pressed, and ends practice; **Blackout** in the window is only practised. Changes to the show itself, such as a recorded scene or a cue's note, are kept. Nothing in the example service reaches the stage lights, not even **Panic** or a press on a phone, until your own show is open. UNTESTED with real lights.
- **Cues from ProPresenter…**, under the cue list while ProPresenter is connected, makes the cue list from the playlist there. Each row
- **Cues from a past service…**, under the cue list while **Edit buttons** is on or the list is empty, makes the cue list from the scenes started on one of the last 14 days, for a service once run by hand. Narrow the time, untick what does not belong, change names, then replace the list or add to it; **Undo** works. LightUsher keeps these notes for 60 days on the Mac; scenes of a running macro are not noted.
  gets the scene it most likely wants (from a cue of the same name, your ProPresenter rules, or a scene with a matching name); tick
  what should be a cue, check the scenes, press **Make cues**. Cues of the same name keep their note, fade and waiting time, so each
  service needs less by hand than the one before. **Start each cue when ProPresenter gets to it** also makes a rule for each, and the
  service's lights then follow the playlist, with **GO** still there. UNTESTED with a real ProPresenter.
- **File > Note for the Next Volunteer…** leaves a few words that stay at the top of **Live** on this Mac, whichever show is open, until somebody presses **Done**; the words then stay in the service log. **Ready for service?** mentions it.
- **File > Cue Sheet…** (⌘P) opens the show as a page in the Mac's browser, to print or save as a PDF: the cues in order
  with when to press GO, the scenes with their colours, and what starts at set times or from ProPresenter.
- **LightUsher > Save a Report…** (also **Report…** in Monitor) saves one zip for whoever helps from somewhere else: the last 14 days
  of service logs, the show, how everything is connected, and what macOS wrote if LightUsher crashed. Without the PIN, Wi-Fi names
  and passwords, the words of messages to panels and of the note for the next volunteer, where the building is, or the Mac user's name. It is only saved, never sent.
- The **Help** menu also has the booth card, the volunteer guide and the card for changing back to the other lighting app, to read or print.
- **Help › LightUsher Help** (⌘?) opens the tutorial, the volunteer guide and a page for each screen and each kind of equipment, with a search that knows other words for things and forgives a wrong letter. It is inside the app, so it fits the installed version and needs no internet. The **?** in the top bar opens the page about the screen you are on. In English and Spanish; the other languages get the English pages. The same help is at [lightusher.com/help](https://lightusher.com/help/).
- **LightUsher › Settings… › Show these tools** hides what a Mac does not need: **Presets**, **Effects and macros**, **Concert songs**, **Stage lights at set times** and **Building lights**. A new Mac starts without them; one that has used LightUsher before keeps them all. A tick only shows or hides: nothing is deleted, and what was set up goes on working. When an opened or imported show uses something that is hidden, LightUsher says so and offers **Turn on**, and a line stays where the tool would be. Blackout, Panic, the master, house lights, the safe look, **Look before**, a running macro and the next set time with **Skip** are never hidden.
- **LightUsher › Settings… › Open at Login** opens LightUsher when the Mac starts, so that after a power cut the last look comes back without
  anybody at the Mac. For that the Mac also has to start and log in by itself: **System Settings › Energy › Start up automatically
  after a power failure**, and **Users & Groups › Automatically log in as** (anyone at that Mac can then use it).
- **Safe look**, under **GO** and on phones, is for when something goes wrong: one press brings up a scene chosen ahead of time, whatever is on. Blackout ends, Master goes to full, macros and effects stop, and lights that are not in that scene go out, except the house lights, which stay as they are. ProPresenter, set times, MIDI and cues that follow wait until somebody presses **GO**, a scene or **Look before**. Choose its scene in the list under **GO** (change it later with **Edit buttons**). A panel has it when it is ticked in **Choose buttons**, and a MIDI note or OSC message can do it too.
- **Look before**, beside **Scenes** and on phones, takes back a wrong press: the look from before the last scene, cue or macro fades back in two seconds. Press it again to go forward. Master and Blackout stay as they are, and Panic has its own undo. A panel has it when it is ticked in **Choose buttons**; a MIDI note or a macro can do it too.
- **Service view** (the four squares beside the padlock, or **Window > Service View…**): one screen with only the big buttons a volunteer needs; choose which scenes and macros get one. The show cannot be changed while it is open, and it stays open after a restart. **UNTESTED in a real service.**
- **See it first:** rest the pointer on a scene, a cue or **GO**, and the stage picture shows how the stage will look, in a dashed frame with its name. Nothing changes on stage.
- **House lights**, under the stage picture and on phones, is a fader for the lights ticked as **House light** in **Patch**: up for the talk, down for a song, whatever scene is on. They never jump: all the way takes at least a second and a half. A scene that sets them moves the fader too. Touch panels can have them as a button with five levels (see **Choose buttons** below). Macros, MIDI and OSC can set **House lights** as well (OSC: `/lightusher/house 0.5`).
- **Faders for groups** sit beside it: select lights on **Stage**, press **+ Group these** (or **+ Fader on Live** for one light), name it (Speaker, PARs, Musicians) and tick **Fader on Live**. **Stage lights**, every light that is not a house light, has one by itself once some lights are ticked as house lights. A fader shows its brightest light and brings the others along in proportion, also up again from all the way down; from dark they come up together, white if they have no colour. They change as gently as the house lights, until a scene sets them again. **Edit buttons** on **Live** says which faders are there. The small push button beside each fader links it: faders whose light is on move together. A real MIDI fader box moves them with **Move fader (keeps balance)** under **Remote › ProPresenter and MIDI**. Phones have the same faders behind the button with three sliders, without the links, and touch panels can have them as buttons with five levels (panel program 52). UNTESTED on real lights.
- **Blackout** turns the lights off until you press it again. Lights with **Master** unticked in **Patch** stay on; switches start that way.
- **Lock editing:** the padlock in the top bar keeps a volunteer from changing the show by accident. Everything still runs: scenes, cues, macros, faders, Blackout, Panic, following ProPresenter and set times. The setup screens can be read but not changed, and **Live** hides its editing buttons. **Open Show** and **Save** still work. It stays locked until the same padlock is pressed, also after a restart. It is no password: anyone at the Mac can unlock it.
- **A light replaced by another model** (or set to another channel mode): on **Patch**, click the device type under the light's description and choose the new one. The light keeps its name, its place on the plan, its groups and its address, and every scene and preset is translated: brightness, colour (mixed anew when the LEDs differ), position and zoom. Strobe, gobo and colour wheel settings come along only between two modes of the same light, and a note names what was left out. A light that is on stays on. Tick several lights of the same type to change them together. **Undo** takes it back. A longer model may need another address: Patch shows when two lights overlap. UNTESTED on real lights.
- **A light that is too bright:** select it on **Stage** and set **Never brighter than** under **Light set-up**, below the plan. Everything it does is scaled to that, and scenes stay as they are. **Panic** still brings house lights up to full.
- **A broken or flickering light:** select it on **Stage** and tick **Out of order: keep it dark** under **Light set-up**, below the plan. Nothing brings it up until you untick it: no scene, effect or fader. It is crossed out on the plan and named on **Live**. Scenes keep its settings, even when you record them meanwhile. **Panic** leaves it dark too, unless every light Panic uses is out of order.
- **Panic** stops everything and turns the house lights full on. It shows **PANIC ON** in red until a scene, GO, a macro, Blackout or the master changes the look, or Panic is pressed again (from two seconds after), which fades the lights back to the look from before (back to Blackout, if it was on: the lights fade down first, then Blackout comes on); on the panels, Blackout and Panic breathe red while they are on and say **Tap to undo**.
- Closing the window does not stop the lights. LightUsher stays in the menu bar at the top of the screen. Quitting asks first, and offers to black out before it quits; **LightUsher › Settings… › When Quitting** chooses whether it asks, always blacks out, or always leaves the lights as they are.
- If LightUsher stops, the DMXking should hold the last look (its factory setting). Open LightUsher again and it carries on from there.
- The Mac does not go to sleep by itself while LightUsher is open.

If an OSC sender sends too many commands, LightUsher limits how many it handles in each lighting frame so the lights keep responding. If saving the recovery state fails, LightUsher tries again.

The window starts with the LightUsher logo and **Starting LightUsher...**. If it cannot start, it explains the problem and offers **Try again**; the lighting engine runs separately and keeps its look. The app's logo shows two lights, amber and blue, crossing onto one pool of light. The first time, the window opens over most of the screen. After that, it remembers its size and place. **Blackout** and **Panic** stay visible even when it is narrow. **About LightUsher** shows the app version and credits.

When an update is available, the top bar shows **Update** followed by the version number. It opens the release notes and **Install now**; install outside a service or rehearsal because LightUsher closes and opens again. **LightUsher > Check for Updates…** checks right away.

If the app says “LightUsher is busy; try again”, it turned away a command; check the stage and try it again. A rejected show edit is not recorded. **Monitor** shows the rejected count when there is one. **Panic** and **Blackout** still respond.

Save and output failures each keep a line in the red bar while they last. A failed action stays until **Dismiss** is pressed; a panel update, Wi-Fi or PIN error appears on that panel's row.

## Connect the touch panel

**A new panel:** plug it into the Mac by USB. Under **Remote > Touch panels** it shows as **New 4-inch panel** (or 2.8-inch) with **Install the panel program** (a 4" board with an ESP32-32E shows as 2.8-inch at first: use **Install for 4-inch, ESP32-32E** under it; UNTESTED on a real one); that takes a minute or two (longer for the 2.8"), with no Terminal needed. If a 2.8" panel's picture comes out garbled, use **Install for the other display chip**. When it says **Installed**, unplug the panel and plug it back in: its USB connection can stay stuck after the restart (LightUsher says so if it does). Once your show's buttons are on it, set up its Wi-Fi, name it, and unplug it.

LightUsher finds a panel plugged in by USB by itself, sends it Blackout, Panic and the open show's scenes as buttons (up to 36 total, in pages of 12), and lights the button of the scene that is on. Open another show and the panel's buttons change within a few seconds. Tapping a scene button starts its scene. Blackout-on and Panic need a second tap of the same button on the same panel within 3 seconds: the button shows **Tap again** in amber. Turning Blackout off takes one tap. Blackout is lit while on, and so is Panic until the look changes (from program 44 both breathe red and say **Tap to undo**; two taps on Panic, from two seconds after it, fade back to the look before). Action buttons require program 36.

**Message panels…** on **Live** puts a few words on one touch panel, several, or **All that are on**, from the booth to the nursery for example, without anybody leaving the service. They fill the panel's screen, with a flashing frame, until somebody there taps it; Live then says when it was seen, panel by panel, and how long the others have waited (in amber from three minutes). **Take it back** clears one panel, **Take it back everywhere** all of them, for when nobody comes or the matter is settled. It wakes a sleeping or locked panel, and one tap brings back the buttons. A panel that is off shows the message once it is back. At most 120 letters, in the letters of English, Spanish and other Western European languages. Messages are not kept in the show or in the service log. Needs panel program 47.

**Building: the ordinary lights of the rooms** (real plugs tried at home, no wall switch yet). This is off on a new Mac: turn on **Building lights (Zigbee)** under **LightUsher › Settings…**, or when LightUsher offers it as a hub is plugged in, and there is a **Building** tab. Turning it off only hides it: the hub goes on with its set times. LightUsher can turn Zigbee wall switches on and off, room by room, through a small **building hub**: an ESP32-C5 board with an optional little screen ([hub/README.md](hub/README.md)). It is plugged into the Mac once, to join the Wi-Fi under **Building › Hubs**; after that it hangs anywhere on a USB charger and takes its updates over Wi-Fi. **Building** has a button for every room: one press turns it on, or off if any of its lights is on. The same screen adds switches and gives each a name and a room. Rooms are not part of the show: no scene, Blackout, Panic or macro changes them, and they stay the same whichever show is open. A light shows what the switch itself says, so pressing it on the wall shows too, and one that does not answer says **Not answering**. Never put exit signs or emergency lights on it. **Lights of Home Assistant** can stand in the same rooms, with or without a hub: give its address and an access token under **Building › Home Assistant**, then choose the lights. The token stays on this Mac. Set times are for the lights of a hub only, and Home Assistant's own need LightUsher to be open. **The other way round**, Home Assistant can switch the hub's lights, also with the Mac off: [hub/home-assistant](hub/home-assistant/README.md). **A touch panel can control one room** instead of the show: choose the room under **Where** in its row on **Remote**. It then has a button for each light and one for all of them, and no scene, Blackout or Panic. It also works with the Mac off: it then asks the hub itself, and says **Hub** at the top.

**Rooms at set times** (tried on real hubs with one plug). **Building › Set times** turns a room, or the whole building, on or off on the days you choose: "every evening at 10:00, the whole building off". A time can also be at sunrise or sunset, up to 120 minutes before or after (hub program 7). The main hub does it by itself, so the Mac can be off; it needs hub program 5. It takes the time from LightUsher, and from the internet when its Wi-Fi has it. **Building** shows what comes next, and **Live** does in the last half hour before it, with **Skip** for an evening that runs late. A wall switch works as always, also right after a set time. A light that does not answer is asked once more, and the hub then says how many did not. After a power cut the hub keeps its times but not the time of day: without internet, nothing happens until LightUsher is open again. A time that was missed is not made up for. **All off** beside the rooms turns everything off at once and takes two presses.

On **Remote**, **Touch panels** lists every panel, on USB or Wi-Fi, each in a row you can open: its connection, program version, name and description, lock PIN (set it or turn the lock off from here), Wi-Fi and update. Each panel is a **house** panel or a **sound booth** panel (set under **Where** in its row), and each kind has its own buttons: below the list, **Automatic** puts Blackout and Panic first, then up to 10 scenes for booth panels or 6 for house panels. **Choose buttons** starts with those choices ticked; tick or untick either action and the scenes, up to 36 buttons total, and add **Look before**, **GO** (the next cue, one tap, as GO on the Mac; a second tap within a second is ignored; from panel program 41 the top bar shows the next cue and its note) and **House lights** (panel program 46, when the show has lights ticked as **House light**: the tile says how far up they are, and a tap opens a sheet with 0, 25, 50, 75 and 100); Automatic never adds these three. **Stage lights** and the groups with a fader on **Live** can be ticked too, with the same sheet (panel program 52). Actions come first, then scenes in show order. The preview shows pages of 12. Keep at least one button, or use **Back to automatic**. Programs before 36 show scenes only (their Automatic limits stay 12 booth / 8 house); programs before 32 show at most 12. Brightness and upside down apply to all of them. **Dim in the dark** (on by default) lets the 2.8" panels, which have a light sensor, dim to a third of that brightness in a dark room (panel program 42). Taps show up in **Incoming messages**. **Find this panel** in a panel's row (program 43) flashes that panel's screen for five seconds, to tell which is which. After an install over USB that changes a panel's program (a new board, or a switch), LightUsher asks once **Can you see the buttons on the panel?** (a routine update does not ask, and a Yes is remembered): if not, it offers the other programs for that board (the 2.4", the 2.8" and the 4" ESP32-32E boards share a USB chip, so the wrong one is easy to pick), and **Wrong screen?** in the row of one of those panels does the same later. A panel on USB with its Wi-Fi off says **No Wi-Fi** on its row (unplugged, it would do nothing), with **Same Wi-Fi as the other panels** beside it once the Mac keeps their network. A panel on Wi-Fi (program 41) says how strong its Wi-Fi signal is (strong, fair or weak) in its row; **Ready for service?** names any on a weak signal, the likeliest to miss a tap. The **Remote** sections for phones, panels, ProPresenter, MIDI, and OSC fold away, with a short summary on each.

Changing the web remote's PIN gives the new one to every panel LightUsher can reach first, so they keep working over Wi-Fi; one it could not reach has to be plugged in by USB and set up again.

**On the panel itself:** swipe up from the bottom of the screen (or hold a finger on the top bar for a second) for a menu with the connection, **Settings**, **Lock**, **Web PIN**, **Mac's IP** (program 49) and **Close**. Settings has:
- **Screen:** Landscape (on a desk) or Portrait (on a wall, with the 4" board's USB port at the bottom). **Turn around** flips it upside down.
- **PIN lock:** choose a 4-digit PIN on the panel (entered twice). **Lock** after a number of minutes without a touch, or never.

Locked, the panel shows a dimmed clock, the date and what is on. A touch asks for the PIN; without a PIN lock it brings the buttons back, and they ignore taps for 2 seconds so the waking touch fires nothing. A panel keeps these settings in its own memory, whatever show is open. On power-up it briefly shows the LightUsher logo, its name and program version. Its scene buttons have softly lit top edges; the active scene glows in its colour, and the top bar has short status words and a dot.

Swipe sideways between pages when a panel has more than 12 buttons; small dots show the page. Older panel programs show only 12. Panel pages are UNTESTED on the real panels.

The panel project itself (program and flashing) is in `panel/`.

**Wi-Fi (panel program version 4):** under **Remote › Phones and tablets** choose a PIN and tick **On**, plug the panel in by USB, then open its row under **Touch panels** and press **Set up Wi-Fi…**. Type the Wi-Fi network and password and press **Send to panel**. The panel saves them with this Mac's address and the PIN, joins the network, and keeps working when unplugged; the line shows its Wi-Fi state and address. A USB cable always comes first. With **Keep it for the other panels** ticked (the default), LightUsher keeps that network and password in this Mac's Keychain, never in the show file, and the next panel plugged in by USB gets **Same Wi-Fi as the other panels** in its row: one click, nothing to type. **Forget** removes it from the Keychain. A panel that stops answering stays in the list in red. If it was last plugged in by USB with its Wi-Fi off (the usual reason, after it moves to a wall socket), its row and **Ready for service?** say so first, with the fix: plug it in by USB and give it Wi-Fi. **Turn Wi-Fi off** clears it from the panel.

**If the Mac gets a new address (panel program 49):** a panel on Wi-Fi finds LightUsher again by itself, normally within about ten seconds (longer on a network that blocks a question to everyone), and remembers the new address. It believes only the LightUsher it was set up with (the panel key). If it still cannot, because the Mac is on another part of the network or a guest network keeps devices apart, swipe up on the panel, press **Mac's IP**, and type the address shown under **Remote › Phones and tablets**. While not connected, the menu says **No answer from the Mac at** and the address it tries. Update panels to 49 from **Review updates** while they are still connected: an older program needs a USB cable once if the address changes. A panel with no panel key (set up before program 25 and never on USB since) has only the typed address. A fixed address for the Mac in the router is still a good idea, but no longer needed. Tried on a real 2.8" panel; UNTESTED on the 4" and 2.4" panels, and on a real network that blocks the question to everyone.

**Moving a panel to another network without taking it down (program 26 and later, with the panel key):** in the row of
a panel that is on Wi-Fi, **Change Wi-Fi…** sends it the new network and password over its current Wi-Fi. It answers,
then leaves for the new network; if it cannot join within two minutes it opens its own setup network
("LightUsher panel …") to be set up again from a phone. UNTESTED with a real panel.

Once on Wi-Fi, the panel has its own settings page at `http://<its address>` (shown under **Touch panels**), behind the web remote's PIN. It has cards for screen and lock settings, shows the chosen orientation, and puts panel details last. Set or remove the lock PIN in LightUsher or the panel's own **Settings**; the phone page cannot do that.

**Panel key (program 25 and later):** changing a panel's program, lock PIN, web PIN or House/Sound booth setting over Wi-Fi needs a key LightUsher gives it over USB. After updating a panel, plug it into the Mac once to give it the key; **Remote** shows when the key is missing, and **Review updates** cannot update that panel over Wi-Fi until it has one. The web remote PIN is for pressing scenes, and still opens ordinary panel settings. The panel key is UNTESTED on a real panel.

**Wi-Fi rescue (program 26 and later):** if a panel with saved Wi-Fi cannot join for two minutes, it opens a network named **LightUsher panel <name or ID>**. Join it with a phone, open `192.168.4.1`, enter the web remote PIN and set the new network in the Wi-Fi section. The panel keeps the Mac's address and closes its rescue network once connected. This is UNTESTED on a real panel.

**Review updates** in the Touch panels heading lists the panels on an older program; tick the ones to update and press **Update**: those on USB over USB, the rest over Wi-Fi one by one if they have a panel key. Each row shows its progress and says **Back on version N** only when the panel reports in on the new program; the list can be closed at any time, and the updates go on in the background on every screen. A button in the top bar (**Panels 3 of 20**) opens it again, and **Leave the other N for later** stops those not begun yet. If some fail, the button turns red (**Panels not updated: 2**) until opened. While panels are being updated, LightUsher's own update waits, and quitting warns if a panel is getting its program over USB. **Updating one panel's program:** a panel with Wi-Fi update support shows **Update to version N over Wi-Fi** when LightUsher has a newer one; it keeps the panel's settings. This includes 2.8" panels upgraded to the newer memory layout over USB. Otherwise plug it in by USB and use **Update to version N over USB** in its row (keeps its buttons, Wi-Fi and settings). `bash panel/flash.sh` still works from Terminal. Not during a service.

## Other DMX interfaces

A DMXking connects by itself. For anything else, click the status at the top of the window and choose under **DMX interface**. Only one is used at a time. **Patch > Universes…** allows up to four universes (2,048 channels). The DMXking sends universe 1; Art-Net or sACN sends each universe with lights. **Monitor** has a button for each universe in use. Multiple universes are UNTESTED with real lights.

| Choose | For | Good to know |
|---|---|---|
| DMXking or Enttec Pro | DMXking USB, Enttec DMX USB Pro and compatible ones | Best for services: the interface keeps the lights on by itself if the Mac stops. |
| Open DMX cable | Enttec Open DMX USB and cheap FTDI cables, such as DSD TECH | Fine at home, not for services. The signal stops when LightUsher does, and lights may then go dark. |
| Network box, Art-Net | Most network DMX boxes | Type the box's address, such as 192.168.1.50. Most boxes start at universe 0. |
| Network box, sACN | Boxes that support sACN (E1.31) | The address may stay empty. Universes start at 1. |

For a network box, macOS asks once whether LightUsher may use the local network. Press **Allow**. LightUsher cannot see whether a network box receives anything, so check the lights.

None of these has been tried with a real device yet.

**Second output:** in **Monitor**, **Also send to** can mirror the show’s channels to an Art-Net or sACN network box alongside the main interface. This is for lights, such as house lights, addressed in the configured universes; the two outputs send the same channel values for each universe, so their light addresses must not overlap. Turning the second output off does not send a blackout; turning it back on sends the held look. A failure on one output does not delay the other. This was checked with simulated outputs and is UNTESTED with a real Art-Net box. **Monitor** also has a colour legend, **Patched only** and **Go to channel** to find channels. Status can say **Sending Art-Net** or **Sending sACN** (sending is not proof the box received it), **No frames lately**, or **Holding the look** after opening a show.

**Ready for service?** on **Monitor**, and on **Live** until the first press, checks in one look, without changing anything: the DMX interface or network output, that Master is full with Blackout, Panic and channel tests off, what starts next by the clock, the hubs for the building's lights, room on the disk, that the other lighting app and its DMX helper are out of the way, the Mac on power, unsaved show changes, how many house lights Panic turns on, which panels answer and which are quiet, the phone remote, and ProPresenter (followed, and its MIDI). It is a reminder, not a stage check: for the lights themselves, press **Check the lights…** in it (or on **Stage**). One light at a time comes on in white and slowly breathes, row by row across the plan, and you press **Works** or **Not working**, on the Mac or on a phone remote while you walk the room. The others are dark meanwhile, except house lights that are up. At the end, or after **Stop**, you get the list of those that do not work, and **Mark on the plan** marks them out of order (and unmarks those that work again). Any scene, cue, Blackout, Panic or Master ends the check at once, and so do ten minutes without an answer; the look comes back exactly as it was. UNTESTED on real lights. Tick **Look by itself before each service** in **Ready for service?** and choose a time and days, and it runs by itself then: it speaks up only when something is wrong, along the bottom of the window, beside the menu bar icon and in the Dock, and each point goes away once it is put right. LightUsher has to be open; opened or woken up to half an hour late, it still looks. The time is kept on this Mac, not in the show. **Service log**, beside it, opens the day's record in `~/Library/Logs/HouseLights` (one file a day, kept 60 days): each message from ProPresenter, panels, phones and OSC, each press on the Mac, shows opened, LightUsher starting and quitting, the DMX interface lost or found, panels connecting, dropping out on Wi-Fi and coming back, and wrong-PIN lockouts, each with the time, to look back on after a service. On the phone, a field under the light's name takes up to 80 characters about where it hangs and what it lights; it becomes the light's description (read only while editing is locked).

## First time at church: five-minute test

Do this when nobody needs the lights.

1. Quit your other lighting app. Plug in the DMXking and open LightUsher. The top of the window should say **Nothing sent yet**. Nothing changes on stage until you press something: **Live** says so on the stage picture, with a warning that the first press takes over all the lights. Rest the pointer on a scene to see its look there first. Opening or importing another show also leaves the look alone; a control that makes no change does not take over the lights. The held look when opening a show is UNTESTED on the real rig.
   - Says **No DMX interface**? Click it and pick the interface by hand. Write down the name shown there.
2. Open **Monitor**, pick a channel used by a light and press **Hold at full**. That light should react, and the status turns green and says **DMX running**.
   - From this first press on, LightUsher controls all 512 channels, so every light you have not set goes dark. That is expected.
   - Press **Return to show** when you are done.
3. Turn on a scene. Does each light show the right colour?
4. Unplug the DMXking for five seconds and plug it back in. This checks what happens if the cable is knocked out during a service: the lights should hold their look, and the status should return to green by itself.
5. Close the window, put ProPresenter in full screen and press buttons on the panel.
6. Press **Panic**. The house lights should come on.

If anything is wrong, quit LightUsher and open your other lighting app again. LightUsher does not change anything in that app or in the DMXking.

## Try it at home without lights

Use **File > Open Show** and choose `Worship Service.json` from the LightUsher folder: a made-up church's whole service with 32 lights, a stage plan (stage, pulpit, seating, a fellowship hall), a cue list from doors open to lights up, presets, groups, two effects, macros and house lights for Panic. `demo-church.json` is a smaller one. The **Live** and **Stage** screens show what the lights would do, even with no interface connected.

New to lighting? The **step-by-step tutorial** on the download page (`site/tutorial.html`) builds a small made-up church's show from nothing in eight steps: lights, the stage plan, groups, presets, scenes, the cue list, a macro and an effect, then panel buttons and the phone remote. Each step has a show to start from and the finished one, in the zip's `Tutorial` folder (`examples/tutorial/01-lights.json` to `08-service.json`), so you can start at any step. They are written by `python3 scripts/tutorial-shows.py`, each one the step before plus one lesson; the engine test `the_tutorial_shows_grow_a_step_at_a_time` checks that, and that none has a PIN. They have only been tried on screen, never on real lights (UNTESTED).

The download page's pictures use that show (`examples/sample-service.json`): `bash scripts/sample-show.sh load` opens it in the installed LightUsher (closing it for a moment; not during a service) and `bash scripts/sample-show.sh restore` puts your own show back exactly, backups included. `load` also takes another show, such as a tutorial step: `restore` then leaves a copy named `… (arranged).json` beside it, which carries your PIN (git ignores it, and publishing refuses to go ahead while one is there): delete it. The panel pictures come from `zsh panel/firmware/preview/render.sh sample`.

Lights not where the show says, or with names nobody recognises? [The light finder](docs/light-finder.md) makes each light breathe in turn, from a phone, so you can place and name them all in one show, then copies only those fixes (places, names, stage plan, groups, addresses) into every show with the same lights, with a preview first.

For a printed reminder by the Mac, see [the booth card](docs/booth-card.md), and [how to change back to the other lighting app](docs/booth-card-other-app.md) in the middle of a service. The [volunteer guide](docs/volunteer-guide.md) explains running a service in more detail. The download page also has app and panel pictures and illustrated tutorials.

## Languages

LightUsher speaks English, Spanish, Portuguese (Brazil), French, German, Korean, Simplified Chinese, Indonesian,
Filipino and Vietnamese (the eight after Spanish since 0.19.1, translated by Claude and not yet read by a native
speaker: corrections are welcome). **LightUsher › Settings… › Language** switches the window, the menus and the Mac's
dialogs at once; the choice belongs to this Mac. Until you choose, it follows the Mac's own language when LightUsher
has it, otherwise English. Phones pick their own language for the phone remote, again with English when LightUsher
doesn't have it. Touch panels on program 37 or later show their own words (Tap again, the menu, Settings, the PIN
pad, the lock screen's date) in English or Spanish, following LightUsher (other languages show English there); button names come from the show as they
are. Older panel programs stay in English. To add a language, see
[Translating LightUsher](CONTRIBUTING.md#translating-lightusher).

## Where things are saved

`~/Library/Application Support/com.houselights.desktop/`

- `show.json` is your show, in readable text. `show.last-good.json` is the last version that opened correctly, used if `show.json` is ever damaged.
- `backups/` keeps older versions: the newest 30, and the last one of each day for 60 more days of use. **File > Earlier
  Versions…** lists those that differ from the show as it is now, and goes back to one.
- `state.json` is the look to return to after a restart.
- `Languages/` holds language packs being tried (see [Translating LightUsher](CONTRIBUTING.md#translating-lightusher)).

A show belongs to its file: **File > Save** (Cmd+S) writes the changes back into it, **Save As** makes a new file and switches to it, and **Open Recent** lists the last ten. The window's title shows the file's name, with "(edited)" while there are unsaved changes; opening another show first offers to save them. LightUsher also keeps everything in its own folder all the time, so nothing is lost if you forget to save.

## For developers

`bash scripts/print-docs.sh` prints the one-page booth cards (`docs/booth-card.md`, `docs/booth-card-other-app.md`, and both in Spanish) and the volunteer guides (`docs/volunteer-guide.md`, `docs/volunteer-guide-es.md`) to PDF, for the docs and the download pages; run it with each release, since the version is on the card. `bash scripts/package.sh` builds `dist/LightUsher.zip`; `bash scripts/install.sh` then closes a running LightUsher (it saves and quits without asking), installs the build into Applications and opens it again. Not during a service.

Needs Node and Rust (`brew install node rustup`, then `rustup default stable`).

```bash
npm install
npm run app            # run while developing
npm run test:engine    # engine tests
npm run check          # check the interface code
npm run package        # build dist/LightUsher.zip
npm run fake-interface # simulated DMX interface, prints the port to use. Add -- open-dmx, -- art-net or -- sacn for the others
```

To use the simulated interface, start the app with `HOUSELIGHTS_PORT` set to the port it prints. Set `HOUSELIGHTS_DATA` to a folder to keep test shows away from your real one.

The engine is in `src-tauri/engine` and knows nothing about the window. The window is in `src` and only sends requests to the engine. See [CONTRIBUTING.md](CONTRIBUTING.md).

Lightkey is a trademark of Monospace GmbH; QLC+, grandMA3 and Vectorworks are trademarks of their owners. LightUsher is independent and not affiliated with any of them.

## Licence

Copyright (C) 2026 Sam Okun.

LightUsher is free software: you can redistribute it and/or modify it under the terms of the GNU General Public
License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later
version (GPL-3.0-or-later). It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without
even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See [LICENSE](LICENSE) for the full
text. In short: anyone may use, share and change it, and anyone who passes on a copy, changed or not, must pass it on
under the same licence with its full source.

**The name and logo:** the GPL covers the code, not the name. "LightUsher" and its logo belong to Sam Okun. A
changed copy must use another name, so nobody mistakes it for this one (GPL section 7 lets a licence add this).

The open-source pieces it is built from, and their licences, are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
(made by `python3 scripts/third-party-notices.py`).

### Making your own copy (a fork)

LightUsher updates itself from this project's own address. A copy of your own needs its own:

- **Update signing key:** `npx tauri signer generate -w ~/.houselights-keys/updater.key`, then put the public key in
  `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). Never commit the private key.
- **Update address:** `plugins.updater.endpoints` in the same file, pointing at the folder where your `latest.json` will
  live.
- **The site:** the pages in `site/` are plain files; put them on any web server.

- **Code signing (optional, only for a copy you build yourself):** churches using the download never need this; every
  release is already signed. For your own builds, a code-signing certificate named "LightUsher Code Signing" in your
  Mac's keychain makes `package.sh` sign every build with it, so macOS remembers the microphone permission (Listen,
  Follow) from one version to the next. Without it builds are signed ad hoc and macOS asks again after each update. A
  self-signed certificate is enough, made once:
  1. Open **Keychain Access** (Applications › Utilities). From its menu choose **Keychain Access › Certificate
     Assistant › Create a Certificate…**
  2. **Name:** `LightUsher Code Signing`. **Identity Type:** Self Signed Root. **Certificate Type:** Code Signing.
     Press **Create**, then **Done**. It goes in your login keychain.
  3. Check it with `security find-identity -p codesigning`: it is listed (as "not trusted", which is fine for this).
  4. Run `bash scripts/package.sh`. The first time, macOS asks whether `codesign` may use the key: enter your Mac's
     password and choose **Always Allow**.
  Keep a backup (Keychain Access › right-click the certificate › Export, as a .p12 with a password): a new
  certificate means macOS asks for the microphone once more.

`bash scripts/package.sh` builds without a key too: then there is simply no update archive.

