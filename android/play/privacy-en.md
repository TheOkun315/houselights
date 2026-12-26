# Privacy policy: HouseLights Remote (Android)

The maker of HouseLights Remote does not receive any data from this app. It has no account, no ads, no analytics and no
tracking, and it sends nothing to us or to any server of ours.

## What is kept on your phone
- The address of the Mac that runs HouseLights.
- The PIN you typed, so that you type it once.
- Which panels you last chose for messages, and, while the app stays open, the messages you sent.

The app leaves this out of Android's cloud backup. The lock button in the remote removes the PIN. Clearing the app's storage
in the phone's settings, or removing the app, removes all of it.

## What is sent, and where
- To find HouseLights, the app asks the addresses on your own local network for the HouseLights page.
- After that it talks to your Mac over your network: the PIN, the buttons you press, and what you type (messages and notes
  about lights). The Mac keeps what it needs as part of HouseLights, for example a light's note in your show. After too
  many wrong PINs the Mac writes your phone's network address in its own log.
- This connection is **not encrypted** (plain http). Somebody else on the same network could read it, the PIN included.
  Use a network you trust and a PIN you use nowhere else.
- If you tap a web link, it opens in your phone's browser.

"Try without a Mac" uses a made-up show inside the app. It sends nothing.

## Camera
The camera is asked for only when you press "Scan the QR code". The pictures are read on the phone to find the code. They
are not saved and not sent. The code holds only the Mac's address, never the PIN. You can refuse and type the address.

## Other software
The remote is shown with Android System WebView, the browser part built into Android, which is Google's and follows
Google's terms and your phone's settings. QR codes are read on the phone with the ZXing library.

## Contact
Questions about privacy: houselights@theokun.com

26 December 2026. The app is in beta.
