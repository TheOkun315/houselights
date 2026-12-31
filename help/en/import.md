title: Bringing a show or lights over
group: Setting up
tab:
words: import, Lightkey, QLC+, MVR, spreadsheet, CSV, move, transfer, other app, open another show
---
LightUsher can bring lights and more from another show or app. It only reads the file, never changes it.

## Import
1. Open **Patch** and press **Import lights…**.
2. Choose a file: another LightUsher show, a spreadsheet (CSV or TSV), a QLC+ workspace, an MVR file, or a Lightkey project (`.lightkeyproj`).
3. Tick what to bring in, and check names, addresses and stage places.
4. If your show already has things, choose **Merge and replace.** or **Merge and keep everything from both.**
5. Press the button that adds it, then **File › Save As…** to give it its own file.

## What comes over
- A LightUsher show: any part you tick, but never its phone PIN or panel settings.
- A Lightkey project: lights, device types, presets, cues as scenes, and MIDI notes. A CSV from its Fixture Manager brings lights only.
- A spreadsheet needs `Address` and `Model` columns at least.

Imports from QLC+ and MVR have not been tried with real files.

## When it does not work
- **An item could not be read:** it is listed with a reason.
- **Unknown model:** choose a device type for it.
- **Wrong look afterwards:** choose **Edit › Undo**, or **File › Earlier Versions…**.

Do not import during a service.
