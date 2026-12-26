package com.theokun.houselights;

import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.List;
import java.util.Random;

/** Reads the QR code of HouseLights from pictures as a hand-held phone takes them of a screen: turned, from the side (up to 30
 *  degrees; at 45 it cannot), small, blurred, dim and grainy. */
final class CodeTest {
    private static final int W = 1280, H = 720;

    public static void main(String[] args) throws Exception {
        List<String> code = Files.readAllLines(Paths.get(args[0]));
        String want = args[1];
        Random random = new Random(7);
        int read = 0, all = 0;
        for (int turn = 0; turn < 360; turn += 30) {
            for (int slant : new int[] {0, 15, 30}) {
                for (int size : new int[] {150, 250, 480}) {
                    byte[] picture = picture(code, turn, slant, size, 20, 150, 8, random);
                    all++;
                    String got = Code.read(picture, W, H);
                    if (args.length > 2 && got == null) System.out.println("not read: turned " + turn + ", from " + slant + " degrees beside, " + size + " points wide");
                    if (want.equals(got)) read++;
                    else if (got != null) throw new AssertionError("read wrongly: " + got);
                }
            }
        }
        System.out.println(want + ": read " + read + " of " + all + " pictures, none wrongly");
        if (read < all * 0.95) throw new AssertionError("too few");
        if (Code.read(new byte[W * H * 3 / 2], W, H) != null) throw new AssertionError("a code in the dark");
        long start = System.nanoTime();
        byte[] noise = new byte[W * H * 3 / 2];
        random.nextBytes(noise);
        for (int i = 0; i < 20; i++) if (Code.read(noise, W, H) != null) throw new AssertionError("a code in noise");
        System.out.println("a picture without a code takes " + (System.nanoTime() - start) / 20_000_000 + " ms here");
        if (!Finder.address(want).equals(want.substring(7).toLowerCase())) throw new AssertionError(Finder.address(want));
    }

    /** NV21, as Android's camera gives it: brightness first, then colour, which nobody reads. */
    private static byte[] picture(List<String> code, int turn, int slant, int size, int dark, int light, int grain, Random random) {
        int n = code.size();
        double[] at = new double[W * H];
        double cos = Math.cos(Math.toRadians(turn)), sin = Math.sin(Math.toRadians(turn));
        for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
            double sum = 0;
            for (int s = 0; s < 4; s++) {
                double dx = x + (s % 2) * 0.5 - W / 2.0, dy = y + (s / 2) * 0.5 - H / 2.0;
                // Held beside the screen at four times the code's width: narrower, and smaller towards the far side.
                double away = Math.toRadians(slant), u = dx / (Math.cos(away) - dx / size * Math.sin(away) / 4);
                double v = dy * (1 + u / size * Math.sin(away) / 4);
                double cx = (u * cos + v * sin) / size * n + n / 2.0, cy = (v * cos - u * sin) / size * n + n / 2.0;
                boolean paper = cx >= -2 && cy >= -2 && cx < n + 2 && cy < n + 2;
                boolean inside = cx >= 0 && cy >= 0 && cx < n && cy < n;
                // Outside the white frame: HouseLights' own dark window.
                sum += !paper ? dark + 12 : inside && code.get((int) cy).charAt((int) cx) == '1' ? dark : light;
            }
            at[y * W + x] = sum / 4;
        }
        byte[] out = new byte[W * H * 3 / 2];
        for (int y = 1; y < H - 1; y++) for (int x = 1; x < W - 1; x++) {
            double soft = 0;
            for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) soft += at[(y + j) * W + x + i];
            out[y * W + x] = (byte) Math.max(0, Math.min(255, soft / 9 + random.nextGaussian() * grain));
        }
        return out;
    }
}
