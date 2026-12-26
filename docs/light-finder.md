# Finding which light is which, and fixing the lights in one place

In a show that came from Lightkey, the names and places of the lights often do not match the real lights. The light
finder lets one person walk the room with a phone, make each light breathe in white one at a time, and fix everything
about the lights in one show: where they hang, their names and descriptions, the stage plan, groups, even a wrong
address. Then one command copies those fixes into every show that has the same lights, and changes nothing else in
them. Do the walking part when nobody needs the lights, not during a service or a rehearsal.

## 1. Make the finder (at home)

```bash
python3 scripts/light-finder.py make "shows/Our service.json" "shows/Light finder.json" --together "House Lights"
```

This makes `shows/Light finder.json`, with the same lights, universes, addresses, stage plan and groups as the show: one button per light, in address
order (`20 · Front 2`, `30 · Front 3`…), which makes that light breathe in white (a breath every half second) and turns the previous one off. The dimmers whose device type is
"House Lights" each have a button too, because some of them may really be cans lighting the stage. **House Lights on**
turns them all on at once, and stays on while you step through the others, so you can see the room. When you find the
real house lights, tick **House light** for them in **Patch**, and rename the cans (for example "Stage can left"). (With `--skip "House Lights"` instead, those lights get no button
of their own.) **All off** turns the breathing light off. It also makes
`.Light finder.original.json`, an untouched copy used in step 3. It is a hidden file (its name starts with a dot), so
**File › Open Show…** never offers it by mistake; leave it where it is.

The finder keeps the show's web remote PIN, so phones work as usual. It holds the PIN: copy it to the church Mac by
flash drive, not by email.

## 2. At church

1. Plug in the DMXking, open HouseLights, and choose **File › Open Show…** › `Light finder.json`.
2. On the phone, open the remote. Press **House Lights on** if the room is dark.
3. Press a light's button, find the light that breathes, then on the Mac: **Stage › Arrange stage**, drag that light
   to where it hangs, and give it a name and description people will understand ("Wash over the piano"). Or write it
   down and do the Mac part at home. Anything else about the lights can be fixed in the finder too:
   - **Stage:** each light's symbol, copies and dots, and the plan's labelled areas (Platform, Screen, Pulpit,
     Seating), and groups.
   - **Patch:** names, descriptions, the House light and Master ticks, a wrong address or universe, a wrong device
     type, and lights that were missing from the show.
4. Press the next button, and so on. **⌘S** saves your work into `Light finder.json`.
5. When done, open your usual show again with **File › Open Recent**.

## 3. Copy the names and places into your shows (at home)

Close HouseLights. First see what would change, without writing anything:

```bash
python3 scripts/light-finder.py apply --dry-run "shows/Light finder.json" "shows/Our service.json" "shows/Easter.json"
```

Then the same without `--dry-run` to do it. Only what you changed in the finder is copied, and nothing else in each
show changes: its scenes, presets, cues and settings, and every light you did not touch, stay as they were.

- Lights are matched by id, or, in a show made separately, by the universe, address and device type they had when the
  finder was made.
- A new address, universe or device type is copied only if those channels are free in that show; lights you added are
  added only if their channels are free. Anything left alone is listed, with the reason.
- A light you removed in the finder is only listed: remove it in that show's Patch if it is really gone.
- Each show is kept first as the hidden file `.<show>.before-finder.json` beside it (hidden, so **File › Open Show…** never offers it).

Open HouseLights and open the show with **File › Open Recent** to see the result. The tests for this tool are in
`scripts/test_light_finder.py` (`python3 scripts/test_light_finder.py`).
