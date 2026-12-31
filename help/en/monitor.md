title: Monitor: checking the output
group: Running a service
tab: Monitor
words: status, output, DMX interface, ready, check, channels, test, log, report, diagnose
---
**Monitor** shows what LightUsher is sending and whether the DMX interface works. Come here before a service, or when something is wrong.

## Check before a service
1. Press **Ready for service?**. It changes nothing. It looks at the interface, **Master**, **Blackout**, **Panic**, the panels, the phone remote and more.
2. Anything to look at is marked with **!**.
3. Tick **Look by itself before each service** to have it check on its own at a set time.
4. Press **Check the lights…** to turn on one light at a time and press **Works** or **Not working**. Do this before people arrive: the others go dark meanwhile.

## The other parts
- **Output setup:** choose the **DMX interface**, or a network box, and **Also send to** a second one.
- **Channels:** the levels being sent. **Patched only** and **Go to channel** help find one. **Universe** buttons appear when there is more than one.
- **Hold at full** tests one channel. Press **Return to show** when done. It changes real lights, so never do it during a service.
- **Service log:** what happened today, with times.
- **Report…:** one file to send to whoever helps you. See [Backup and reports](#backup-and-report).

## When it does not work
- **No DMX interface:** plug in the USB cable, or pick the interface under **DMX interface**.
- **A channel will not change:** it is held in test. Press **Return to show**.
- **Sending Art-Net** only means LightUsher is sending, not that the box received it.
