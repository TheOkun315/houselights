# What's new in LightUsher

LightUsher was called HouseLights until version 0.73.1, and the notes of those versions say so.

Version numbers: **1.0.1, 1.0.2** fix things and add nothing new to learn. **1.1, 1.2** add features. **2.0** only if show
files ever had to be converted. Before 1.0 the app is in beta. The touch panels have their own program number, given with
each release.

## 0.102.0

**Sunrise and sunset by your town, instead of coordinates.** In **Building › Set times**, type a city with its state or country beside
**The building is at**, such as "Salem, Oregon" or "salem or", and press it in the list.

- About 172,000 towns of the whole world are in the app, so the search works without internet. Towns from about 1,000 people up are in it; for a
  smaller one, pick a neighbour: the sun sets there at nearly the same time.
- Coordinates pasted from a map still work. Until a town is picked, it is the city of the Mac's time zone, and the field now says which one that is.
- The towns are from GeoNames (geonames.org, CC BY 4.0).

## 0.101.0

**The Building screen folds, like Remote.** The rooms' buttons stay on top; the parts that are set up once are one line each.

- **Lights and switches, Set times, Hubs and Home Assistant** open with a press on their name. Folded, they still say how many there are, what comes next and what does not answer. What is
  open is remembered on this Mac.
- **Each set time is one line,** such as "at sunset · Lobby · turns on, every day". Press it to change it. The line says what is kept, so a mistake is easy to see.
- A part opens by itself when it has something to ask: a board plugged in, a hub found on the network, a light being added.
- Spanish and Korean: a room that is off says so ("Apagado"), not "turn off".

## 0.100.1

**Set times for the building's lights keep what you choose.** Changes made quickly one after another could undo each other: the window went on showing "At sunset" and "Turn on" while
"22:00" and "Turn off" were kept, or a day was missing. Found at home with four real lamps.

- **Please look at your set times on Building once after this update.** What you see there now is what is kept; anything that was lost has to be chosen again.
- A change that could not be kept no longer stays on the screen as if it were.

## 0.100.0

**A building hub can stand on its own.** It now has a web page, so it can be set up with a phone and used without LightUsher, for example with Home Assistant alone.
Hub program 24, its Wi-Fi board's program 4. Tried on two real hubs, the main one among them, and with both programs on a Mac; **not yet tried**: joining the hub's own little Wi-Fi with a real phone.

- **Press the button on the hub's board briefly** and its screen shows a code, good for ten minutes. A new hub opens a little Wi-Fi network of its own, with that code as the password;
  one that is on your Wi-Fi shows its address. The page is in English and Spanish.
- **On the page:** choose the Wi-Fi (one that does not work is given up, and the one before comes back), add, name, switch and remove lights, and allow or disconnect LightUsher and Home
  Assistant. Both can use the hub at the same time, and the lights stay whatever you change.
- **Two ways to start over:** "Forget Wi-Fi and apps" keeps the lights; "Erase everything" also forgets them, and has to be confirmed with the button on the hub.
- **LightUsher lists hubs it finds on the network** on Building, and adds one with the code from its screen. No cable needed.
- **The hub knows what its lights are called**, and a name given on its page is the name in LightUsher too.
- **The hub's screen shows Home Assistant** beside LightUsher.
- A XIAO ESP32-C5 finds the board that does its Wi-Fi on either pair of pins, D6 and D7 or D9 and D10, so that it fits the printed base. Not tried on a real board yet.
- **Changing the main hub no longer stops halfway** when the old one is on Wi-Fi with two boards: its last answer was lost, and the building was left without a main hub (the others kept the
  lights going, and the button on Building repaired it).
- **Two main hubs can be settled.** When two hubs were both set as the main one, neither could be picked on Building, and a third that took the place sent only one of them away. Now
  Building says so, one button keeps the right one, and every other one becomes a repeater, now or when it is plugged in again.
- **A new board without any program is found.** An empty ESP32-C3 starts over every second or two and drops off USB each time, so LightUsher never offered to set it up. Now it says which
  board it is, and whether it becomes the hub (MAIN) or its Wi-Fi board (HELPER).
- **The hub's screen is half as bright**, and its picture moves by a dot every five minutes, so that it does not burn in.
- Everything said on the page travels encrypted, with a key made for each visit. Ordinary parts of it were reviewed by ChatGPT, and what it found was fixed before this release.

## 0.99.2

- **A building hub has its own button for adding a switch or plug**: the small BOOT button on its board, held for a second. It works with the Mac off too. Its light and its screen
  say that something may join for two minutes, and so does LightUsher; held again, it stops. A mere touch does nothing, and on a repeater the screen says "Main hub only".
  Hub program 22.

## 0.99.1

What a third building hub, made of an ESP32-C6 and an ESP32-C3, showed on the day it was built. Hub program 21.

- **A hub of an ESP32-C6 and an ESP32-C3 works**: 130 of 130 orders to real plugs as the main hub, which it became in place of a C5 with every light.
- **Opening LightUsher no longer restarts a board on USB.** For a moment both its signal lines stood in the way that means "start again". A hub or a panel on this
  Mac's USB now runs straight through it.
- **A hub that hears nobody puts itself right sooner**, also while a switch or plug is being added, and the adding then goes on.
- **A repeater that never got onto the lights' network says so**, with what to press. It used to say "ready", or even that it was taking over.
- **While a hub takes an update, LightUsher says so**, and does not offer to put another one in its place.
- **"Same Wi-Fi as the panels" is there for repeaters too.**
- **What was removed stays removed.** A light taken off the list, or a hub that once was the main one, could come back as a nameless light when something else joined.
- **Its coloured light says how it is**: blinking blue while something may join, amber when something is wrong, dark when all is well.
- **The ESP32-C6 "Super Mini" is a hub's board like the XIAO ESP32-C5**: LightUsher puts the program on a new one and updates it over Wi-Fi.
- **No red line across the window when a hub is plugged in**: for a moment it was there twice, over USB and over Wi-Fi.

From a review of 0.99.0 by ChatGPT:

- **Undo in the help window stays in the help window.** It took back what was typed in the search, and could also take back a change to the show behind it.
- **A macro that is running can be stopped**: **Stop** beside its button, on Live and in the service view. The lights stay as they are. Pressing the macro itself starts it again,
  as before; a repeating one and a song still stop with their own button.
- What a hidden tool is doing stays in reach: the building's next set time with **Skip**, **Tap** and **Follow** (and the T key) while something runs by the beat, and the stop of
  a microphone test.
- **Leave hidden** is remembered for the show's file, not for its name: two shows may both be called "My show".
- The help comes up in the language chosen now, also when its window was open already.

## 0.99.0

Two things that make LightUsher easier to learn.

- **Choose the tools you see.** **LightUsher › Settings… › Show these tools** has a tick for **Presets**, **Effects and macros**, **Concert songs**, **Stage lights at set times** and
  **Building lights**. A Mac that has used LightUsher before keeps all it had. A new one starts with lights, stage, scenes and cues, and says where the rest is.
  - A tick only shows or hides. Nothing is deleted, and what was set up goes on working. Blackout, Panic, the master, house lights, the safe look, **Look before**, a running macro
    with its stop, and what comes next by the clock with **Skip** are never hidden.
  - **When a show uses a tool that is off, LightUsher says so**: at the top of the window, with **Turn on** and **Leave hidden**; in the import window, with a tick for each tool to
    turn on with it; and with a line that stays where the tool would be ("Presets: switched off on this Mac. This show has 28.").
- **Help with a search.** **Help › LightUsher Help** (⌘?) opens the tutorial, the volunteer guide and a page for each screen and each kind of equipment in a window of its own. It is
  inside the app, so it fits the version you have and needs no internet. The search knows other words for things ("dim", "brightness" and "fade" all find the master) and forgives a
  wrong letter. The **?** in the top bar opens the page about the screen you are on. In English and Spanish; other languages get the English pages.

## 0.98.0

- **The hub's lights in Home Assistant, also with the Mac off** (hub program 19). For whoever already has Home Assistant: put LightUsher's add-on into it once, press **Copy the code
  for Home Assistant** under **Building**, and paste it there. The lights appear with their names and rooms. No broker, and nothing is paired again. How:
  [hub/home-assistant](https://github.com/TheOkun315/lightusher/tree/main/hub/home-assistant). Tried with a real Home Assistant, two real hubs and two plugs: 128 of 128 orders, also through the second hub
  while the main one was silent. Not tried: Home Assistant on another computer.
  - The code lets it switch these lights and see how they are, and nothing else: no set times, no updates, no stage lights. The hubs' own key stays on this Mac.
- **A light that does not answer within 2.5 seconds is asked through the other hub too**, from LightUsher as well. Just after the main hub had been away, a far lamp did not
  answer it for half a minute, while the second hub reached it all along.
- With two hubs, a lamp could for a moment show as it was long ago, after the second hub had stood in. No longer.

## 0.97.1

Nothing new to learn: two reviews of the hubs and of the Home Assistant connection, and what they found put right (hub program 18).

- **Set times survive more.** A hub that starts again keeps its clock, so with the Mac off and no internet its set times still come (seen on a real board: right to the second).
  One that was deaf at a set time does it after its restart, unless somebody asked for something else since. A time that comes in the 50 seconds before a repeater is sure that
  the main hub is gone is now done by the repeater; before, nobody did it. New set times are never applied to minutes already past.
- **Skipping what comes next** also reaches a hub that was away when you pressed it, also after a restart of LightUsher.
- **"Make it the main hub" is safer.** The new hub no longer starts again by itself in the middle of it, LightUsher notes who steps down before it happens rather than after, and
  an older copy of the main hub can no longer be saved over a newer one.
- **Set times were tried on real hubs for the first time**, with one plug: about a second after the minute, also right after a restart; with the main hub gone silent 15 seconds before,
  the second one did it 23 seconds late.
- **Home Assistant:** an order given at the very moment you connect to another Home Assistant can no longer reach the new one.

## 0.97.0

- **A second 4-inch touch panel** (panel program 54): the one with an ESP32-32E (LCDwiki E32R40T), about $2 dearer than the 2.8-inch. Under **Remote › Touch panels**, a blank one
  shows as 2.8-inch at first, for the USB chip is the same: press **Install for 4-inch, ESP32-32E**. UNTESTED: the first real one is on its way. All panels now draw large
  pieces in strips when memory is short, instead of straight on the screen; all 164 pictures are the same as before.
- **A hub that hears nobody notices it and starts again** (hub program 17). Twice today the main hub came out of a restart deaf: it was on Wi-Fi and sent its orders, but
  took in nothing, and no light did anything, until the next restart. The repeater stood in for it, as it should. Now a hub that has asked in vain for a minute starts again
  by itself; when that does not help, after ten minutes, an hour, and then every six hours. What makes it start like that is not known: 2 of
  some 190 restarts. Tried on the real hub with a program that pretends to be deaf: it starts again after a minute, and does not go on doing so.
- A hub that steps down takes a Zigbee address nobody has seen before, each time.
- Under a new 2.8-inch panel, each question ("A 2.4-inch board?") stands on its own line with its button, and "Open {section}" says **Open Building** again.
- For finding faults, a hub says how things stand on its Zigbee network (`ZIGBEE`, see `hub/firmware/src/main.cpp`).

## 0.96.0

- **Lights that Home Assistant already switches can stand in the same rooms** (tried with a real Home Assistant and its make-believe lights). Under **Building › Home Assistant**, give
  its address and an access token made there, then choose lights and switches. They get names and rooms like the hubs' own, and work from **Building**, the phone remote and a
  touch panel that controls one room, while LightUsher is open. LightUsher shows what Home Assistant says of them, also when somebody else switches them. No hub is needed for it.
  - The access token stays on this Mac, in a file that only this user can read. It is in no show, copy or report.
  - Set times switch only the lights of a hub: those work with this Mac off. For lights of Home Assistant, set the times there.
  - When Home Assistant is away its lights show as unknown, and nothing it does can hold up the stage lights.
- **A main hub that hands its place to another comes back as a repeater** (hub program 16). It could not: both had the same address on the Zigbee network. Found by pressing
  **Make it the main hub** on two real hubs, which now works both ways: 12 of 12 orders were confirmed after each change.
- After a power cut a repeater gives the main hub its time to speak before it says that it takes over.
- Tried on real boards for the first time: both boards of a hub take their updates over Wi-Fi, and lights go on switching meanwhile (59 of 63 orders).

## 0.95.1

- **Updating a hub over Wi-Fi is safer** (hub program 15, Wi-Fi board program 3), after a review by ChatGPT:
  - Set times happen and lights still switch while the hub takes its new program, which takes most of a minute. A set time that falls in its restart is made up for.
  - After an update of the Wi-Fi board that failed, everybody can call again. Before, eight open connections could keep all others out until it was restarted.
  - The Wi-Fi board keeps a new program only once LightUsher has reached the hub through it. Otherwise it goes back to the one before by itself.
  - Somebody who calls while a broken-off update still waits never hears what was meant for the one before.

## 0.95.0

- **A broken main hub can be replaced without adding any light again** (hub program 14). LightUsher keeps a sealed copy of the main hub's place on the network. **Building ›
  Make it the main hub** gives that place to a repeater, or to a new board: about ten seconds, with every light and set time. The old hub becomes a repeater by itself if it ever
  comes back. While both are there, the same button changes their places. On real boards and plugs 12 of 12 orders were confirmed afterwards, also after a
  power cut. Both hubs need this program first.
- A hub on USB took no line longer than 256 letters, such as a set time that names many lights. Now it does.
- **Building** shows what the second hub says of the set times while it stands in.

## 0.94.0

- **A second hub takes over when the main one fails** (hub program 13). It knows the lights and the set times from LightUsher, notices within a minute that the main hub
  is silent, switches in its place, and steps back when that one returns. Nothing has to be paired again. On real plugs, with the main hub's radio off, 14
  of 14 orders were confirmed. **Building** says which hub takes over, and when one is doing so. To be reached from the Mac meanwhile it needs Wi-Fi too; the set
  times it does without. Not yet: replacing a main hub that is broken for good.
- **Skip** reaches the second hub as well. Chinese uses one word for a hub everywhere.

## 0.93.0

- **LightUsher › Settings…** (⌘,): the language, what quitting does and opening at login are there now, instead of in the menu itself. New: **Show these
  tools**, where a part that this Mac does not need is switched off. Off only hides it; nothing is deleted, and what it does goes on.
- **Building lights (Zigbee)** is the first such switch, off on a new Mac. A Mac that has hubs or room lights already keeps them on. When a hub is plugged in
  and nobody has chosen yet, LightUsher offers it.
- **Building** is a tab of its own: every room as a big button, the lamps and their names, set times, and the hubs, which were on Remote. Rooms are off Live;
  only a set time in the next half hour still shows there, with **Skip**, as people may be in the room.
- A new hub that gets its program while the main one is connected becomes its repeater by itself.

## 0.92.0

- **A hub of two boards takes updates over Wi-Fi, both of them,** with the one **Update hub** button: the Wi-Fi board first, then the hub.
  A new program that nobody can reach gives way to the old one by itself, on either board.
- **LightUsher puts the program on a hub's Wi-Fi board:** plug an ordinary ESP32 or an ESP32-C3 into the Mac by itself, and press **Install the Wi-Fi
  program** under **Remote › Zigbee hubs**. UNTESTED on a real board; the C3 also in use.
- **Hub program 12 and Wi-Fi board program 2:** what the two boards say to each other is numbered, checked and sent again when it got lost, so an
  order arrives once and in order. When either one restarts, both begin anew, and nothing from before is done twice. A stranger on the network
  cannot take all of a hub's eight places. When the Wi-Fi board fails, the hub does its own Wi-Fi after a minute. Tried with both real programs on a Mac
  joined by a wire that loses and garbles; on real boards only the hub's half has run so far. **The two programs go together: put both on.**
- The printed booth card said that a click on a cue jumps to it. A click selects it, and a double-click starts it.

## 0.91.1

- **A new Zigbee hub needs no other program any more:** plug a XIAO ESP32-C5 into the Mac, and press **Install the hub program** under **Remote ›
  Zigbee hubs**. LightUsher asks the board what it is before it writes. UNTESTED on a board straight from the bag.
- **Arranging the stage evenly:** a line in the middle both ways, with the grid spreading out from it. Things stand by their middle, so whatever their
  width they can be exactly in the center (an odd width used to stop half a step beside it). A corner makes a box bigger or smaller evenly on both
  sides; with Option only the side you pull. A line lights up when something is in the middle or in line with another thing. Buttons put what is
  picked in the center or draw it again mirrored on the other side, and its size and place are numbers you can type.
- **Where lights land:** the size is a number too, to type the same for several lights. A new spot is as big as the last one.
- The stage no longer jumps when a drawing is picked.
- **Hub program 11** sends an order that got lost again within a third of a second, and searches for a lost Wi-Fi network seldom. **Not good enough
  yet:** with Wi-Fi in use, about one order in ten on real plugs is not confirmed within five seconds. One radio cannot do both well.
- **A hub of two boards:** an ordinary ESP32 beside the hub does the Wi-Fi, over two wires, and the hub's radio is all for the lights. On two real
  plugs 240 of 240 orders were confirmed within a second. How to wire it: `hub/README.md`.
- **Real plugs work with the hub:** some were sent away 15 seconds after joining, some did not switch after a restart, and an order could
  arrive after the one that came later. All found on the first real plugs, and fixed.
- **Every hub has a number of its own.** Two boards from one batch could have the same one. A hub from before shows up as a new one once: take the old
  entry off the list.
- **An extra hub is called a repeater,** in the app and on its own screen. It needs no Wi-Fi, and no longer shows up as a light. A hub on USB
  is updated over the cable.
- Stage: a drawing brought over from the other view goes under the smaller ones on it, copying lights while the views slide keeps their
  places right, and importing a show keeps a drawing's two shapes together.

## 0.91.0 Beta (29 December 2026)

- **Zigbee hubs have a place of their own on Remote,** below the touch panels, also before the first one is there. The button is now called **Set up hubs and rooms…**, here
  and on **Live**, and it adds plugs as well as switches.
- **The first building hub has run on a real board,** a XIAO ESP32-C5: it starts, keeps its name, opens its Zigbee network, gets its Wi-Fi over the cable, and
  is found again without it. UNTESTED: a real switch or plug, and several hubs together.
- **Hub program 9:** the board's extra memory stays off, since this chip can hang on a restart with it, and a hub can say how it is doing (`HEALTH`).

## 0.90.3 Beta (29 December 2026)

- **Pools of light melt into one wash:** a row of lights side by side shows as one even band of light, without brighter stripes where they overlap. Different colours on
  one place mix as light does, red and green to yellow.

## 0.90.2 Beta (29 December 2026)

- **The pools of light on the stage are see-through:** a soft tint that fades out from the middle, fainter as the light is dimmed. Where several fall on one place they no
  longer add up to a solid colour, so what is drawn underneath can always be read.

## 0.90.1 Beta (29 December 2026)

- **The microphone is let go when listening stops.** After **Listen** in **Light show from a song**, or with a chosen sound input in the level meter and in following
  the band, the microphone stayed on until LightUsher quit. Nothing it heard was kept or sent anywhere. The fault was in a sound library, which is updated.

## 0.90.0 Beta (29 December 2026)

- **Forward and Backward for drawings on the stage:** in **Arrange stage**, pick a drawing and move it over or under the next one it overlaps, so that a platform no
  longer covers whoever stands on it. Each view has its own order.
- A new drawing goes under smaller ones that lie on it, and drawings brought over from the other view come with the biggest at the bottom.

## 0.89.0 Beta (29 December 2026)

- **Drawings on the stage slide and change shape too** when you switch between **From above** and **From the front**: a deep platform becomes its low front edge.
- **A drawing is now one thing with a shape in each view.** Its name, its place from left to right and its width are the same in both; how deep it is you set
  from above, how high from the front. A new drawing gets both shapes.
- **Arrange stage** has a button to add the drawings that only the other view has, such as those from a Lightkey project. **Delete** takes a drawing out of the
  view you are in.

## 0.88.1 Beta (29 December 2026)

- **Switching between From above and From the front, the lights slide to their other places,** so that you can follow each one, and the drawings fade in.
  With **Reduce motion** on in the Mac's settings they change at once.

## 0.88.0 Beta (29 December 2026)

- **The stage from above and from the front:** **Stage** and **Live** have a switch, **From above** and **From the front**. Left and right are the same in
  both. From above you set how far back a light hangs, from the front how high, down to lights that stand on the floor.
- **Arrange stage** works in both views, and each has its own drawings. **Where lights land** is in the view from above.
- **Lightkey's stage comes in as the view from the front,** which is how Lightkey draws it, with its platform, people and truss. From above the lights
  start out in the same places, for you to put right.

## 0.87.0 Beta (28 December 2026)

- **Where lights land:** on **Stage**, press **Where lights land**, pull a spot out of a light and let it go where its light really falls. **Stage** and
  **Live** then show it as a pool of light in its present colour, with a thin line from the light: see at a glance what a scene covers, and what
  stays dark. Several lights can be pulled together, and each spot has its own size. UNTESTED with real lights.
- **With a phone:** during **Check the lights** the phone shows the plan. Tap where the light lands, then go on to the next one.
- Spots are only for the plan: nothing that goes to the lights changes. Undo takes one back.
- **Lightkey's stage drawings are now a choice of their own when importing, and off at first:** Lightkey draws the stage from the front, and the plan
  here is seen from above.

## 0.86.0 Beta (28 December 2026)

- **Importing into a show that has something in it now asks what to do,** for every kind of file (Lightkey projects, LightUsher shows,
  spreadsheets, QLC+ and MVR):
  - **Merge and replace:** what is in both becomes the file's version, and everything that is only in your show stays. Before, a ticked part of
    a project or show took the place of the whole part.
  - **Merge and keep everything from both:** nothing in your show changes. Where a name is in both, the one coming in gets a short ID behind its
    name, such as **Blue/White 4563**.
- The window says beforehand which names that will be. Exact copies come in once, the same light at the same address stays one light, and a light
  whose channels are taken comes in without an address.
- What is in your show keeps working either way: cues, macros, MIDI notes, panels and phones still find it. **Undo takes an import back.**

## 0.85.2 Beta (28 December 2026)

- **Lightkey project import, the right colours:** where two presets of a cue set the same lights, the one lower in Lightkey's preset palette is now
  on top. Before, the later one in the cue covered the other, so a green could come in as blue. A note names each cue this matters for. UNTESTED
  beside Lightkey itself.
- **Presets with the same name** get the start of their Lightkey id behind it (**White 09B1**, **White 2D14**), the same each time you import, and
  the presets on **Stage** say which scenes use them.
- **More of the stage plan comes over:** lights that stand in two places, and the platform, musicians and truss, as boxes, when nothing is drawn on
  the plan yet.
- **Importing the same project again keeps what you added here:** descriptions, house lights, limits, shapes and lights out of order.

## 0.85.1 Beta (27 December 2026)

- **Ready for service?** also notices QLC+ when it is open (UNTESTED with QLC+), since only one app can use the DMX interface.
- **Another app is using the interface** is shown in the app's language again; 0.85.0 had it in English only. So is **No sound input found**.

## 0.85.0 Beta (27 December 2026)

- **Make first scenes**, for a show that has lights and no scenes yet: LightUsher makes a small set from the lights in **Patch**, for walk in,
  worship, prayer, message and walk out. It asks which lights shine on whoever is speaking, shows a picture of each scene, and changes nothing
  on the lights until you press one.
- It can also put them in the cue list, in the order of a service, and use the message scene as the **Safe look**. They are ordinary scenes, so
  everything in them can be changed.
- Later it is on **Live › Edit buttons**, beside **New scene**.
- **Two lighting apps on one Mac:** if the touch panel helper for another lighting app is installed, LightUsher stops it while it drives
  the panels, and starts it again when LightUsher quits or its panels are turned off.
- Texts in the app, the guides and on the website speak of "another lighting app" instead of naming one, except where a project is imported.

## 0.84.0 Beta (27 December 2026)

- **Service view**, one simple screen for volunteers with only big buttons: the scenes, **GO** with the next cue's name and note, **Look
  before**, **Safe look**, the faders, Master, **Blackout** and **Panic**. Open it with the button with four squares beside the padlock, or
  **Window › Service View…**.
- When you open it, tick which scenes and macros get a button. A scene you make later is there by itself.
- While it is open, nobody can change the show on this Mac by accident, and it is still there after a restart. **Leave the service view**, at
  the bottom right, brings everything back. Opening or leaving it never changes the lights.
- **Blackout** and **Panic** always stay in view in a very small window, also in the longer languages with **Follow** on. The rest of the top bar
  gives way, and can be scrolled sideways.

## 0.83.1 Beta (27 December 2026)

- **Ready for service?** also says that the safe look lights nothing when its only lights are marked out of order.
- A set time or a ProPresenter rule added while the safe look is on waits too.

## 0.83.0 Beta (27 December 2026)

- **Safe look**, a green button under **GO** on **Live**, for when something goes wrong in a service. One press brings up a scene you chose
  ahead of time, whatever is on: Blackout ends, Master goes to full, macros and effects stop, and every light that is not in that scene goes
  out, except the house lights, which stay as they are.
- While it is on, ProPresenter, set times, MIDI and cues that follow wait. **GO**, a scene or **Look before** lets them go on.
- Choose its scene in the list under **GO**. Phones then show the button too, a panel does when it is ticked in **Choose buttons**, and a
  MIDI note or the OSC message `/lightusher/safe` can press it. **Ready for service?** says when none is chosen, or when it lights nothing.

## 0.82.1 Beta (27 December 2026)

- **Arrange stage:** pressing **Draw again** or **Remove** twice very quickly no longer does it twice to the same drawings.
- A big **Dots** light that is drawn again no longer lands on top of itself.

## 0.82.0 Beta (27 December 2026)

- **Draw a whole arrangement again:** in **Arrange stage**, pick the drawings you arranged and press **Draw these 10 again** (or ⌘D). The same
  arrangement appears once more, below it or where there is room, already picked: drag it into place. **Remove 10 copies** takes the picked ones away.
- **The light itself brings its copies:** clicking or boxing the original, the one with the description, picks all its copies too. Click it again, or
  draw the box again, for only what you touched. A copy is still picked by itself.
- **One light can be drawn in up to 100 places** (13 before), and drawing many is no more work for the Mac than before. Version 0.81.1 and older
  show only the first 13.

## 0.81.1 Beta (27 December 2026)

Found by a review of 0.81.0:

- **Arrange stage:** after **Remove a copy**, the last drawing that is left is picked, not all of them; and Shift-click to let go of one no longer
  drags the others along.
- **The speaker in the dark:** a pulse, strobe, chase or flicker on lights that are off no longer hides the warning, and after the cues are moved
  **Ready for service?** still names the right ones.
- A touch panel that still shows its buttons of a moment ago can never move the wrong group.

## 0.81.0 Beta (27 December 2026)

- **Move any drawings of a light together:** in **Arrange stage**, a light drawn in many places is no longer all or nothing. Click one drawing,
  Shift-click more or draw a box, also across several lights, and drag just those; the rest stay put. The arrow keys move them too. A
  double-click picks a light with all its drawings.
- What moves together keeps its distances: it stops when the first one reaches the edge of the plan.
- **The speaker in the dark:** in **Walk through…**, tick the groups that should always be lit. A ⚠ marks each cue that leaves them dark, and
  **Ready for service?** names those cues. **Dark on purpose** is for a cue where it is meant, such as a video. It only tells you; no light changes.
- **Fixed, found by a review of the panel faders:** a fader taken off Live lost its tick under **Choose buttons** when another button was
  ticked; a level could get lost when a second button's levels were opened while the first was still on its way (panel program 53); and two
  groups can no longer be mistaken for each other. `panel/flash.sh --port` asks which board it is when the board does not say so.

Panel program 53.

## 0.80.0 Beta (27 December 2026)

Panel program 52, tried on a 2.4", a 2.8" and a 4" panel.

- **The faders of Live on touch panels:** under **Remote › Touch panels › Choose buttons**, tick **Stage lights** or a group with a fader on
  **Live**, such as Speaker. Its button shows how far up it is; a tap opens 0, 25, 50, 75 and 100, as **House lights** does, and the lights keep
  their balance. **Automatic** never adds them.
- **Fixed:** a 4" panel lying on its side with its words in Spanish restarted when its menu was opened (since panel program 49).
- `panel/flash.sh --port` loads one named panel when several are plugged in.

## 0.79.1 Beta (26 December 2026)

Found by a review of the new faders:

- Linked faders that share a light, such as **Stage lights** and Speaker, could leave that light a little darker than its fader said.
- A fader that is all the way down remembers its balance when the show is edited meanwhile.
- On a phone, a fader no longer disappears from under a finger when the faders are changed on the Mac.
- On the Mac, a slider stays where the hand has it when the lights answer late.
- The service log keeps one line for a MIDI or OSC fader that is moved, not one for every step.

## 0.79.0 Beta (26 December 2026)

- **A real fader box can move the faders on Live:** in **Remote › ProPresenter and MIDI**, choose **Move fader (keeps balance)** and then
  **Stage lights** or a group. Unlike **Set brightness**, which puts all its lights at one level, the lights keep their balance. Macros and OSC
  can do it too. Not yet tried with a real fader box.

## 0.78.0 Beta (26 December 2026)

- **The group faders are on phones too:** the button with three sliders, beside **House lights**, opens the ones that Live has, so you can
  set the speaker's light from a seat in the room. They stay folded away until then. Blackout stays in reach, also on a phone held sideways.
- On a very narrow phone, **Tap** no longer covers part of **Master**.

## 0.77.0 Beta (26 December 2026)

- **Faders for groups on Live,** beside the house lights' own: Speaker, PARs, Musicians, whichever you like. Select the lights on **Stage**,
  give the group a name and tick **Fader on Live**; one light alone can have one too. **Stage lights** (every light that is not a house
  light) has one by itself. The lights of a fader keep their balance, also after it was all the way down, and never jump. Under
  **Edit buttons** on Live you choose which ones are there.
- **Link faders,** as on a console: push in the small buttons beside them, their lights come on, and those faders move together.

## 0.76.0 Beta (26 December 2026)

- **Check the playlist…** shows what ProPresenter's playlist will start before the service does: every row, with the scene, cue or macro its
  rule starts, and the rules that fit nothing this week (a header spelled differently, for example). It only looks; nothing is started. You
  find it under **Remote › ProPresenter** and in **Ready for service?**, while ProPresenter is connected and has rules. Tried only against
  our stand-in, not yet with a real ProPresenter.

## 0.75.0 Beta (26 December 2026)

- **Live warns before the first press.** Until something is pressed, the lights keep the look they had, and the first scene, cue or level takes
  over all of them: any light that is not part of it goes dark. The stage picture on Live now says so, with **Ready for service?** beside it.
  Rest the pointer on a scene to see its look first. The words go away with the first press, and no button moves.
- **Ready for service?** says it too.

## 0.74.0 Beta (26 December 2026)

- **HouseLights is now called LightUsher.** Others already use the old name. It is the same app: your shows, settings, panels, phones and
  saved passwords carry over, and shows still open in the older versions.
- Touch panels show the new name after **Review updates** (panel program 51). Panels with an older program keep working.
- **If ProPresenter or another app sends MIDI to this Mac**, choose **LightUsher** as its destination once: the old name is gone from the list.
- Messages over OSC start with `/lightusher/`; `/houselights/` still works.
- An update from inside the app leaves the file in Applications called HouseLights. Rename it there if you like, with the app closed.

## 0.73.1 Beta (26 December 2026)

- HouseLights looks for its updates at houselights.theokun.com only. The read-me and these notes are tidied for everybody to read.

## 0.73.0 Beta (26 December 2026)

- **Effects in Edit scene**: pick the effects that run with a scene from a list, beside its presets, and take them out there. Before, an
  effect could only be dragged onto the scene. A new scene made from presets can have them from the start.

## 0.72.2 Beta (26 December 2026)

- **The phone remote fits a phone held sideways**: House lights, Master, Tap and Blackout stand in a column at the right, and the cues and
  scenes have the rest of the screen. Before, the bar at the bottom covered most of it.
- HouseLights looks for its updates at its new address, houselights.theokun.com.

## 0.72.1 Beta (26 December 2026)

- **Panels look for the Mac on larger networks too** (panel program 50): some routers give a building more than 254 addresses.
- An address that a panel found is kept only once HouseLights answers there.

## 0.72.0 Beta (26 December 2026)

- **Touch panels find the Mac again when its address changes** (panel program 49). A router can give the Mac another address at any time, and
  a panel on the wall used to stay unconnected until somebody plugged it in. Now it asks the network where HouseLights is, usually within ten
  seconds, and believes only the HouseLights it belongs to.
- **Mac's IP** in a panel's menu (swipe up): type the Mac's address on the panel, for a network where it cannot find the Mac by itself. The
  menu also says which address does not answer.
- **Update the panels while they are still connected**: only program 49 can do this.

## 0.71.0 Beta (26 December 2026)

- **The controls for selected lights open under the stage plan**, where presets are edited too. The presets on the right stay where they are
  when you press one, instead of being pushed down the column. **Done** closes the controls. What a light looks like on the plan, **Out of
  order** and **Never brighter than** are there under **Light set-up**.
- **Edit presets**, beside **Arrange stage**, opens the list of every preset, to pick one and change it.
- The plan no longer moves when you select lights: **Group these** went from the top row to the controls.

## 0.70.0 Beta (26 December 2026)

- **Take a cue out of the list with its ✕**, without **Edit buttons**. HouseLights asks first. The scene stays, the lights that are on stay
  on, and Undo brings the cue back. Not while the padlock is closed.
- **GO keeps its place** when the cue that is on is taken out: it goes on with the cue that came after, where it used to start again from the
  top of the list.

## 0.69.0 Beta (26 December 2026)

- **Fold the cue list.** The arrow before a cue folds it to one slim line, and **Fold all** does it for the whole list, so twice as many cues are
  in view while you drag. A scene dragged into the list arrives folded. HouseLights remembers it on this Mac.
- **Arrow keys on Stage**, while arranging: they move the selected lights or object by a small step, with Shift by a bigger one. Presses in a
  row are one step for Undo.
- Easier with the keyboard and VoiceOver: scenes and macros change places with ◀ ▶ under **Edit buttons**, all of **Remote** opens with the
  keyboard, a closed dialog gives the keyboard back to the button that opened it, and chosen lights, groups and channels say so.
- Fixed: a panel could be sent its update twice while it was starting again; a click on a cue that slipped a little did nothing; a phone's
  description of a light is kept until it is saved, however long the Wi-Fi is gone.
- Easier to read: **Blackout** and **Panic** are a deeper red while on, and the smallest and faintest texts are larger or brighter.

## 0.68.0 Beta (26 December 2026)

- **Panel updates no longer hold the window.** Close it at any time: the updates go on, on every screen, and **Panels 3 of 20** in the top bar
  opens it again. **Leave the others for later** stops those not begun yet, and panels that did not make it are named until you look.
- **Drag a scene into the cue list**, to the place where it should go, and **drag cues up and down**. No need for **Edit buttons**. A press that
  slips a little is still a press, and nothing moves while the padlock is closed.
- HouseLights' own update waits for panels being updated, and quitting warns when a panel is getting its program over USB.
- **Renaming a scene renames its cues too**, unless a cue has a name of its own. Buttons on panels and phones, MIDI, ProPresenter rules
  and macros go on working after a rename. Only OSC messages that say the scene's name (`/live/selected/cue/Worship/activate`) need the new one.
- The phone during **Check the lights**: a description typed while the Wi-Fi drops is kept and saved when it is back.

## 0.67.0 Beta (26 December 2026)

- **Say where a light is, from the phone.** During **Check the lights**, the phone has a field under the light's name: where it hangs and what
  it lights. It is saved in the show as the light's description, so you can put the light in its place on **Stage** afterwards. Undo takes it
  back, and while the padlock on the Mac is closed phones only read it.
- **Descriptions can be 80 characters** instead of 25. A show with a longer one than 25 does not open in HouseLights before 0.67.0: update every
  Mac that opens it.
- **The phone remote can go on a home screen like an app.** **Remote > Phones and tablets** shows how, with an address by this Mac's name that
  stays when its network address changes. Some Android browsers only make a shortcut. UNTESTED on real phones.

## 0.66.3 Beta (26 December 2026)

- **Phones say when the example service is open**, and that nothing pressed there reaches the stage lights.
- **Room panels are easier to find.** **Remote** shows **A room…** for a touch panel from the start, and says what it needs: a HouseLights hub
  and a wall switch with a room's name. UNTESTED with a real hub.
- A church that begins from the example and adds mostly its own lights is no longer held back as if it were the example.
- **Practice** does not begin while **Panic** is on, and a Master fade that ran when the example was opened goes on from where the stage is.
- German: the texts about Rooms say "Sie", like the rest.

## 0.66.2 Beta (26 December 2026)

- **Undo works while the cursor is in a text field.** ⌘Z took back typing only, so after a change it often seemed to do nothing. Now it takes
  back typing first, then the show's last change. The same goes for Redo.
- **Undo and Redo say what they did**, such as "Undone: scene WORSHIP", or that there is nothing to undo.

## 0.66.1 Beta (26 December 2026)

- **Fixes a serious mistake in 0.65.0 and 0.66.0: please update.** They could take a church's own show for the example, when its lights
  were at the same addresses, and open it in practice: presses on the Mac did not reach the lights until **End practice** was pressed. The
  example is now known by a mark in its file, never by its lights.
- **Nothing in the example service reaches the stage lights**, wherever it is pressed: this Mac, a phone, a panel, not even **Panic**. The
  stage keeps the look it had until you open your own show and press something. Before, phones and panels could send its levels.
- **Practice** ends more safely: for two seconds after **Panic** has ended it, presses in the window are refused, since they were still
  meant for practice. It does not begin while a channel is held on **Monitor** or the lights are being checked.
- HouseLights closes for an update even while its menu in the menu bar is open.
- **Stage** shows the real lights again as soon as practice ends, also when a look was being prepared off stage.

## 0.66.0 Beta (26 December 2026)

- **Importing your lights after looking at the example starts clean.** **Import lights…** opens a new show for them first. Before, they
  landed among the made-up church's cues, and practice stayed on, so the buttons did not reach your lights.
- **Rooms:** set times that could not be saved no longer count. The ones before stay in force, as the message says.

## 0.65.0 Beta (26 December 2026)

- **Practice.** **Help › Practice**, or **Practice with the buttons** in **Walk through…**: press every scene, **GO** and fader on this
  Mac while the stage lights stay as they are. A striped bar on every screen says so, and **Ready for service?** warns while it is on.
  Phones, panels, set times, ProPresenter, MIDI and OSC still change the real lights. **Panic** is always real, wherever it is pressed,
  and ends practice. UNTESTED with real lights.
- **The example service opens in practice**, so nothing you press on this Mac sends a made-up church's levels to your stage.

## 0.64.0 Beta (26 December 2026)

- **An example service, one click away.** **Help › Example Service** opens a made-up church with its lights, scenes and cues, to practise
  or to show somebody around. HouseLights keeps a copy of the show that was open; **File › Open Recent** brings yours back.
- **A better first start.** With no lights yet, the card on **Patch** offers three ways to begin: open a show, bring the lights over from
  another app, or look around in the example. It no longer warns about house lights before there is any light.

## 0.63.0 Beta (26 December 2026)

- **Walk through the cues before the service.** **Walk through…**, at the top of the cue list on **Live**, shows each cue's look on the
  stage picture, one after the other, as GO would build it up. Nothing goes to the lights, so it works at home without the DMX interface.
  - It says when a cue goes on by itself, when every light is off, when a cue looks the same as the one before, and which lights are
    still on from an earlier cue.
  - The note about when to press GO can be written there. While **Live** is locked it is only shown.

## 0.62.1 Beta (26 December 2026)

- **The app no longer holds the names of the folders it was built in.** Nothing changes in how it works.
- The README's steps for installing on several Macs are for any church now.

## 0.62.0 Beta (26 December 2026)

- **No flash of the wrong colour when a light is changed again on its way out.** A light that goes dark changes its colour for the next
  scene once nobody can see it. When its brightness was changed again before that, by another press or a fader, the colour still changed
  at the old moment, in sight. Now it waits until the light is dark, or fades along when the light comes up again.
- **Only by hand stops a macro that is running.** It went on changing the lights, although the line on **Live** says that nothing does.
  A macro pressed after that runs as always.
- **Thousands of presses in any order** are now part of the tests: no light may jump, and Panic and Blackout always work.

## 0.61.0 Beta (26 December 2026)

- **A card for changing back to the other lighting app in the middle of a service**: one page, in English and Spanish, to print and put by the Mac. It
  first asks whether it is only one thing, then goes through the change step by step. UNTESTED at church: practise it once with nobody
  in the room, and write the date on it.
- **A Help menu** with the booth card, the volunteer guide and that card. They are inside the app, so they are there when the paper is
  not.

## 0.60.0 Beta (26 December 2026)

- **Find a scene by typing.** On **Live**, ⌘F (or **Find…**, in a show with many buttons) looks for a scene, cue or macro by a part of
  its name, or a cue by its number. Return starts the one that is marked. The stage stays in sight, and nothing starts before Return.
- **Save a Report** leaves out the words of the note for the next volunteer, and where the building is. In 0.58.0 and 0.59.0 a report
  could have them in it. A note with several lines is now one line in the service log.

## 0.59.0 Beta (26 December 2026)

- **The building's lights at sunset and sunrise.** A set time in **Rooms › Set up rooms…** can go by the sun: "at sunset, 15 min
  before, the lobby turns on". The main hub works it out for every day of the year, also with the Mac off. HouseLights guesses where the
  building is from the Mac's time zone; coordinates copied from a map are better. Hub program 7: press **Update hub**. UNTESTED on a real
  board.

## 0.58.0 Beta (26 December 2026)

- **A note for the next volunteer.** "Wash 3 flickers, leave it out": **File › Note for the Next Volunteer…** puts a few words at the
  top of **Live** on this Mac. They stay, whichever show is open, until somebody presses **Done**. **Ready for service?** mentions them,
  and the service log keeps them.

## 0.57.0 Beta (26 December 2026)

- **Cues from a past service…** Ran the service by hand from the scene buttons? HouseLights now notes which scene was started when. Under
  the cue list, while **Edit buttons** is on, pick the day, untick what does not belong, and next time **GO** is enough.
- **Back to its look.** Somebody started another scene in the middle of a cue? One press beside **Current** starts the cue's own scene
  again. The cue says **Current** then, and **On** only while its scene is on.
- The next cue names the lights marked out of order that it would use.

## 0.56.0 Beta (26 December 2026)

- **Only by hand.** A prayer runs long, and the lights must not change under it? One switch on **Live**, and on phones, holds everything
  that changes the stage lights by itself: set times, ProPresenter, MIDI from other programs and cues that follow. Your own presses
  work as always, and nothing that was missed starts late.
- **Who changed the lights?** The same line on **Live** says what changed them last when it was not a press on the Mac: a phone, a
  panel, a set time or ProPresenter, and when.
- After opening another show, a fader that was still moving no longer ends **Holding the look** and turns the stage dark.
- A set time or ProPresenter in the very moment of a Panic no longer takes the lights back from it.
- Hubs for the building's lights (UNTESTED with a real hub): set times survive a failed save, a new program that cannot reach the
  lights is given up again, and a main hub that is only unplugged is not replaced by accident.
- The guides were checked word by word against the app.

## 0.55.0 Beta (26 December 2026)

- **Into other scenes…** One light too bright, or the wrong white, in every scene? On **Stage**, set it right once, press **Into other
  scenes…** and tick the scenes: they all take its brightness, its colour or both. A light that is off in a scene stays off there,
  presets stay as they are, and one Undo takes it all back.

## 0.54.0 Beta (26 December 2026)

- **Ready for service? looks by itself.** In **Monitor › Ready for service?**, tick **Look by itself before each service** and choose the
  time and days. HouseLights then runs the check on its own and speaks up only when something is wrong: along the bottom of its window,
  beside its menu bar icon and in the Dock. The notice goes away as things are put right.

## 0.53.0 Beta (26 December 2026)

- **A light replaced by another model keeps its scenes.** On **Patch**, click a light's device type and choose the new one: its name, place
  and address stay, and every scene and preset is translated to the new model's channels. Also for a light set to another channel mode.
- **Never brighter than…** on **Stage**: a limit for one light that glares or stands too close. Scenes stay as they are.

## 0.52.0 Beta (26 December 2026)

- **Gentle flashing.** A tick in the Strobe effect keeps every effect in the show at 3 flashes a second or fewer, for people with
  photosensitive epilepsy. Effects on the beat take every second beat instead, so they stay with the music. It is off in shows you
  have; a light's own built-in strobe is not slowed.
- **Patch says which channels two lights share** when their addresses overlap. It printed “[object Object]” there.

## 0.51.0 Beta (26 December 2026)

- **Prepare off stage.** Make or mend a scene in the middle of a service without anybody seeing it: on **Stage**, press **Prepare off
  stage**. The lights keep their look while you change the picture, record or update a scene, or edit a preset. **Put on stage** fades
  the lights to what you made; **Close** leaves them alone. Scenes, cues, ProPresenter, panels and phones keep working meanwhile.

## 0.50.0 Beta (26 December 2026)

- **Rooms at set times.** "Every evening at 10:00, the whole building off": under **Live › Rooms › Set up rooms… › Set times**, for one
  room or all of them, on the days you choose. The building hub does it by itself, so the Mac can be off. **Live** says what
  comes next, and **Skip** leaves it out once, for an evening that runs late.
- **All off** in the **Rooms** row turns off every room at once. It takes two presses, because somebody may still be in one.
- Hub program 5. Tried with the hub's own program on a Mac, not with a real hub or switch yet.

## 0.49.0 Beta (26 December 2026)

- **See a look before you press it.** On **Live**, rest the pointer on a scene, a cue or **GO**, and the stage picture at the top shows
  how the stage will look, in a dashed frame with the name on it. Nothing changes on stage. Move away, or press anything, and
  the picture shows the stage as it is again.

## 0.48.0 Beta (26 December 2026)

- **Check the lights…** in **Monitor › Ready for service?** and on **Stage**: one light at a time comes on in white and slowly
  breathes, and you press **Works** or **Not working**, on the Mac or on the phone remote while you walk around the room. At the
  end you get the list of those that do not work, and can mark them out of order on the plan with one press. Any scene, cue,
  Blackout or Panic ends it at once, and the look comes back as it was. Not tried on real lights yet.

## 0.47.0 Beta (26 December 2026)

- **Room panels work with the Mac off.** When HouseLights does not answer, a room panel switches its lights through a building hub by
  itself, and says **Hub** at the top. When HouseLights is back, it goes back to it. Panel program 48 and hub program 4. Tried on
  all three kinds of panel with a stand-in hub, not with a real one yet.

## 0.46.1 Beta (26 December 2026)

- **A light removed from a building hub stays removed,** also after the hub restarts, when the hub was away, and when it is one half
  of a double switch. Hub program 3, which also gets back on Wi-Fi more reliably and refuses to forget its lights by a wrong press.

## 0.46.0 Beta (26 December 2026)

- **Building hubs need no cable to the Mac.** Plug a hub in once, choose its Wi-Fi under **Live › Rooms › Set up rooms… › Hubs**, then hang
  it anywhere on a USB charger. HouseLights finds it by itself and updates it over Wi-Fi. Hub program 2. Not tried with real hubs yet.
- **Ready for service?** names a hub that does not answer.

## 0.45.0 Beta (24 December 2026)

- **An answer to a phone:** beside **Seen**, a message at the Mac has **Somebody is coming**, and the phone it came from shows that.

## 0.44.0 Beta (24 December 2026)

- **A PIN for messages only:** on **Remote**, under **Phones may send messages**. A phone with it, in the nursery for example, can write
  to the Mac and to panels, and nothing else: no scenes, no Blackout, and it is not even told what the lights do.

## 0.43.1 Beta (24 December 2026)

- **Save a Report** leaves out the words of a message waiting at the Mac too. In 0.43.0 only, a report saved before **Seen** was
  pressed had them in it.

## 0.43.0 Beta (24 December 2026)

- **A phone can write to the Mac itself,** for whoever sits at HouseLights; no touch panel is needed. The message stays at the top of
  the window, on every tab, until **Seen** is pressed, and the phone then says so. When another app is in front, the menu bar shows
  how many messages wait (never the words) and the Dock icon jumps once.
- To the Mac, a message can be in any language. Touch panels still have only Western European letters.

## 0.42.0 Beta (24 December 2026)

- **Phones can send messages to panels:** tick **Phones may send messages to panels** under the PIN on **Remote** (off at first), and a
  phone in the nursery can write to the panel at the sound booth. It shows whether its own messages were seen and can take them back,
  and never shows what others wrote.
- The service log says "GO: Welcome" for a cue started from a phone, no longer "GO: Go to Welcome".

## 0.41.0 Beta (24 December 2026)

- **ProPresenter can start the cues made from its playlist:** one tick in **Cues from ProPresenter…**, and each cue starts when
  ProPresenter gets to that part or item. **GO** still works at any time, and a cue already on is not started twice. Making next week's
  cues takes last week's rules away with them.
- Away from Live, the top bar says how many panels have seen your message.

## 0.40.0 Beta (24 December 2026)

- **Cues from ProPresenter…**, under the cue list: the order of service is already in ProPresenter's playlist, so HouseLights makes the
  cue list from it. It guesses a scene for each row; you tick what should be a cue, check the scenes, and press one button. Cues with
  the same name keep their note, fade and waiting time, and Undo brings the old list back.

## 0.39.0 Beta (24 December 2026)

- **A message to several panels at once:** **Message panels…** on Live has a button for each panel, and **All that are on**. Live shows
  who has seen it, panel by panel.
- **How long a message has waited** stands beside it, in amber from three minutes. **Take it back everywhere** clears it from every
  panel, when nobody comes or the matter is settled.

## 0.38.0 Beta (24 December 2026)

- **Save a Report…**, in the HouseLights menu and in Monitor: one file to send to whoever helps when something is wrong, with the
  service logs, the show and how everything is connected. The PIN, Wi-Fi names and passwords are left out, and HouseLights only
  saves it: you decide who gets it.
- **Ready for service?** also says whether HouseLights opens by itself after a restart, and whether a desktop Mac starts again after a
  power cut.

## 0.37.0 Beta (24 December 2026)

- **Open at Login**, in the HouseLights menu: HouseLights opens when the Mac starts and goes back to the last look, for a Mac that
  restarted after a power cut. Off until you tick it. Needs macOS 13 or later.

## 0.36.0 Beta (24 December 2026)

- **A cue sheet to print:** **File > Cue Sheet…** (⌘P) opens a page in the Mac's browser with the cues in order, when to press GO,
  the scenes with their colours, the set times and the ProPresenter rules. Print it, or save it as a PDF, in the app's language.

## 0.35.0 Beta (24 December 2026)

- **A loose cable to the lights is seen by everyone.** When the DMX interface was connected and goes away, **Lights not connected**
  shows in red in the window, beside the icon in the Mac's menu bar (so also while ProPresenter covers the window), on phones, and
  on a touch panel when somebody taps it. Before, a phone or panel showed a scene as on that never reached the lights. What was
  pressed meanwhile reaches them when the cable is back.

## 0.34.1 Beta (24 December 2026)

- **Earlier versions belong to their file.** A show made from another one with **Save As** was offered the other show's versions as its
  own. Each copy now says which file it was of, and another show's copy opens as a show of its own.
- **Back on two phones at the same moment** goes back one cue, not two.
- An update of HouseLights alone no longer makes a new copy of an unchanged show, which pushed older ones out.

## 0.34.0 Beta (24 December 2026)

- **Earlier versions:** **File > Earlier Versions…** lists how the show was before, with the date and what is different now, such as
  the scenes by name. Pick one to go back to it; **Undo** returns. The phone remote's PIN stays as it is.
- **Older versions are kept longer:** the last one of each day for 60 days of use, besides the newest 30. While HouseLights stays
  open, one is also kept before the first change after half an hour, not only when it starts.
- The windows for bringing in another show said that Undo brings the current one back. It does not; they now name Earlier Versions.
- **A silent 4" panel is recognised more surely** before its USB connection is reset.

## 0.33.0 Beta (24 December 2026)

- **Cues on phones:** with **Phones may run the cue list** ticked on **Remote**, a phone shows the current cue, the next one with
  its note, **GO** and **Back**. Two people who press GO at once start one cue, not two.

## 0.32.0 Beta (24 December 2026)

- **A 4" panel that goes silent on USB comes back by itself.** When HouseLights was closed or stopped at the wrong moment, the
  board's USB could stop answering until the cable was pulled, and it was then shown as a board without a program. HouseLights
  now notices and resets that USB connection; the panel itself keeps running.
- **Less work for the Mac:** the list of USB devices is made once a second for everyone, not several times a second by each part.

## 0.31.0 Beta (24 December 2026)

- **Lock editing:** a padlock in the top bar. While it is closed, everything runs and nothing can be changed by accident: the setup
  screens can only be read, and **Live** hides its editing buttons. It stays locked over a restart, and has no password.

## 0.30.0 Beta (24 December 2026)

- **A broken light can be kept dark:** select it on **Stage** and tick **Out of order**. No scene, effect or fader brings it up until
  it is unticked, and the scenes keep its settings. It is crossed out on the plan, and named on **Live** and in **Ready for service?**.

## 0.29.0 Beta (24 December 2026)

- **Ready for service? sees more:** Blackout or Panic still on, Master left low, channels still held from a test, the next set
  time, the hubs for the building's lights, and a Mac that is nearly out of disk space.

## 0.28.0 Beta (24 December 2026)

- **Phones show what may change the lights by itself:** the next set time, with **Skip** for that one time, and what ProPresenter
  is showing while HouseLights follows it. Behind the PIN, like the rest of the phone page.

## 0.27.0 Beta (24 December 2026)

- **Look before:** pressed the wrong scene, cue or macro? One press fades back to the look before it, and another goes forward
  again. Beside **Scenes** on **Live**, on phones, as a panel button when ticked in **Choose buttons**, and for MIDI, OSC and macros.
  Master, Blackout and Panic are left alone.
- Korean, Indonesian and Filipino: the texts of Set times use the same word for a scene as the rest of the app.

## 0.26.0 Beta (24 December 2026)

- **Scenes at set times:** **Remote › Set times** starts a scene, or anything else, by the Mac's clock, every week on chosen
  days or once on a date. **Live** shows what comes next, with **Skip** for that one time. Nothing starts while Panic is on,
  and a missed time is not made up for later.
- Messages to a panel tried on a 4" panel as well.

## 0.25.0 Beta (24 December 2026)

- **A touch panel for one room:** under **Where** in a panel's row on **Remote**, choose a room of the building. The
  panel then has a button for each of that room's lights and one for all of them, and nothing of the show: no scene, no
  Blackout, no Panic. Messages from the booth still reach it. Panels need no update for this. Tried on a 2.4" and a 2.8"
  panel with a stand-in hub; UNTESTED with a real hub or switch.
- A room panel goes along when its room gets another name.

## 0.24.0 Beta (24 December 2026)

- **Rooms (UNTESTED with a real hub or switch):** the building's ordinary lights, through Zigbee wall switches and
  a small hub made from an ESP32-C5 board. A **Rooms** row on **Live** turns a room on or off with one press, and **Set up
  rooms…** adds switches and names them. It stays hidden until a hub is plugged in.
- Rooms are kept apart from the show: no scene, Blackout or Panic changes them.
- The hub's program, how to wire its little screen and how to try the first one: `hub/` in the source code.
- A hub plugged into the Mac is no longer taken for a touch panel without a program.

## 0.23.0 Beta (24 December 2026)

- **Message a panel:** from **Live**, send a few words to one touch panel, such as "Parent needed in the
  nursery", without anybody leaving the service. The message fills that panel's screen, with a flashing frame, until
  somebody there taps it, and Live says when it was seen. One tap brings back the buttons, so it never keeps anybody from
  Blackout. A panel that is off or out of reach shows it once it is back.
- Messages live only until HouseLights closes: they may name a child, so they are never written to the show or the service
  log.
- Panel program: **47**. Update the panels under **Remote › Touch panels › Review updates**.

## 0.22.1 Beta (24 December 2026)

- **No Tap button on touch panels any more.** Tapping along to the music at what is really a light switch looks awkward
  during a service. A panel that had it simply shows one button less. **Tap** stays in the window and on phones.
- **The House lights tile, tried on real panels:** all five levels, closing it and its time-out work on a 2.4" and a 2.8"
  panel over Wi-Fi.

## 0.22.0 Beta (24 December 2026)

Panel program: **46**. Update the panels under **Remote › Touch panels › Review updates**.

- **The house lights on touch panels.** Under **Remote › Touch panels › Choose buttons**, tick **House lights**. It is
  there when the show has lights ticked as **House light** in **Patch**, and **Automatic** never adds it, so no panel
  loses a button. The tile says how far up they are; a tap opens a sheet with **0, 25, 50, 75** and **100**. Tap one and
  they go there gently, as with the fader on **Live**. The sheet closes by itself after six seconds, or with a tap above
  it. Panels on an older program do not show the tile. (Running on 2.4", 2.8" and 4" panels at home, following the level;
  UNTESTED: nobody has tapped it with a finger yet.)
- **A panel's menu** (swipe up) no longer has dark corners around its buttons.
- **The list of touch panels stays in order,** by name. Rows used to change places as panels answered, so a click could
  land on another panel.

## 0.21.0 Beta (24 December 2026)

Panel program: still **45**.

- **Made for a small Mac.** HouseLights has to run comfortably on the first M1 with 8 GB, beside ProPresenter, so this
  version does the same with much less work. Nothing was taken out.
  - With effects moving 32 lights it takes a third of the processor work it took in 0.20.0, less than half when a look
    stands still, and a sixth while Blackout is on. For an M1 that comes to about an eighth of one of its four fast cores
    with effects, and next to nothing without (worked out from measurements on a newer Mac, not yet tried on an M1).
  - Memory stays between 180 and 310 MB, however long it runs.
  - The stage picture on **Live** and **Stage** and the levels on **Monitor** look the same but are drawn in one piece
    instead of light by light. Monitor's numbers change ten times a second instead of twenty.
  - The window is told only what changed, and next to nothing while it is closed, covered or minimised.
  - The breathing **Blackout** and **Panic** buttons cost nothing any more.
- **The house lights have their own fader,** under the stage picture on **Live** and on phones: up for the talk, down for
  a song, whatever scene is on. It is there when the show has lights ticked as **House light** in **Patch**. They never
  jump: all the way takes at least a second and a half. A scene that sets them moves the fader too. Macros, MIDI, effects
  and OSC (`/houselights/house 0.5`) can use **House lights** as well.
- **Following ProPresenter, after a second look by ChatGPT** (still UNTESTED with a real ProPresenter):
  - Two presentations with the same name are told apart.
  - A presentation changed during the service no longer gives a slide the wrong group: it is read again.
  - A slide after a video starts its scene again.
  - Slow answers no longer start the header's scene for a moment before the chorus's.
  - A scene turned off and on again by hand stays when its rule no longer fits.
- **Edit buttons** in Spanish, German, French and other languages with longer words: the scene buttons no longer touch, and
  the last column is whole.
- **Phones:** when too many connections come from one address at once, the phone is told HouseLights is busy; it no longer
  sees a broken connection.
- **On a Mac with an old macOS the window says so** (it needs 13.3 or later) instead of staying empty.
- **A show saved by a newer HouseLights says that,** also when it holds a kind of button this version does not know.

## 0.20.0 Beta (24 December 2026)

Panel program: still **45**.

- **Scenes can follow ProPresenter, with no MIDI notes on the slides** (UNTESTED with a real ProPresenter): in
  **Remote › ProPresenter**, tick **Follow ProPresenter** and choose a scene for each header of the playlist (Before
  the service, Worship, Message). From then on each part's scene starts when ProPresenter gets there, every week,
  whatever songs are under the header. A rule can also look at one song, a slide group (Chorus), a slide's label or
  the library, and start a cue or a macro instead. In ProPresenter it takes one switch: **Enable Network** under
  **Settings › Network** (version 7.9.2 or later). HouseLights finds it by itself on the same Mac.
  - **By hand comes first:** a scene you press stays until ProPresenter moves to something another rule fits. **Live**
    has one line for it: what is showing, a switch to stop following, and **Start …** to go back to its scene.
  - **The lights hold** if ProPresenter closes or the network drops, and opening HouseLights in the middle of a service
    starts nothing. While Panic is on, nothing starts.
  - **Ready for service?** says whether ProPresenter answers, and the service log keeps every start.
  - The rules come along when parts of another show are brought in. Ten languages.
- **A Keychain password question from macOS no longer freezes the window.** Setting up a panel's Wi-Fi could wait for
  the answer with every button dead, Panic included; the question is now asked on the side, and only once at a time.
- **Scene buttons keep their size and place when they light up,** on the Mac and on phones: a lit scene used to grow and
  push the ones below it, just as somebody reached for one. **Off** now sits at the bottom right of a lit scene, and
  long names no longer break in two to make room for it. On phones, **PANIC ON** and other notes now lie over the
  heading instead of pushing the buttons down, and stay in view when the page is scrolled.
- **Macs and phones set to Chinese start in Simplified Chinese,** and Portuguese from Portugal gets the Brazilian pack
  rather than English. (A phone that says "zh-CN" found no pack called "zh-Hans".) Traditional Chinese stays in English.
- **The window no longer says "No frames lately" for a second while frames go out:** right after the first press, and when
  the DMXking comes back after its cable was out.
- **Bringing in parts of another show:** with a show that has only scenes, the scenes can be unticked again.

## 0.19.25 Beta (24 December 2026)

Panel program: still **45**.

- **The service log also says when a panel on Wi-Fi drops out:** a panel first heard on Wi-Fi, one not heard for 20
  seconds, and one answering again each get a line, with its name (panels on USB already wrote Connected and
  Disconnected). A phone or panel kept out for a minute after too many wrong PINs gets a line too.
- **Fewer Keychain password prompts:** opening **Remote** no longer reads the Keychain. macOS asks for the Mac's
  password whenever a new version of an app without an Apple developer ID reads a Keychain item, so every update asked
  once. The kept network's name now sits in a small file beside the show (`panel-wifi-name.txt`, the name only); the
  password stays in the Keychain and is read only when **Same Wi-Fi as the other panels** is pressed. This version
  may ask one last time, to learn the name.

## 0.19.24 Beta (24 December 2026)

Panel program: still **45**.

- **Service log:** HouseLights now keeps a record of each day, with the time of every message from ProPresenter, the
  panels, phones and OSC, every press on the Mac (and in the menu), shows opened, HouseLights starting and quitting,
  and the DMX interface lost or found. **Monitor › Service log** opens it (`~/Library/Logs/HouseLights`, one file a
  day, kept 60 days). A dragged slider writes one line, not hundreds. Writing it never holds up the lights: a line
  that cannot be queued at once is dropped.
- **Phones show Panic:** while Panic is on, the phone remote shows a red, breathing **PANIC ON** note (phones still
  cannot press Panic). Ten languages.

## 0.19.23 Beta (24 December 2026)

Panel program: still **45**. Fixes from a second-opinion review (ChatGPT, review 12):

- **Undoing Panic never drops the room dark at a tap:** when Blackout was on before Panic, Panic again now fades the
  lights down over three seconds and only then turns Blackout on (it used to cut to black at once). Blackout off or the
  master during that fade takes over from it.
- **Panic's undo only ever returns to the look it replaced:** a light set by hand, or another show opened, ends Panic's
  look as a scene does, so Panic after that is a new Panic. Lights are found by name, so an edit of the show in between
  cannot send a level to another light.
- **The screen question stays with its panel:** if another panel is plugged into the same USB port before the question
  is answered, it is not asked about the first one's screen (nor switched by its answer).
- **`panel/flash.sh`** waits for the panel's whole HELLO line before deciding which board it is, and stops with a clear
  message if a panel answers without saying.
- **Wi-Fi setup is not reported as failed when only the Keychain said no:** the panel has its network; HouseLights then
  shows what the Keychain really holds.
- **No Wi-Fi tag:** a panel on USB with its Wi-Fi off now says **No Wi-Fi** on its folded row, with **Same Wi-Fi as
  the other panels** beside it when the Mac has their network kept, before it is moved to a wall socket and goes quiet
  (Lobby). Ten languages.
- The guides, booth cards and service checklist now say Panic stays lit and can be undone.

## 0.19.22 Beta (24 December 2026)

Panel program: still **45**.

- **A mistaken Yes never leaves a panel stuck:** **Wrong screen?** stays in every 2.4" and 2.8" panel's row whatever
  was answered, and the question now says so ("Wrong later? Open its row: Wrong screen?"). Ten languages.

## 0.19.21 Beta (24 December 2026)

Panel program: still **45**.

- **"Can you see the buttons on the panel?" asks only when it matters:** a routine update that keeps a panel's board
  program (2.8" to 2.8", the usual update) no longer asks, since it cannot change a screen that worked. It asks after
  an install that changes the program (a new board, or a switch from **Wrong screen?**), and once you answer **Yes**
  for a panel, HouseLights remembers it on this Mac and does not ask about that panel and program again.

## 0.19.20 Beta (24 December 2026)

Panel program: **45** for every panel. The panels had already taken program 44 before its lit Panic said **Tap to
undo**; 45 brings that. (Undoing Panic from a panel already works on 44: HouseLights does it.)

## 0.19.19 Beta (24 December 2026)

Panel program: still **44** (it had not reached a panel yet; HouseLights offers it).

- **Panic can be undone:** while Panic is on, pressing it again (on the Mac, or on a panel with its usual second tap)
  fades the house lights back over three seconds to the look from before Panic, with the master and Blackout as they
  were. A second press within two seconds of Panic is taken as a hurried double click and keeps the lights full.
  Effects and macros that Panic stopped stay stopped. On the panels, a lit Panic says **Tap to undo**, as Blackout
  does, and the list of incoming messages says "Undo Panic".

## 0.19.18 Beta (24 December 2026)

Panel program: **44** for every panel (HouseLights offers the update).

- **Panic shows when it is on:** after Panic, the Mac's Panic button turns red and pulses with **PANIC ON**, like
  Blackout, until something changes the look: a scene, GO or a cue, a macro, Blackout or the master. Pressing Panic
  again only presses it again; it never darkens the room. Ten languages.
- **Blackout and Panic breathe red on the panels:** while either is on, its button slowly breathes from a dark red to
  solid red, and Panic lights and fills the top bar ("Panic is on") as Blackout does, so it shows across a room.
  Drawn in the panel preview; UNTESTED on a real panel until the panels take program 44.

## 0.19.17 Beta (24 December 2026)

Panel program: still **43**.

- **A quiet panel's likeliest fix first:** HouseLights now remembers how each panel last connected and whether its
  Wi-Fi was off. A panel that was last on USB with its Wi-Fi off, then went quiet (unplugged, or moved to a wall socket,
  like Lobby), now says that first in its red row: plug it into this Mac by USB, then press **Same Wi-Fi as the other
  panels** (or **Set up Wi-Fi…**). **Ready for service?** names such panels too. Restarting and removing stay as
  before, after it. Ten languages.

## 0.19.16 Beta (24 December 2026)

Panel program: still **43**.

- **Same Wi-Fi as the other panels:** when you send a panel its Wi-Fi over USB, HouseLights now keeps the network and
  password in this Mac's Keychain (untick **Keep it for the other panels** to skip that). Any panel plugged in by USB
  whose Wi-Fi is off or different then has **Same Wi-Fi as the other panels (network)** in its row: one click, nothing
  to type. The password never reaches the window or the show file; **Forget** removes it. Handy for a panel like
  Lobby that moves to mains power and lost its Wi-Fi. Ten languages.

## 0.19.15 Beta (24 December 2026)

Panel program: still **43**.

- **"Can you see the buttons on the panel?"** after every install over USB. The 2.4" and 2.8" boards share their USB
  chip, so the wrong program is easy to install, and it leaves the screen dark or garbled while the board still
  answers. Answering **No** offers the other programs for that board (2.8", 2.8" with the other display chip, 2.4"),
  keeping the panel's settings. Any 2.8" or 2.4" panel on USB also has **Wrong screen?** in its row, to switch later.
  A 4" CYD would join the list once HouseLights carries a program for it. Ten languages.
- **`panel/flash.sh` asks the board first:** a board already running a panel program says which it is, so a 2.4"
  panel gets the 2.4" program even when `--2.4` is left off.

## 0.19.14 Beta (23 December 2026)

Panel program: **43** for every panel (HouseLights offers the update).

- **Find this panel:** each answering panel's row under **Remote › Touch panels** has **Find this panel**, which
  makes that panel's screen flash white and blue for five seconds with "Here" and its name, over USB or Wi-Fi. A touch
  ends it early without pressing anything. Handy with several panels on the walls. Ten languages.
- **The 4" panel shows it is listening:** while a 4" panel's microphone is Follow's ear, five small bars beside its
  Ready dot light with the sound (the last one amber when it is loud). When nobody listens, the top bar is as before.
- Both were built in their own sessions and merged; UNTESTED on a real panel until the panels take program 43.

## 0.19.13 Beta (23 December 2026)

Panel program: still **42**. Fixes from a second-opinion review (ChatGPT, review 11):

- **The next cue on a panel stays short:** a very long cue name (possible in an imported show) is cut to 40
  characters and a note to 80 before it goes to a panel, so it cannot overload a panel on Wi-Fi.
- **A cue with no name is shown by its number** ("Next: Cue 3"), not as "End of list".

## 0.19.12 Beta (23 December 2026)

Panel program: **42** for every panel (HouseLights offers the update).

- **2.8" panels dim in the dark:** the 2.8" board has a light sensor beside its screen. A wall panel now dims smoothly
  to a third of its brightness as the room goes dark, so it does not glow during a darkened part of the service, and
  comes back up as the lights do. **Remote › Touch panels › Dim in the dark** turns it off. The 4" and 2.4" boards
  have no sensor and stay as they are. The sensor reads 0 in a lit room (measured on Booth right); how dark counts as
  dark is a typical figure, UNTESTED, to be tuned by covering the sensor.

## 0.19.11 Beta (23 December 2026)

Panel program: **41** for every panel (HouseLights offers the update).

- **Each panel's Wi-Fi signal:** under **Remote › Touch panels**, a panel on Wi-Fi says whether its signal is strong,
  fair or weak (hover for the figure), and **Ready for service?** names any on a weak signal, the likeliest to miss a
  tap. It should tell a weak spot on the wall from a failing panel, as with the Lobby panel. Ten languages.
- **The next cue on a panel with GO:** its top bar shows "Next: Sermon - when the pastor stands" (the cue GO starts and
  its note) in place of the show's name, and "End of list" at the end, so GO can be pressed from the booth without
  looking at the Mac. English or Spanish, as the panel's other words. Tried in the panel preview and the engine; on a
  real panel only once the panels update.

## 0.19.10 Beta (23 December 2026)

Panel program: **40** for every panel (HouseLights offers it as an update; the 2.8" and 2.4" panels are as in 39).

- **The 4" panel's microphone is part of the panel program:** any 4" panel on program 40 can be Follow's ear (choose
  it under **Remote › Sound input**). It stays off until HouseLights asks, and is never sound, only beat figures.
- **Set up as the Chat bot project's boards are** (its microphone guide): the codec's clock runs before the codec is
  set up, and +12 dB of digital volume. With music from the laptop and a television on low in the room, Follow through
  the panel held 125 and noticed the change to 100.
- **A clearer beat is needed from a panel:** three times an ordinary tempo's repeat (was two and a half): a television
  on low reached 2.5. Weaker moments hold the tempo. Four recordings from the panel are engine tests.
- **Tried on the panels at home:** Backstage by USB; Test Panel and Sound booth updated to 40 over Wi-Fi from
  **Review updates** and came back (the earlier quiet update did not happen again); Booth right (2.8") by USB. Test
  Panel's microphone moved the meter over Wi-Fi, the first time the ear went over the network. UNTESTED with a live
  band.

## 0.19.9 Beta (23 December 2026)

Panel program: still **39**. Fixes from a second-opinion review (ChatGPT, review 10):

- **Phones only start songs that stay within what a phone may do:** a song's macro shows on the phone remote only if
  every step is a scene, the master, blackout or the tempo. A show file that marked another macro as a song (one that
  would also panic, jump cues or run other macros) no longer puts it on phones. A phone's press is also checked again
  against the show that is open at that moment.
- **GO on a touch panel ignores a bounced finger:** a second GO from the same panel within a second starts nothing
  (the list of incoming messages says "GO tapped twice: once is enough"), so a double tap cannot skip a cue. Taps
  never travel over both USB and Wi-Fi, so one tap is one GO.
- **Ready for service? waits for its answers:** it no longer says **All good** before the Mac's checks are back, and a
  check macOS could not answer shows as something to look at instead of passing as good. In all ten languages.

## 0.19.8 Beta (23 December 2026)

Panel program: still **39**. The ear's trial build (program 40) is unchanged.

- **A 4" panel's microphone, tried for real:** the trial build ran on the Backstage panel by USB. Its microphone is
  quiet (a song from a laptop's speakers arrived only a few decibels above its own noise), so HouseLights took the
  music for silence and Follow stayed amber. Now a panel's figures are read as if heard at its full gain, and a beat
  counts only when it repeats at least two and a half times as strongly as an ordinary tempo, which the panel's own
  noise never reached in a quiet room, while a clear beat reached four to ten times. Tried in the app: Follow, listening
  only through the panel, went green at **125** on the test medley and offered **Band at 99?** after the change to 100.
  Two recordings from the panel are now engine tests. Still UNTESTED with a live band. The Backstage panel is back on
  program 39.

## 0.19.7 Beta (23 December 2026)

Panel program: still **39** (the panels draw the new button as they are).

- **GO on a touch panel:** under **Remote › Touch panels › Choose buttons**, tick **GO (the next cue)** to put a GO
  button on that kind of panel, for example the sound booth's: one tap starts the next cue, as GO on the Mac, and the
  list of incoming messages says which cue. Never added by Automatic, so a house panel on a public wall only has it if
  someone ticks it. UNTESTED on a real panel (tested in the engine, as Tap and Blackout are).

## 0.19.6 Beta (23 December 2026)

Panel program: still **39**.

- **Cue notes:** each cue can carry one line saying when to press GO for it ("after the welcome", "when the pastor
  stands"). It is written under **Edit buttons** in the cue's row, shows in the cue list, and the next cue's note is
  in amber just above **GO**, where the eye goes before pressing. In all ten languages; tried in the app.

## 0.19.5 Beta (23 December 2026)

Panel program: still **39**.

- **Spanish guides catch up with the Spanish app:** the download page, tutorial and volunteer guide now call the
  screens **En vivo**, **Escenario** and **Remotos** (not Live, Stage and Remote), the panic button **Pánico**, and the
  panel's settings screen **Ajustes**. The Mac's own settings are named in Spanish too, with the English in brackets.
  The Spanish volunteer guide also describes **¿Listo para el servicio?**

## 0.19.4 Beta (23 December 2026)

Panel program: still **39**.

- **Ready for service?** in **Monitor**: one press before a service shows, with a ✓ or a **!** each, whether the
  DMXking is connected (or a network output is sending), the other lighting app or its DMX helper is
  running, the Mac is on power, the show is saved, which house lights Panic brings up, which touch panels answer and
  which do not, the phone remote and ProPresenter's MIDI. It only looks and changes nothing, like
  `Ready for service.command`, which stays for Terminal. In all ten languages. Tried on the Mac at home: it marked the
  missing DMXking, an unsaved show and the two quiet panels.
- **Chinese:** a church service is now 礼拜 everywhere (it was 服务, which reads as customer service).

## 0.19.3 Beta (23 December 2026)

Panel program: still **39**.

- **Songs on the phone remote:** a show with song macros (made by **From a song…**) lists them under **Songs** on the
  phone page: tap as the song starts, tap again to stop; a playing song says **Playing**. Phones still cannot run
  any other macro. Tried in a browser at phone size against a test copy of the server.
- **The phone remote has the app's icon** on its PIN screen, as the browser tab's icon and as the icon when the page
  is added to a phone's home screen (it was a small drawn spotlight).

## 0.19.2 Beta (23 December 2026)

Panel program: still **39**.

- **A song's macro stops when pressed again,** as the guides already said: before, pressing it mid-song started the
  song over from its first look. (Other macros still start again; repeating ones stop, as before.)
- **A running macro shows where it is** on Live: "Step 5 of 13 in 8 s" and a thin line along the bottom of its
  button, in every language.
- **Next: (song)? follows the macro list as a set list:** when the song after the one playing has the tempo the band
  moved to, it is offered before any other song with a similar tempo.
- **Fade times show at most two decimals** in the reader's own number format (a song's scenes showed "0.9584665 s");
  songs' scenes now get fades rounded to a hundredth of a second.

## 0.19.1 Beta (23 December 2026)

Panel program: still **39**.

- **Eight more languages:** Portuguese (Brazil), French, German, Korean, Simplified Chinese, Indonesian, Filipino
  and Vietnamese, beside English and Spanish, in **HouseLights › Language**, the menus and the phone remote (phones
  pick their own language). Each pack has all 1,420 texts and passes the language checks; German and Korean were
  looked at in the real window. Translated by Claude, with a few terms corrected by hand (Panic is 비상 in Korean and
  紧急 in Chinese, house lights are đèn khán phòng in Vietnamese); not yet read by native speakers, so corrections are
  welcome. Touch panels show English words for these languages (they have English and Spanish).
- **Fixes from a second review by ChatGPT:**
  - **Only a song's macro ends another song's.** Song macros are now marked as songs (ones made before are recognised
    by name); before, any macro that began by setting a tempo ended a running song, skipping its last fade.
    **Next: (song)?** offers only song macros.
  - **The Sound input meter keeps moving while Follow listens through the same touch panel.**
  - In the 4" panel ear trial (program 40, not offered yet): a due check-in now goes before the ear's figures, so a
    slow Wi-Fi link cannot crowd it out, and the panel's microphone powers down when HouseLights stops asking.

## 0.19.0 Beta (23 December 2026)

Panel program: still **39** for every panel. Program **40** (the 4" panel's ear) is a trial build, `es3c40p-ear`,
not offered by HouseLights yet.

- **A 4" touch panel as Follow's ear (HouseLights' side; UNTESTED on a panel):** a 4" panel on program 40 appears
  under **Remote › Sound input › Touch panels**. Follow and the Sound input meter then listen through the panel's own
  microphone: it sends only what following a beat needs (100 small figures a second, never sound), over USB or Wi-Fi,
  turns its gain down when the band is loud, and stops after five seconds without being asked. Listen (making a show
  from a song) still uses the Mac's inputs, and says so if a panel is chosen.
- **The trial panel program** (`pio run -e es3c40p-ear -t upload`) uses the board's wiring found by the Chat bot
  project's tests on the same board: the maker's table has the microphone and speaker data pins the wrong way round.
  The regular 4" program does not contain it.

## 0.18.4 Beta (23 December 2026)

Panel program: still **39**.

- **Medleys (one song straight into the next):** Follow now notices when the band settles on a clearly different tempo
  (double and half count as the same) and, after a few seconds, offers **Next: (song)?** in the top bar for the song
  macro with that tempo, or **Band at 100?** to just take the tempo. It never changes songs by itself.
- **Pressing a song's macro ends the song before it,** so two songs never take turns with the lights.
- **Follow holds through the change** instead of being pulled toward a tempo that is neither song's while its listening
  window still holds both: a tempo far from the current one has to be heard three times running, and the song's own
  beat only counts while it is about as strong as the clearest beat anywhere. Tried with a 125 to 100 medley played
  through the Mac's speakers: it held 125, offered the next song 9 seconds after the change, and one press moved to 100.

## 0.18.3 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels (a Tap button works on the panels they already have).

- **Tap from a phone or a touch panel:** when the show has effects or macros that follow the tempo, the phone remote
  shows **Tap** (with the tempo) beside Blackout, tapping on touch-down so it lands on the beat. Touch panels can have a
  **Tap** button too: tick **Tap (the tempo)** under **Choose buttons**; it is never added by Automatic.
- **Bonus step in the tutorial:** "A light show from a song", in English and Spanish, with pictures.
- **Fixes from a review by ChatGPT:**
  - **A song's haze now stops when the song ends**, and Panic stops every haze machine. Before, releasing a scene
    faded only dimmers, so the haze machine kept running.
  - **Closing the song window while macOS asks for the microphone** no longer leaves HouseLights listening unseen.
  - **Less memory:** songs and live listening are kept at about 22 kHz (a 20-minute song at 192 kHz could have taken
    nearly a gigabyte).
  - **A tempo set by one macro re-times another** that is waiting in beats.
  - **Follow holds the tempo when the sound stops coming** (an unplugged microphone or interface) instead of acting on
    the last thing it heard.
  - **Two songs fetched from links at once** no longer share one temporary file.
  - **A Wi-Fi network name with spaces at its ends** is sent to a panel exactly as typed.

## 0.18.2 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **The microphone permission is remembered from now on:** HouseLights is now signed with its own certificate, the same
  for every version, so after allowing the microphone once (for **Listen…**, **Follow** or the **Sound input** test),
  macOS no longer asks again after each update. Updating to this version asks one last time. A church that never uses
  those three is never asked at all.
- **Listening through the microphone, tried for real:** played through the Mac's own speakers and heard by its own
  microphone, a song was heard at its true tempo (125 beats a minute), and the **Sound input** meter shows the level.
  Still UNTESTED with a live band, a USB microphone or Dante.

## 0.18.1 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **Choose the sound input, Dante included:** **Remote › Sound input** chooses where **Listen…** and **Follow** hear
  the music: the Mac's microphone, a USB microphone, an audio interface fed from the sound desk, or Dante. **Test**
  shows its level and how many of its channels carry sound. Dante needs nothing special: a Dante AVIO USB adapter (two
  channels each way, so the one that sends ProPresenter's sound into Dante can also bring a band mix back) or Dante
  Virtual Soundcard appears as an input once Dante Controller (free) routes a band mix to it. HouseLights listens only
  to the channels that carry sound, so a 64-channel Dante input with two in use is heard at full level. The choice is
  kept on this Mac. UNTESTED with Dante or a USB microphone.

## 0.18.0 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **Follow the band:** beside **Tap** in the top bar, **Follow** listens through the Mac's microphone or a
  sound input during a rehearsal or a service and keeps the tempo on what the band is playing, so effects that follow
  the tempo keep time with them. It only looks for the band within 15% of the song's own tempo (so it never jumps to
  double or half time), moves at most 3% each half second, and holds the tempo whenever there is no clear beat (an
  intro, a prayer, a pause). Its dot is green while the beat is clear and amber while holding. Press it again to stop;
  the tempo stays. Tried with recorded songs streamed through it (it held 125 and 120 within half a beat a minute
  through whole songs); UNTESTED with a live band.
- **A song's macro moves with the band:** its steps now count beats, not seconds, so when the tempo follows the band
  (Follow, or Tap) the verse, chorus and bridge changes come sooner or later with them. In a macro's window such a
  step shows its beats; typing seconds makes it wait seconds again.
- The way to use it: make the show from the recording (or **Listen…** to the band at rehearsal if they play it
  differently), then at rehearsal and in the service press the song's macro as it starts, with **Follow** on.

## 0.17.2 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **Two more ways to give a song to From a song…:**
  - **From a link…**: paste a link straight to an audio file (ending in .mp3, .m4a, .wav and so on), such as one on
    your church's website. HouseLights fetches it, listens, keeps only what it heard and deletes the file. Links to
    YouTube and other streaming sites are refused, because their terms forbid taking the sound out.
  - **Listen…**: press **Start listening**, play the song from anywhere (YouTube in a browser, a phone near the Mac,
    the band in rehearsal) and press **Stop** when it ends. HouseLights listens through the Mac's microphone or a sound
    input, leaves off the silence before and after, and keeps only the tempo and the quiet and loud parts, never the
    sound. The first time, macOS asks to let HouseLights use the microphone. UNTESTED with a real microphone.

## 0.17.1 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **Tap tempo:** an effect can now follow the tempo instead of its own cycle time (**Timing** in its window: one cycle
  every ½ to 32 beats). When a show has one, **Tap** appears in the top bar with the tempo beside it: tap the beat a
  few times (or press **T** on **Live**) and those effects keep time with the band; each tap also puts their beat on
  the tap. Changing the tempo never makes an effect jump. Macros, MIDI and OSC can tap too (**Tap tempo**) or set a
  tempo (**Set tempo**). A song's light show now starts by setting the song's tempo, and its effects follow it, so a
  few taps can nudge it back in time with the band. UNTESTED on real lights.

## 0.17.0 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **A light show from a song:** **From a song…**, beside **New macro** on **Live**, makes a light show
  for a song. Choose the song (MP3, M4A, FLAC, WAV, AIFF or Ogg), the lights (the stage lights are ticked at first),
  up to four colours and the effects you like. HouseLights listens to the song for its tempo and its quiet, medium and
  loud parts, and makes the scenes, the effects at the song's tempo and one macro that steps through them in time:
  press the macro when the song starts. Quiet parts are dim and gentle, loud parts full and lively, split between two
  colours; strobe only ever runs in loud parts. Everything it makes can be changed or deleted afterwards. It reads a
  seven-minute song in about a quarter of a second. Tried on screen with real songs; UNTESTED on real lights.
- **Haze and fog machines:** channels can now be **Haze / fog** or **Fan** (in **Devices**), and the built-in library
  marks them by itself for its hazers and foggers (such as the Chauvet Hurricane Haze); there is also a generic
  **Hazer (haze + fan)** device type. Haze is never touched by Master or Blackout. A song's show can bring a haze
  machine in: half the chosen amount in quiet parts, three quarters in medium parts, all of it in loud ones, and off
  when the song ends. UNTESTED with a real machine.
- **Installing a panel program over USB shows its progress again:** it stayed at 0% until it was done.

## 0.16.4 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels.

- **Licence: GNU GPL v3 or later.** HouseLights is free software: anyone may use, share
  and change it, and anyone who passes on a copy, changed or not, must pass it on under the same licence with its
  full source, so nobody can sell a closed version. The names and the HouseLights logo stay with the project: a changed
  copy must use another name. The README, the download pages and the downloads' `LICENSE` say so.

## 0.16.3 Beta (23 December 2026)

Panel program: still **39**; nothing new for the panels (programs 26 and later already accept this).

- **Change a panel's Wi-Fi without taking it off the wall:** a panel that is on Wi-Fi now has **Change Wi-Fi…** in its
  row under **Remote › Touch panels**, as panels on USB already did. HouseLights sends the new network and password over
  the panel's current Wi-Fi, proving it is HouseLights with the panel key, and the panel moves to the new network. If
  it can't join within two minutes it opens its own setup network so it can be set up again. UNTESTED with a real panel.

## 0.16.2 Beta (23 December 2026)

Panel program: **39** (offered under **Review updates**; UNTESTED on a real panel).

Fixes from a review by ChatGPT:
- **Black Out and Quit only quits once the lights are dark:** it now waits until the dark look has actually gone out on
  every connected output (the interface and a second output), and if a connected output stops sending, HouseLights
  stays open and says so instead of quitting. With no interface connected it quits as before. UNTESTED with a real
  interface.
- **Language packs can't hide a button or confuse a question:** a translation that shows nothing (only invisible
  characters) or that reorders text is left out, so Blackout and Panic always have a readable name; and if two choices
  of one question (Save / Don't Save / Cancel, or the quit choices) would read the same, that question stays in English.
- **Panels say why a press failed in Spanish:** reasons from HouseLights ("Not in this show"…) are shown in the panel's language.
- **The public copies check harder:** making the public copies now stops if the list of
  private words is missing, and private words are found whatever their case, accents included.

## 0.16.1 Beta (23 December 2026)

Panel program: **38** (offered under **Review updates**; UNTESTED on a real panel).

- **The panel's settings page in Spanish:** the page a phone opens at a panel's Wi-Fi address (name, screen, lock,
  and the Wi-Fi rescue page) now follows the phone's language, like the phone remote, panel messages included.
- **The panel's Wi-Fi lines in Spanish:** the menu's Wi-Fi status (joining, cannot find, wrong password, and the
  rescue network's "Join… / Open 192.168.4.1") now follows the panel's language too.

## 0.16.0 Beta (23 December 2026)

Panel program: **37** (the panel's own words in Spanish; offered under **Review updates**, UNTESTED on a real panel).

- **The touch panels speak Spanish too:** when HouseLights is in Spanish, panels on program 37 show their own words in
  Spanish: **Toca otra vez**, the top bar (**Listo**, **Sin conexión**), the swipe-up menu (**Ajustes**, **Bloquear**,
  **PIN web**, **Cerrar**), Settings, the PIN pad, problems with a press and the lock screen's date (**Miércoles 24 de
  diciembre**). The Panic button is called **Pánico**. Scene names stay as the show has them. A panel keeps the
  language when it restarts, and switches within a second when HouseLights does. Every screen was drawn on the Mac in
  Spanish at all three sizes to check that the words fit. UNTESTED on a real panel.
- **HouseLights in Spanish:** the window, the menus, the quit alert and the Mac's own dialogs now come in English or
  Spanish. **HouseLights › Language** switches at once, and the choice belongs to this Mac; until it is made, HouseLights
  follows the Mac's language. Phones show the phone remote in their own language. The Spanish keeps the words
  volunteers already use (cue, preset, fader, Blackout, Master, DMX, patch) and was read by ChatGPT as a second
  opinion. Messages from the engine (errors, notices, the activity list) are shown in Spanish too when HouseLights
  knows them. The touch panels follow on program 37 (above). Nothing about the lights changes.
- **Language packs:** every word is in one file per language (`src/lib/i18n/`), so anyone can translate HouseLights.
  A pack put in the `Languages` folder of HouseLights' data folder can be tried before it is in a release; it shows
  as its own choice, marked "(Languages folder)", and never replaces a built-in one. See **Translating HouseLights**
  in `CONTRIBUTING.md`. `npm run check` now also checks the packs.
- **"1 light", not "1 lights":** a few counts in English (lights a scene captures, lights using a device type) now say
  the singular for one.
- **Back fits on Live:** the cue list's Back button says **Back**, with the cue it goes back to underneath, instead
  of cutting off "Back to …".
- **Longer words fit:** the top bar keeps Blackout and Panic in view however long the tab names are or when an update
  is waiting (the show's name and the output status give way first, with "…"); a scene's Off button on Live and on
  phones no longer covers a long scene name; tick boxes and choices in the scene, preset, macro and effect windows
  wrap their words beside the box. Dates and numbers follow the chosen language.
- **Black Out and Quit makes sure first:** quitting with a blackout now waits until the dark look has actually gone
  out to the interface (at most a second, for when none is connected) instead of a fixed moment, and if the blackout
  could not be done, HouseLights stays open and says so instead of quitting with the lights still on. UNTESTED with
  the real menu and interface.
- **Spanish guides name the Spanish buttons:** the Spanish download page, step-by-step tutorial, booth card and
  volunteer guide now name buttons and menus as the Spanish app shows them (**En vivo**, **Archivo › Abrir show…**),
  instead of saying the app is in English.

## 0.15.8 Beta (23 December 2026)

Panel program: still **36** (rebuilt so the programs carry no folder names from the Mac they were built on; nothing to
update on the panels).

- **Safer phone remote and show files (from a review by ChatGPT):** a flood of new connections can no longer starve
  the phones already sending a request, and a file marked as a HouseLights show but missing its lights is refused
  instead of opening as an empty show (saving it would have emptied the file).

## 0.15.7 Beta (23 December 2026)

Panel program: still **36**; nothing new for the panels. Nothing changes in how HouseLights works; this release
adds help around it.

- **The volunteer guide, printable and in Spanish:** the guide that explains every screen, running a service, panels
  and phones, ProPresenter and what to do when something goes wrong is now a PDF on the download page, in English and
  in Spanish (**Guía para voluntarios**). The download has a **Guides** folder with both guides and both booth cards.
- **Files to try Import lights… with:** the tutorial church's seven lights as a spreadsheet, a QLC+ project and an MVR
  file, in the download's **Import examples** folder and on the download page. Each imports the same lights, with
  their device types and stage places; a test checks all three. (These are made-up files: QLC+ and MVR imports are
  still UNTESTED with files from those programs.)
- **A ready-for-service check:** double-click **Ready for service.command** in the download (or run
  `bash scripts/ready-for-service.sh`) for a quick look at the Mac before a service
  (HouseLights open, other lighting apps and their helpers closed, DMXking plugged in, on power, phone remote and OSC answering). It
  only looks and changes nothing.
- **New pictures on the download page:** taken from the made-up Worship Service show and today's version.

## 0.15.6 Beta (23 December 2026)

Panel program: still **36**; nothing new for the panels.

- **Video clips in the step-by-step tutorial:** each step now has a short silent clip of the real app doing it, under
  its picture, in English and Spanish. They only load when you press play.
- **Licences in the download:** the zip now carries HouseLights' own `LICENSE` (MIT then, GPL-3.0 or later since 23 December), `THIRD_PARTY_NOTICES.md` (everything
  HouseLights is built from, with its licence) and a `Licences` folder for the fixture library and the panels' fonts.
- **The starter show has made-up cue names:** `church-start.json` (empty scenes, for matching panel buttons by name)
  used a real church's cue names; it now has invented ones like Walk in, Worship and Sermon.
- **The booth card in Spanish:** the one-page card to print and keep by the Mac now comes in Spanish too
  (**Tarjeta de la cabina**), linked from the Spanish download page.
- **Light finder backups are hidden:** the copies it keeps before changing a show are now hidden files, so they no
  longer crowd **File › Open Show…**.

## 0.15.5 Beta (23 December 2026)

Panel program: still **36**; nothing new for the panels.

- **A step-by-step tutorial** on the download page: build a small made-up church's show from nothing in eight
  steps (lights, stage plan, groups, presets, scenes, the cue list, a macro and an effect, panel buttons and the
  phone remote), with what to click, a picture of the real app and a short silent clip of it doing the step. Every
  step has a show to download to start from, so you can begin at any step; they are also in the zip's `Tutorial`
  folder. They are made up, carry no PIN, and have only been tried on screen, not on real lights. The tutorial is in
  Spanish too (**Tutorial paso a paso**), with the app's buttons named in English as they appear on screen.
- **The download page in Spanish:** an **English / Español** switch at the top of every page goes to the same page in
  the other language. The Spanish pages name the app's buttons in English, as they appear on screen; the release notes
  stay in English.
- **Ready for service, any day:** wording that assumed Sunday now says "service", since churches meet on different
  days. The sample show is now **Worship Service** (`Worship Service.json`; it was Sunday Service), the first-service
  checklist is **Ready for service**, and the download page and About box say "Stage
  lighting, ready for service".
- **A show with an easy phone PIN opens again:** a show whose phone remote PIN is too easy to guess (like 1234 or
  0000) used to refuse to open at all, with no way to fix it. Now it opens and uses the PIN this Mac already has, so
  phones and panels carry on as before, and the bar at the top says so; save the show to keep it. If this Mac has no
  good PIN either, the phone remote stays off until you choose one under **Remote › Phones and tablets**. Choosing an
  easy PIN by hand is still refused.

## 0.15.4 Beta (23 December 2026)

Panel program: still **36**; nothing new for the panels.

- **The launch screen stays 5 seconds** instead of 3, long enough to see each panel check in. A click or any key
  still skips it, and everything starts behind it straight away.

## 0.15.3 Beta (22 December 2026)

Panel program: still **36**; nothing new for the panels.

- **Panels that stop answering stay in the list:** **Remote › Touch panels** now remembers every panel that has
  connected to this Mac. One that stops answering stays in the list in red, says when it was last seen, and the
  section's title says how many aren't answering, so someone notices and restarts it. **Remove** takes a panel that is
  gone for good off the list. Panels are told apart by their chip ID, so a panel that moves between USB and Wi-Fi is
  always one row (before, it could show twice for up to ten minutes). The list is kept on this Mac, not in the show.

## 0.15.2 Beta (22 December 2026)

Panel program: still **36**; nothing new for the panels.

- **A launch screen:** for 3 seconds when HouseLights opens, it shows the logo, the version and the show's name, and
  each touch panel appears as it connects, with how many there are and whether the phone remote is on. Everything
  starts behind it straight away, so the lights, panels and phones never wait for it. A click or any key skips it,
  and that key does nothing else (a Space meant to skip it never presses GO).

## 0.15.1 Beta (22 December 2026)

Panel program: still **36**; nothing new for the panels.

- **Import from another HouseLights show:** **Import lights…** now also opens a HouseLights show (`.json`), with a
  tick box for each part: **Lights and universes**, **Stage places**, **Stage plan**, **Groups**, **Presets**,
  **Effects**, **Scenes**, **Cue list**, **Macros** and **MIDI**. Each part ticked replaces the same part of the
  current show; anything not ticked stays as it is. Handy when setting up at another church for an event: **File ›
  New Show**, bring in the scenes and cue list from your own show, then patch that church's lights. Scenes need their
  presets and effects, and the cue list, macros and MIDI need the scenes, so those are ticked together. The other
  show's phone remote PIN, OSC and touch panel settings never come along.
- **Show files say they are HouseLights shows:** every show saved from now on starts with `"app": "HouseLights"` and
  the version that saved it (`"appVersion"`). Older shows without it still open. **File › Open Show…** and the import
  now refuse a `.json` file that isn't a show, with a clear message; before, any JSON file opened as an empty show.

## 0.15.0 Beta (22 December 2026)

Panel program: **36**. Press **Review updates** on **Remote › Touch panels**. Panels still on 35 keep working; they
just don't get the Blackout and Panic buttons until they are updated.

- **Black out when quitting, if you like:** quitting now asks **Black out before quitting?** with **Black Out and
  Quit**, **Quit, Lights Stay On** and **Keep Running**, and an **Always do this** box. The choice can be changed at
  any time in **HouseLights › When Quitting** (Ask About Blackout, Always Black Out, Leave the Lights as They Are).
  Asking is the default; leaving the lights as they are stays the default answer, so a quit never takes the stage
  dark by itself. Return keeps HouseLights running, so a stray Cmd+Q and Return during a service changes nothing.
  Quitting through an update or the installer still leaves the lights as they are.
- **Choose what to import:** a Lightkey project now has tick boxes for **Lights and universes**, **Stage places**,
  **Presets**, **Scenes** and **MIDI**; anything not ticked stays as it is in the current show. So a show can be built
  in steps: **File › New Show**, bring in the lights, arrange the stage, then bring in the scenes later without
  touching the lights (Lightkey's light ids stay the same each time, so they line up). Scenes need their presets, and
  MIDI notes need their scenes, so those are ticked together; if presets or scenes use lights the show doesn't have,
  the dialog says so. Lightkey has no cue list or macros of its own: its cues become scenes, and the cue list and
  macros here are kept, apart from steps that start a scene being replaced (before, importing a project emptied them). Spreadsheets, QLC+ and MVR files carry only
  lights and their places, so they show **Lights and universes** and **Stage places**; with only Stage places ticked,
  the file moves the lights this show already has at the same universe and address. UNTESTED in the app with a real
  QLC+ or MVR file.
- **Phones on bad Wi-Fi can no longer lock the others out:** the phone remote's server now waits until a request has
  fully arrived before one of its helpers takes it. Before, two phones that stalled halfway through sending could keep
  every helper busy, and every other phone, iPad and Wi-Fi panel got "busy" for as long as it lasted. A load test on
  this Mac (100 phones plus 4 Wi-Fi panels plus 2 stalled phones) now answers every request in a few milliseconds,
  and the lights keep their 40 frames a second throughout.

- **Import lights…:** one chooser for spreadsheet CSV/TSV/TXT, QLC+ workspaces, MVR rigs and Lightkey files.
  Patch imports preserve universes 1–4, suggest device types, report unreadable lights and preview stage places.
  QLC+ 2D monitor places and nested MVR transforms are fitted to the plan; embedded GDTF supplies identity and simple
  mode footprint hints, with a filename fallback. Multiple MVR DMX breaks are left out with a reason. Lightkey project
  import stays separate and keeps its existing scenes/presets/MIDI behavior. **QLC+ and MVR are UNTESTED with real files.**
  (ChatGPT)

- **Panel program 36: Blackout and Panic:** Automatic shows both first, then up to 6 house / 10 booth scenes.
  Choose buttons can untick either action; both count toward 36. Blackout-on and Panic need a second tap on the same
  panel within 3 seconds, with an amber **Tap again** prompt. Blackout-off takes one tap. USB and Wi-Fi acknowledge
  only completed actions; older programs receive scenes only. Factory buttons are just Blackout and Panic, without
  church scene names. Firmware is **UNTESTED on a real panel**. (ChatGPT)

- **Panels introduce themselves as HouseLights panels:** program 36 says `HELLO:houselights-panel`, shows **Not
  listening** instead of naming another app, and its Wi-Fi settings file uses `OSC_HOST_IP`/`OSC_HOST_PORT` (older files
  still build). HouseLights accepts both the new and the old greeting, so panels
  on older programs keep working. (Claude)
- **Cues: select, then run:** clicking a cue selects it; **Run this cue now**, a double-click or Enter goes there. GO
  still steps through the cue list as before, whatever is selected, and a selection clears itself after 30 seconds.
  **Back** says which cue it goes back to. (ChatGPT)
- **Panel buttons: Automatic or Choose:** each kind of panel has an explicit choice between **Automatic** (Blackout and Panic, then scenes, 8
  or 12 buttons total) and **Choose buttons**, which starts from what the panels show now, previews the pages, and can't be
  emptied by accident; **Back to automatic** returns. (ChatGPT)
- **Set up this panel…:** a step-by-step guide on each USB panel: program, name and place, phone remote, Wi-Fi (2.4 GHz),
  its buttons, then an unplug test that says **Connected over Wi-Fi** only when that same panel reports in over Wi-Fi.
  Every step can be skipped. (ChatGPT)

## 0.14.5 Beta (22 December 2026)

Panel program: still **35**; nothing to update on the panels.

- **Renaming a panel no longer undoes itself:** changing a panel's name and then, straight away, its description (or
  where it is) could put the old name back, because each change sent all three and took the others from the panel's
  last report, which can be a second or two behind. HouseLights now remembers what it sent until the panel confirms it.
- **A sample show to try:** `Worship Service.json` (first called Sunday Service) in the HouseLights folder is a made-up church's whole service:
  32 lights, a stage plan with the stage, pulpit, seating and a fellowship hall, a cue list from doors open to lights
  up, presets, groups, a candlelight effect for communion, a celebration effect button, two macros, and house lights
  that Panic brings up. Open it with **File › Open Show…** to look around without any lights.
- **The download page's pictures use it:** every screenshot, the panel and phone pictures now show the sample show
  instead of a real church's, and the tutorial explains the stage plan's labelled areas (Platform, Screen, Pulpit,
  Seating) and the group buttons above the plan.

## 0.14.4 Beta (22 December 2026)

Panel program: **35**. Press **Review updates** on **Remote › Touch panels**.

- **Panels recover from a freeze by themselves:** if a panel's touch screen and USB stop responding for 20 seconds
  (it happened once to a 4" panel on 21 December), the panel restarts itself and reconnects. It holds no lighting
  state, so nothing changes on the lights. The Remote screen's log then says the panel froze (or crashed) and
  restarted itself. Long jobs such as program updates and Wi-Fi scans keep the watchdog informed so it never fires
  during them; a rescue-network scan now gives up after 10 seconds instead of up to a minute. UNTESTED on a real
  frozen panel.
- **A tap is only confirmed once it happened:** a phone or Wi-Fi panel is now told "done" only after the lights have
  actually taken the press; one that came too late is answered "busy; try again" instead of a false "done".
- **Review updates keeps watching after you close it:** panels on their way back stay tracked, **Updating the panels…**
  in the heading opens the list again, and a panel that is still restarting is not sent the update twice.

## 0.14.3 Beta (22 December 2026)

Panel program: **34** (unchanged).

- **Panel updates you can review:** **Review updates** on **Remote › Touch panels** (it replaces **Update all**) lists
  each panel that needs a newer program: its name, size, USB or Wi-Fi, and version. Untick any you want to leave for
  later, then press **Update**. Each panel's progress is shown, and **Back on version 34** appears only once that panel
  has really come back on the new program; one that doesn't within three minutes says so and offers **Try again**.
  Once everything is sent you can close the list. A single Wi-Fi update now says "Sent; the panel restarts…" instead of
  claiming it worked before the panel is back.
- **Volunteer guide, booth card, service checklist and site tutorials** brought up to date with 0.14 (by ChatGPT): Space
  is not GO while typing or editing, the phone's Blackout needs two taps to turn on, Panic with no House light ticked,
  **Hold at full** and **Return to show**, the panel menu's **Web PIN**, and the phone's **Offline** message. The booth
  card still prints on one page.

## 0.14.2 Beta (22 December 2026)

Panel program: **34** (unchanged).

Fixes from ChatGPT's review of the same changes:

- **Wi-Fi panels:** a tap the panel has given up on is never acted on later. Before, a tap that waited just under a
  second could still change the lights after the panel showed "HouseLights did not answer".
- **After a restart:** if the lights were held (another show had just been opened) with Master down or Blackout on,
  those now come back too, so the first press after a restart can't bring up lights they were keeping down.
- **MIDI:** switching a MIDI source off and on again no longer swallows its next button press.
- **Saving:** pressing Escape while an effect, a scene update or an app update is being saved no longer hides the
  error or Try again.
- **Off and auto-advance:** pressing a scene's **Off** now stops the cue list's automatic advance, the same as pressing
  or toggling a scene.

## 0.14.1 Beta (22 December 2026)

Panel program: **34** (unchanged).

Fixes from a review of everything since 0.12.3:

- **Phones and Wi-Fi panels stay connected:** a phone that drops off at the wrong moment no longer restarts the phone
  remote for everyone; one device can hold only three connections at once, so one misbehaving phone can't lock out the
  others; and a tap that took longer than a second to arrive is not acted on, so a panel that said "Not sent" never
  changes the lights a few seconds later.
- **Clear answers on phones:** a wrong PIN or "busy" reply now reaches the phone instead of a bare network error, and
  editing the show while a phone presses no longer looks like a wrong PIN (it asks to try again).
- **Macros and the cue list:** a macro that starts a scene no longer stops the cue list's automatic advance; only a
  scene pressed by a person does.
- **Autosave:** the show is still saved if the recovery snapshot can't be taken.

## 0.14.0 Beta (22 December 2026)

Panel program: **34**.

Easier to use, from a review of everything volunteers do (by ChatGPT):

- **Phones:** the phone remote is redesigned: big thumb-sized scene buttons, a clear lit state, Master and Blackout at
  the bottom, and **Blackout asks for a second tap** so a pocket or a stray thumb can't black out the room. A **QR code**
  on **Remote › Phones and tablets** opens the page from a phone's camera (it holds the address only, never the PIN).
- **Live:** in **Edit buttons**, clicking a scene or macro opens it for editing instead of firing it (each has a small
  **Run**). The cue list shows the current and next cue in full above **GO**, and **Control from ProPresenter…** opens
  the MIDI settings.
- **Update scene** shows which lights it will capture and asks before overwriting the scene.
- **Patch:** a new show starts with **Open your church's show**; the House light and Master columns explain themselves,
  and Patch warns when no light is a house light (Panic then brings up every light). The address reminder is always
  shown.
- **Channel tests:** the header counts held channels on every universe; Monitor's buttons read **Hold at full** and
  **Return to show**.
- **Effects and macros:** **Cycle time** with Faster and Slower; effect-only buttons say **Effect overlay**; a macro's
  start-of-service steps ask which scene to start; an effect that fails to save keeps your settings.
- **Touch panels (program 34):** an art pass: selected settings and PIN keys in amber, clearer text, labels that no
  longer crowd their icons. Press **Update all**.

## 0.13.2 Beta (22 December 2026)

Panel program: **33** (unchanged; now also for the 2.4" board).

- **2.4-inch touch panels:** the ESP32-2432S024R ("2.4 inch Cheap Yellow Display") works as a panel. Plug it in by USB
  and press **Install for 2.4-inch** in its row on **Remote › Touch panels**; after that it is listed as a 2.4-inch
  panel and updates like the others. Tried on one of the boards: the picture and touch work.
- **Three new tutorial pictures** on the download page, painted by ChatGPT: scenes and presets, the cue list and effects,
  and setting up lights.

## 0.13.1 Beta (22 December 2026)

Panel program: **33** (unchanged).

A visual pass over the whole app by ChatGPT, as art director. Nothing works differently.

- **Live:** bolder colour strips on scene buttons and cues, larger cue names, a clearer On/Next, and a deep-blue stage
  behind the lights in the stage preview (its heading now says it is a preview of what HouseLights is sending).
- **New effect:** each kind has a small moving preview of what it does (still, if your Mac is set to reduce motion).
- **Stage:** names and descriptions sit on small dark labels, so close-together lights no longer print over each other;
  point at a light to read its whole description.
- **Monitor:** patched channels and their levels stand out; unused channels step back.
- **Patch, Devices, Remote:** **Universes…** is a proper button, Devices has a friendly empty page, rows and sections are
  easier to follow, and dialogs scroll inside themselves so their buttons stay in reach.

## 0.13.0 Beta (22 December 2026)

Panel program: **33** (unchanged).

Ready for the first live service, after a review of everything that could go wrong on the day:

- **Phones:** the phone remote has its own small web server, with a time limit on every connection, so a phone that
  stalls or a slow Wi-Fi connection can never lock the other phones and panels out.
- **Pressing a scene by hand stops the countdown:** if a cue is about to move on by itself and you press a scene instead,
  the cue list stops counting, so it cannot take over a moment later. **Stop auto** now stays in view (also while editing
  buttons), and **Back** on the first cue stops the countdown too.
- **Blackout means dark:** channels turned up in Monitor go dark with Blackout too, and opening another show turns all
  channel tests off.
- **Restarting after a crash never brings back the wrong look:** HouseLights only restores the last look if it was made
  for exactly the same lights at the same addresses; after opening another show, it holds the lights instead.
- **The stage view on Live says when it is only a preview:** "Held", "No DMX interface" or "Channel tests on".
- **Panels and MIDI:** two scenes whose long names start the same can no longer share a panel button. ProPresenter
  sending the same note by two routes starts its scene once, and **Remote › ProPresenter and MIDI** lists each MIDI
  source with an **On** tickbox.
- **Safer housekeeping:** opening another show starts a fresh Undo history (Undo could otherwise put the old show's
  levels on the new patch), and an update is not installed if the show could not be saved first.

## 0.12.3 Beta (22 December 2026)

Panel program: **33** (unchanged).

- **"Busy" instead of a silent miss:** if HouseLights is ever flooded with commands (a faulty controller, say) and has to
  turn one away, the screen says so ("HouseLights is busy; try again"), a phone gets the same message, and a change to
  the show is not recorded as made. Monitor shows how many were turned away, only if any were. Panic and Blackout are
  never turned away.

## 0.12.2 Beta (22 December 2026)

Panel program: **33** (unchanged).

Fixes from a third review, before the Christmas services:

- **Panic always wins over a change made just before it:** a show change made a moment before Panic now comes in first,
  so Panic acts on the newest version of the show and cannot be undone a moment later.
- **A universe you stop using goes dark:** when the last light leaves universe 2, 3 or 4, HouseLights keeps sending that
  universe with everything off, instead of going quiet and leaving the receiver holding the old look.
- **MIDI in the order it arrives:** a pad and a fader moved at almost the same moment now act in the order they came in.

## 0.12.1 Beta (22 December 2026)

Panel program: **33**.

- **Panels keep answering when USB gets busy:** a panel now reads its USB messages in small portions, so touch, the
  settings page and Wi-Fi always get their turn, and it no longer mistakes an error from its USB port for data (which
  could keep it busy forever). This is aimed at the 4" panel that stopped answering after HouseLights restarted on 21
  December; the cause is not proven, so tell us if a panel ever freezes again. Press **Update all** under Remote ›
  Touch panels.

## 0.12.0 Beta (22 December 2026)

Panel program: **32** (unchanged).

- **More than 512 channels (UNTESTED with real lights):** a show can use up to four DMX universes (2,048 channels). On
  **Patch**, press **Universes…** and give a light its universe. The DMXking sends universe 1 as always; Art-Net and sACN
  outputs send every universe that has lights (sACN universe 1, 2, 3, 4; Art-Net 0, 1, 2, 3, counted on from the
  universe set in Output). Monitor gets a button for each universe in use. Shows with one universe look and save exactly
  as before, and Lightkey projects with several universes now import them all.
- **The download page** lists where to buy both compatible touch panels, and has new tutorials for light effects, MIDI
  faders and pads, universes, and the stage plan's dots and copies.

## 0.11.0 Beta (22 December 2026)

Panel program: **32** (unchanged).

- **MIDI controllers (UNTESTED with a real controller):** besides notes from ProPresenter, HouseLights now hears Control
  Change (CC) faders, knobs and buttons. A fader or knob can set the master, a group or one light from 0 to 127; a CC
  button works like a pad (it fires when it goes above half way, and must come back down before it fires again). Each
  mapping has a **Learn** button: press it, move the control, and its type, number and channel are filled in. The Remote
  page shows the last MIDI message heard. Old shows open with their note mappings as before.
- **Panic and Blackout always come first:** even if something floods HouseLights with commands, Panic and Blackout act
  on the very next frame, and presses that were waiting from before a Panic are dropped so they cannot bring the lights
  back. The command queue has a fixed size, so a runaway sender can no longer use up memory.

## 0.10.0 Beta (21 December 2026)

Panel program: **32**.

- **Light effects.** Rainbow, Chase, Pulse, Flicker, Strobe and Circle (for moving heads). On Live, press **Edit buttons**,
  then **New effect…**: choose what it does, which lights (all, a group, or the lights selected on Stage), how fast, how
  spread out and how strong. Drag its chip onto a scene and it runs while that scene is on, or tick **Make a button for
  it** to switch it on and off on top of any scene. Strobe never flashes more than 10 times a second (and comes with a
  warning about photosensitive epilepsy). Panic stops every effect at once; Master and Blackout apply on top.
- **Panel pages:** a touch panel can now hold up to 36 buttons, 12 to a page; swipe sideways to change page, with small
  dots showing which. Panels with 12 or fewer look exactly as before, and older panel programs still get 12.
- **Safer:** recovery state left by another show is not used after a restart; a phone press that arrives slowly is
  checked again against the current PIN; a panel only scans for Wi-Fi networks on its own rescue network; a failed Wi-Fi
  save on a panel keeps its old settings.

## 0.9.13 Beta (21 December 2026)

Panel program: **30** (unchanged).

- **Picking a colour for a light that is off now turns it on:** on Stage, a light at 0% brightness (often a bar with no
  dimmer of its own, left off by a scene) used to take the colour and still look dark. Now it comes up to full, so the
  colour you pick is the colour you see. Lights already on keep their brightness.

## 0.9.12 Beta (21 December 2026)

Panel program: **30** (unchanged).

- **Drag a whole selection, copies and all:** in **Arrange stage**, lights picked several at a time (a box, Shift-click,
  **All** or a group) move together when you drag any of them, with every copy of each. A light or copy picked with a
  plain click still moves on its own, so copies can be placed one by one.

## 0.9.11 Beta (21 December 2026)

Panel program: **30** (unchanged).

- **Draw a light in more than one place:** select a light on Stage and press **Draw it again** (up to 12 copies). It is
  still one light: every copy shows its colour, clicking any copy selects the light (all its copies light up), and in
  **Arrange stage** each copy can be dragged to its own place. Good for a house light that covers several areas,
  together with the **Dots** shape. **Remove a copy** takes one away.

## 0.9.10 Beta (21 December 2026)

Panel program: **30** (unchanged).

- **Live shows the stage:** a small stage plan at the top of Live, every light glowing in its colour and brightness as
  scene buttons, GO, macros, touch panels and phones change it. Fold it away under **Stage** if you want the room.
- The left side of Live scrolls when scenes, macros and the stage plan are taller than the window.

## 0.9.9 Beta (21 December 2026)

Panel program: **30** (unchanged).

- **A light drawn as dots:** on the Stage plan, choose the **Dots** shape for a light (in the panel on the right) and set
  how many **Across** and **Down** (up to 16 each). The dots all light together in the light's colour, to show the area
  it covers, like a house light over the seats.
- The download page lists the **compatible panels** (the 4" ES3C40P and the 2.8" "Cheap Yellow Display"), with what to
  look for and which cable to use.

## 0.9.8 Beta (21 December 2026)

Panel program: **30**.

- **Fixed: a 4" panel could show black instead of its buttons after unlocking** (seen after changing it between House and
  Sound booth while it was locked). The panel draws each button in a small off-screen buffer; these now use the 4"
  board's extra memory, so they cannot run short. And if a buffer ever cannot be had, on any panel, the button is drawn
  plainly instead of being left black.
- The update notes read as normal sentences.

## 0.9.7 Beta (21 December 2026)

Panel program: **29** (unchanged).

- **Check for Updates…** now answers inside the window ("HouseLights 0.9.7 is the newest version"), where it can always
  be seen.

## 0.9.6 Beta (21 December 2026)

Panel program: **29** (unchanged).

- **HouseLights › Check for Updates…** looks for a newer version right away (it also checks by itself every few hours).
- The first version delivered by an update inside the app.

## 0.9.5 Beta (21 December 2026)

Panel program: **29** (unchanged).

- **Updates inside the app.** HouseLights checks quietly for a newer version a little after it opens and every few hours.
  When there is one, **Update 0.9.x** appears in the top bar: it shows what is new, and installs only when you press
  **Install now** (never by itself, so never in the middle of a service). Every update is signed, and HouseLights refuses
  one that is not. Installing restarts HouseLights in a few seconds; shows and settings stay.
- **Patch shows problems:** lights that share channels are marked in red with which channels and which light, a light
  that runs past channel 512 is flagged, and the add form suggests the first free address and says which channels the new
  lights will take.
- The README is up to date for the tech team.

## 0.9.4 Beta (21 December 2026)

Panel program: **29**.

- **The phone remote looks finished:** big scene buttons with each scene's colour on the edge, the one that is on glows
  and says "On", and Master and Blackout sit at the bottom within thumb reach (iPhone safe areas respected).
- **The panel's own settings page** (open the panel's address on a phone) is tidied into cards, shows which orientation is
  chosen, and puts the panel's details last.

## 0.9.3 Beta (21 December 2026)

Panel program: **28**.

- **Easier to read during a service:** scene names, cue names, the GO button and the master percentage are a little
  larger, and the whole app now shares one set of text sizes and spacing.
- **Panels show the date** under the lock-screen clock ("Sunday 21 December"; shorter on the 2.8" panel).

## 0.9.2 Beta (21 December 2026)

Panel program: **27** (unchanged).

- **Devices:** the light type you are editing is named at the top with its channel count, how many lights use it, and
  whether it is built in or this show's own; Save stays in view however far you scroll. A clashing channel name or a fine
  channel without its coarse one is flagged on its row, and Save waits until it is fixed.
- **Starting up:** the window shows the logo and "Starting HouseLights..." instead of a blank screen, and if it ever cannot
  start it says so calmly (the lights are run separately and keep their look) with a **Try again** button.

## 0.9.1 Beta (21 December 2026)

Panel program: **27**.

- **Touch panels look finished:** each button has a soft top edge; a scene that is on glows in its own colour with a
  bright border; the top bar's status is a short word and a dot; the lock-screen clock is lighter and dimmer for a dark room.
- **Remote is grouped by purpose:** Phones and tablets, Touch panels, ProPresenter and MIDI, and OSC, each with a one-line
  summary when folded ("3 connected, up to date, panel key OK").
- **Errors show where they happen:** a failed panel update stays on that panel's row; save and output problems keep their
  own line in the red bar while they last; a failed action stays until you dismiss it.
- **A booth card** to print and leave by the Mac (one page, on the download page), and a fuller volunteer guide.
- The download page has new pictures of the app and the panels, and new overview and feature text.

## 0.9.0 Beta (21 December 2026)

The first beta. Everything below is new since the proof of concept of 20 December.
Panel program: **26** (offered under Remote › Touch panels › Update all).

### Safer during a service
- Opening, starting or importing a show keeps the lights exactly as they are until you press something. Before, the new
  show's starting levels (usually off) went out at once.
- Pressing something that changes nothing, such as GO at the end of the cue list or the master right after start-up, no
  longer takes over lights that are holding a look.
- A runaway OSC sender can no longer stall the lights: the engine handles at most 200 commands per frame.
- If saving the recovery state fails (a full disk), it is tried again instead of being forgotten.
- Space on a button you reached with Tab presses that button; anywhere else Space is still GO.
- The phone remote answers several phones at once, so one stuck phone no longer holds up the others.

### Live
- The cue that is on has an amber edge and "On"; the next one says "Next"; GO names what it will start.
- A cue that follows by itself counts down ("Next: Sermon follows in 4 s"), with Stop auto beside it.

### Scenes, presets and macros
- Presets are a tidy list grouped by colour, with a right-click menu: put on its lights, edit, rename, duplicate, update
  from the selected lights, delete.
- Macros are easier: ready-made starters (start of service, fade to black, colour chase), quick-add steps, each step's
  time shown, Try a step, and Save and run.
- Friendly pictures on empty screens (no scenes, presets, macros or panels yet).

### Outputs
- A second output: Art-Net or sACN alongside the DMXking, sending the same channels (Monitor › Also send to), for house
  lights on an Art-Net adapter. A problem on one output never delays the other.
- Monitor: a colour legend, Patched only, Go to channel, larger channel numbers.
- The status says what it knows: "Sending Art-Net" (the box itself cannot confirm), "No frames lately", and "Holding the
  look" after a show is opened.

### Touch panels
- A start-up splash with the HouseLights logo, the panel's name and its program version.
- **Panel key:** settings and program updates over Wi-Fi need a key only HouseLights has, so the web remote's PIN is for
  pressing scenes only. Plug each panel into the Mac by USB once to give it the key.
- **Wi-Fi rescue:** a panel that cannot join its network for 2 minutes opens its own ("HouseLights panel <name>"). Join it
  with a phone, open 192.168.4.1, and give it the new network.
- Update all, updates over Wi-Fi for the 2.8" panels too, a clearer swipe-up menu, setting the lock PIN from the app
  (it locks at once), House and Sound booth panels, and the panel's settings page shows its connection and version again.

### Phone remote
- Shows "Connecting..." at first and "Not connected: trying again" (buttons dimmed, taps refused) when it loses
  HouseLights, then recovers by itself.

### Look and feel
- A new logo: two lights, amber and blue, crossing onto one pool of light.
- The window opens over most of the screen the first time and then remembers its size and place.
- The top bar fits the narrowest window, so Blackout and Panic are always in view.
- About HouseLights shows the version and credits.
- Devices keeps a design you have not saved yet when you switch tabs, and asks before putting it aside.
- The Remote screen scrolls again; MIDI notes and touch panels fold away.

### Download site
- A stage banner, a picture above each tutorial, and this list.

### Not yet tried on the real rig
The held look when opening a show, the panel key, Wi-Fi rescue, Art-Net alongside the DMXking, unplugging the DMXking
during a look, MIDI from ProPresenter, and an hour beside ProPresenter. These are the checks before 1.0.
