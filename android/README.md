# HouseLights Remote for Android

HouseLights' phone remote as an Android app. It finds the Mac on the Wi-Fi and shows the page that HouseLights itself
serves, so the app needs no update when HouseLights changes.

- It keeps only the Mac's address. The PIN stays in the page's own storage.
- It asks for the network, and for the camera only once **Scan the QR code** is pressed. Pictures are not kept.
- The QR code holds only the Mac's address, never the PIN.
- iPhones don't use it: open the remote in Safari and choose **Add to Home Screen** instead.

## Build

    android/build.sh

No Gradle and no Android Studio. The top of `build.sh` lists the tools it needs (a Java kit and three of Google's
Android tools) and where they go. The results are `android/build/HouseLights-Remote.apk` and,
for Google Play, `HouseLights-Remote.aab`. Raise `CODE` in the script with
every version you give out.

The first build makes a signing key in `~/.houselights-keys`, with a password file beside it. **Back up both files, and
never commit them.** Phones only take an update that is signed with the same key.

## Test

    android/test.sh

This tries the part that finds HouseLights, on a Mac. Give it an address of your Mac to also time a search of a whole
network.

## Try it on a phone

With the phone connected and USB debugging on:

    adb install android/build/HouseLights-Remote.apk

Or send the file to the phone, open it, and allow installing from that source when Android asks. The phone needs to be on
the same Wi-Fi as the Mac. Try it between services first.

## Try without a Mac

`build.sh` makes `assets/practice.html` from HouseLights' own phone page and `practice/pretend-mac.js`
(`scripts/practice-page.py --offline`). It needs no network and sends nothing. `node practice/test.mjs` checks it.

## Tried, and not

Tried on virtual phones (Google's emulator) with Android 16 and 7: finding the Mac, scanning the QR code, typing an address,
the PIN, scenes, turning the phone, Wi-Fi lost and found, a built-in browser that is too old, which it says,
and the practice remote with only mobile data.
**UNTESTED on a real phone.**
