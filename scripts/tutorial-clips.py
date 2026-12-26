#!/usr/bin/env python3
"""Records the step-by-step tutorial's clips from the installed HouseLights, and turns them into small MP4s.

    python3 scripts/tutorial-clips.py rec DIR        captures the HouseLights window (only that window, about 6 times a
                                                     second) into DIR until stopped (Ctrl-C or kill)
    python3 scripts/tutorial-clips.py make DIR NAME  makes site/img/tutorial/NAME.mp4 and NAME-poster.jpg from DIR

Only the HouseLights window is captured (screencapture -l), so the rest of the screen stays yours, and the window can
be behind others. Load a tutorial show first with scripts/sample-show.sh and put yours back with its restore.
While making the clip, stretches where nothing changes (someone thinking, waiting for a click) are cut to under a
second, so a few minutes of clicking become a short clip. The last frame is held for a moment before it loops.
"""
import json, os, signal, subprocess, sys, tempfile, time

FIND_WINDOW = r'''
import CoreGraphics
let list = CGWindowListCopyWindowInfo(CGWindowListOption(arrayLiteral: .optionAll), kCGNullWindowID) as! [[String: Any]]
for w in list where (w[kCGWindowOwnerName as String] as? String ?? "") == "HouseLights" {
  let name = w[kCGWindowName as String] as? String ?? ""
  let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
  if name.hasSuffix("HouseLights"), (b["Height"] as? Double ?? 0) > 300 { print(w[kCGWindowNumber as String]!); break }
}
'''

WIDTH = 1280          # the page shows the clips at most about 900 px wide; 1280 stays sharp on Retina screens
HOLD_MAX = 0.7        # longest an unchanged picture stays on screen, in seconds
LAST_HOLD = 2.5       # the finished look, before the clip loops
FPS = 15


def window_id():
    for _ in range(50):
        out = subprocess.run(["swift", "-"], input=FIND_WINDOW, capture_output=True, text=True).stdout.strip()
        if out:
            return out
        time.sleep(0.3)
    sys.exit("No HouseLights window found. Is HouseLights open?")


def rec(folder):
    os.makedirs(folder, exist_ok=True)
    wid = window_id()
    stop = []
    signal.signal(signal.SIGTERM, lambda *_: stop.append(1))
    signal.signal(signal.SIGINT, lambda *_: stop.append(1))
    print(f"Recording window {wid} into {folder}", flush=True)
    while not stop:
        t = time.time()
        path = os.path.join(folder, f"{t:.3f}.jpg")
        if subprocess.run(["screencapture", "-l", wid, "-o", "-x", "-t", "jpg", path]).returncode != 0:
            wid = window_id()  # the window was closed and opened again
        time.sleep(max(0, 0.16 - (time.time() - t)))


def make(folder, name):
    from PIL import Image, ImageChops, ImageStat
    frames = sorted((f for f in os.listdir(folder) if f.endswith(".jpg")), key=lambda f: float(f[:-4]))
    # Optional cut.json: {"start": s, "end": s} in seconds since the first frame, and "crop": [x, y, w, h] in the
    # captured window's pixels, to keep only part of the window (such as away from the phone remote's address).
    cut = os.path.join(folder, "cut.json")
    c = json.load(open(cut)) if os.path.exists(cut) else {}
    t0 = float(frames[0][:-4])
    frames = [f for f in frames if c.get("start", 0) <= float(f[:-4]) - t0 <= c.get("end", 1e9)]
    out_dir = os.path.join(os.path.dirname(__file__), "..", "site", "img", "tutorial")
    work = tempfile.mkdtemp()
    kept, last_small = [], None
    for f in frames:
        img = Image.open(os.path.join(folder, f)).convert("RGB")
        if "crop" in c:
            x, y, w, h = c["crop"]
            img = img.crop((x, y, x + w, y + h))
        small = img.resize((320, 200)).convert("L")
        if last_small is not None and ImageStat.Stat(ImageChops.difference(small, last_small)).mean[0] < 0.04:
            kept[-1][1] = float(f[:-4])  # same picture: only its time on screen grows
            continue
        last_small = small
        h = round(img.height * WIDTH / img.width / 2) * 2
        p = os.path.join(work, f"{len(kept):05}.png")
        img.resize((WIDTH, h), Image.LANCZOS).save(p)
        kept.append([p, float(f[:-4])])
    lines = []
    for i, (p, t) in enumerate(kept):
        nxt = kept[i + 1][1] if i + 1 < len(kept) else None
        d = LAST_HOLD if nxt is None else min(HOLD_MAX, max(1 / FPS, nxt - t))
        lines += [f"file '{p}'", f"duration {d:.3f}"]
    lines.append(f"file '{kept[-1][0]}'")
    open(os.path.join(work, "list.txt"), "w").write("\n".join(lines) + "\n")
    mp4 = os.path.join(out_dir, f"{name}.mp4")
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i",
                    os.path.join(work, "list.txt"), "-vf", f"fps={FPS},format=yuv420p", "-c:v", "libx264",
                    "-preset", "slow", "-crf", "30", "-tune", "stillimage", "-movflags", "+faststart", "-an", mp4],
                   check=True)
    Image.open(kept[-1][0]).convert("RGB").save(os.path.join(out_dir, f"{name}-poster.jpg"), quality=78)
    secs = sum(float(l.split()[1]) for l in lines if l.startswith("duration"))
    print(f"{mp4}: {len(kept)} pictures, {secs:.0f} s, {os.path.getsize(mp4) / 1e6:.1f} MB")


if __name__ == "__main__":
    if len(sys.argv) >= 3 and sys.argv[1] == "rec":
        rec(sys.argv[2])
    elif len(sys.argv) == 4 and sys.argv[1] == "make":
        make(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
