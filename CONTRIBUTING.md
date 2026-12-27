# Contributing to LightUsher

Thank you for helping. LightUsher runs real lights during live church services, so it is built carefully: a change
that makes the lights flicker, go dark or freeze in the middle of a service is worse than no change at all.

## Ground rules

- **Hold the last look.** On an error, the lights keep what they had. Never go dark because something failed.
- **Never block the DMX thread** on the window, a file, the network or a device. The engine sends 40 frames a second
  whatever else is happening.
- **Mark what wasn't tried for real.** If a change hasn't been tried with real lights, a real touch panel or a real
  controller, write UNTESTED beside it in the CHANGELOG and the docs.
- **Plain words.** The people using this are church volunteers. Name things by what they do, and keep messages short.
- **Say "service", not "Sunday".** Churches meet on different days.

## Building

See **For developers** in the [README](README.md) for building the app and the touch panel programs.

## Before you send a change

- `cd src-tauri/engine && cargo test` passes, and `cargo clippy --all-targets` is clean.
- `npm run check` reports 0 errors and 0 warnings, and its language pack check passes.
- For touch panel changes, `python3 panel/tests/test_rooms.py` and `test_mac.py` pass and every board still builds with PlatformIO.
- New behaviour comes with a test where one can be written, and with a line in [CHANGELOG.md](CHANGELOG.md).
- Real shows never go into the repository: they can hold a phone remote PIN. Use made-up shows like those in
  `examples/`.

## Translating LightUsher

LightUsher's words live in language packs, one JSON file per language in `src/lib/i18n/`. `en.json` is the source of
every key; the others are Spanish (`es`), Portuguese (`pt-BR`), French (`fr`), German (`de`), Korean (`ko`),
Simplified Chinese (`zh-Hans`), Indonesian (`id`), Filipino (`fil`) and Vietnamese (`vi`). All but English and Spanish
were translated by Claude and have not been read by a native speaker yet: a fix from someone who speaks the language
is the most useful contribution there is. The window, the menus, the quit alert, the Mac's own dialogs, the phone remote page
and the engine's messages all read from them. The touch panels' own words are in their program, in `panel/firmware/include/words.h` (English and Spanish); a new
language there needs a new panel program.

To make a pack for a new language, or improve one:

1. **Copy `src/lib/i18n/en.json`** to a file named for the language, such as `fr.json` or `pt-BR.json`. Set `"code"`
   to the language code (`fr`, `pt-BR`) and `"name"` to the language's name in that language (`Français`). The name is
   what LightUsher › Language shows.
2. **Translate each value in `"strings"`.** Keep the keys as they are. Rules, which LightUsher checks (it leaves out
   any entry that breaks one, and uses English there):
   - Placeholders such as `{count}` or `{name}` stay exactly as they are; you may move them. No other `{` or `}`.
   - Plain text only: no HTML. Never more than three times the English length, and short is better: buttons and
     tabs have little room.
   - A key ending in `.one` and `.other` is a text that changes with a number. Add the forms your language needs
     (`.zero`, `.two`, `.few`, `.many`) as the [Unicode plural rules](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html)
     name them.
   - `msg.*` are the engine's messages. LightUsher recognises them by their English, so translate them like the rest.
   - Leave out a key you have not translated yet: English is shown in its place. A half-finished pack works.
   - Say "service", not "Sunday", and use the words volunteers at your church already use for lighting.
3. **Try it.** Put the file in LightUsher's `Languages` folder,
   `~/Library/Application Support/com.houselights.desktop/Languages/`, and open LightUsher again. Choose it under
   **LightUsher › Language**, where it is marked "(Languages folder)". A pack there never replaces a built-in pack:
   it is its own choice, and for a language LightUsher already has, what it lacks comes from the built-in pack, then
   English. Phones show the pack too while it is chosen on the Mac. Entries left out are listed in the log (run
   LightUsher from Terminal to see them: `/Applications/LightUsher.app/Contents/MacOS/houselights`).
4. **Check it** in a clone: put the file in `src/lib/i18n/` and run `npm run check:languages`. It fails on any entry
   LightUsher would leave out, and says how complete each pack is (`-- --missing fr` lists what is left).
5. **Open a pull request** with the file. A new built-in pack also needs a line in `BUILT_IN` in
   `src-tauri/src/i18n.rs`. Say who has read it through, ideally a volunteer who will use it.

When you add or change a text in the code, add its key to `en.json` (the check fails if one is missing) and use it
with `t("area.name")`, `tn("area.name", count)` for a number, or `pieces(...)` for a sentence with a link or bold word
in it. Never put a pack's text into HTML. For an engine message, add a `msg.*` key with its exact English.

## Reporting a problem

Open an issue. Say what you pressed, what you expected and what happened, and include the LightUsher version
(**LightUsher › About LightUsher**) and, for a touch panel, its program number. For anything that could let someone
else control the lights, follow [SECURITY.md](SECURITY.md) instead.
