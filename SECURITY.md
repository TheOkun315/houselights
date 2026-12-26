# Security

HouseLights controls stage and house lights. A problem that lets someone change the lights without permission,
for example by getting past the phone remote's PIN or the touch panels' key, is a security problem, even on a church
network.

## Reporting

Please don't open a public issue. Write to **houselights@theokun.com** with the steps to reproduce it and the HouseLights
version. You'll get an answer as soon as someone can look at it.

## What HouseLights protects, and what it doesn't

- **Phone remote:** a PIN of 4 to 8 digits, refused when easy to guess (like 1234 or 0000); a device is locked out for a
  minute after five wrong tries. It can only switch scenes, move the master and black out. It is plain HTTP on the
  church network, so anyone who can see that network's traffic could read the PIN.
- **Touch panels:** settings and program updates over Wi-Fi need a key only this Mac's HouseLights has, given to each
  panel over USB.
- **OSC (port 7700):** has no PIN. By default it only accepts messages from programs on the same Mac; **Accept from
  the network** under **Remote › OSC** lets anything on the network work the lights, including Panic and Blackout, so
  use it only on a network that guests can't join.
- **Show files** hold the phone remote's PIN. Share them by flash drive, not by email or on the web.
