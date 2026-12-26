#!/usr/bin/env python3
"""What HouseLights costs this Mac: processor work, energy and memory of the app and its window (the web view).

    python3 -I scripts/usage.py [seconds] [app pid [web view pids, comma-separated]]

The first is the installed HouseLights unless a pid is given. A copy started from a shell does not own its web view as
far as macOS is concerned, so its web view's pids go in the last argument.

Cycles say more than time: a Mac with little to do slows its cores down, and the same work then takes more time.
An M1's fast cores do 3.2 billion a second each, its slow ones 2.1.
"""
import ctypes
import subprocess
import sys
import time

libproc = ctypes.CDLL("/usr/lib/libproc.dylib")
owner = ctypes.CDLL("/usr/lib/system/libquarantine.dylib").responsibility_get_pid_responsible_for_pid
TIMES, WAKEUPS, FOOTPRINT, CYCLES, ENERGY = (0, 1), 3, 7, 30, 40  # places in macOS's rusage_info_v6, after its uuid


def look(pid):
    info = (ctypes.c_uint64 * 80)()
    if libproc.proc_pid_rusage(pid, 6, ctypes.byref(info)) != 0:
        return None
    return list(info)[2:]


def name(pid):
    path = ctypes.create_string_buffer(4096)
    libproc.proc_pidpath(pid, path, 4096)
    return path.value.decode(errors="replace").rsplit("/", 1)[-1]


def main():
    seconds = float(sys.argv[1]) if len(sys.argv) > 1 else 10
    if len(sys.argv) > 2:
        app = int(sys.argv[2])
    else:
        found = subprocess.run(["pgrep", "-f", "/Applications/HouseLights.app/Contents/MacOS"], capture_output=True, text=True)
        if not found.stdout.strip():
            sys.exit("HouseLights is not open.")
        app = int(found.stdout.split()[0])
    everyone = map(int, subprocess.run(["ps", "-axo", "pid="], capture_output=True, text=True).stdout.split())
    mine = [p for p in everyone if p == app or owner(p) == app]
    mine += [int(p) for p in (sys.argv[3].split(",") if len(sys.argv) > 3 else []) if p and int(p) not in mine]
    before, start = {p: look(p) for p in mine}, time.time()
    time.sleep(seconds)
    after, took = {p: look(p) for p in mine}, time.time() - start
    base = (ctypes.c_uint32 * 2)()
    ctypes.CDLL(None).mach_timebase_info(base)
    rows = []
    for p in mine:
        a, b = before[p], after[p]
        if a and b:
            busy = sum(b[i] - a[i] for i in TIMES) * base[0] / base[1] / 1e9 / took
            rows.append((name(p), 100 * busy, (b[CYCLES] - a[CYCLES]) / 1e6 / took, (b[ENERGY] - a[ENERGY]) / 1e6 / took,
                         (b[WAKEUPS] - a[WAKEUPS]) / took, b[FOOTPRINT] / 2**20))
    print(f"{'':28}{'time':>9}{'work':>12}{'energy':>10}{'wakeups':>10}{'memory':>10}")
    for row in sorted(rows, key=lambda r: -r[2]) + [("together", *map(sum, zip(*(r[1:] for r in rows))))]:
        if row[2] > 1 or row[5] > 8 or row[0] == "together":
            print(f"{row[0][:27]:28}{row[1]:8.1f}%{row[2]:8.0f} M/s{row[3]:7.0f} mW{row[4]:8.0f}/s{row[5]:7.0f} MB")


main()
