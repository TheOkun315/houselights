package com.theokun.houselights;

import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.Socket;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

/** Finds LightUsher on the network the phone is on, by knocking on its door at every address there. No Android in here, so that it can be tried on a computer. */
final class Finder {
    static final int PORT = 7701;
    private static final int KNOCK_MS = 700, READ_MS = 2500;
    /** Never more than this many addresses: a network can be larger than anybody wants to wait for. */
    static final int MOST = 1022;

    private Finder() {}

    /**
     * The addresses to ask: the phone's own network, at most {@link #MOST} of them. On a larger one, those nearest to the
     * phone's own. Empty for an address that is not on a private network, whose neighbours are strangers.
     */
    static List<String> neighbours(InetAddress own, int prefix) {
        List<String> all = new ArrayList<>();
        if (!(own instanceof Inet4Address) || !(own.isSiteLocalAddress())) return all;
        byte[] b = own.getAddress();
        int me = (b[0] & 255) << 24 | (b[1] & 255) << 16 | (b[2] & 255) << 8 | (b[3] & 255);
        int bits = 32 - Math.max(22, Math.min(30, prefix));
        int first = me & -(1 << bits);
        for (int i = 1; i < (1 << bits) - 1; i++) {
            int a = first + i;
            if (a != me) all.add((a >>> 24) + "." + (a >>> 16 & 255) + "." + (a >>> 8 & 255) + "." + (a & 255));
        }
        // The nearest first: they are in the same small network most often.
        int own8 = me >>> 8;
        all.sort((x, y) -> Boolean.compare(!x.startsWith(dotted(own8)), !y.startsWith(dotted(own8))));
        return all;
    }

    private static String dotted(int top24) {
        return (top24 >>> 16 & 255) + "." + (top24 >>> 8 & 255) + "." + (top24 & 255) + ".";
    }

    /** Asks them all, many at a time. {@code found} hears of each as "host:port", from other threads. Returns when done, or when interrupted. */
    static void look(List<String> hosts, int port, Consumer<String> found) throws InterruptedException {
        ExecutorService pool = Executors.newFixedThreadPool(64);
        try {
            for (String host : hosts) pool.execute(() -> {
                if (knock(host, port) && isLightUsher(host + ":" + port)) found.accept(host + ":" + port);
            });
            pool.shutdown();
            pool.awaitTermination(40, TimeUnit.SECONDS);
        } finally {
            pool.shutdownNow();
        }
    }

    private static boolean knock(String host, int port) {
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress(host, port), KNOCK_MS);
            return true;
        } catch (IOException | RuntimeException e) {
            return false;
        }
    }

    /** Its page says so. Something else may answer at the same port. */
    static boolean isLightUsher(String address) {
        HttpURLConnection c = null;
        try {
            c = (HttpURLConnection) new URL("http://" + address + "/").openConnection(Proxy.NO_PROXY);
            c.setConnectTimeout(READ_MS);
            c.setReadTimeout(READ_MS);
            c.setInstanceFollowRedirects(false);
            if (c.getResponseCode() != 200) return false;
            byte[] start = new byte[4096];
            int n = 0;
            try (InputStream in = c.getInputStream()) {
                for (int r; n < start.length && (r = in.read(start, n, start.length - n)) > 0; ) n += r;
            }
            String page = new String(start, 0, n, StandardCharsets.UTF_8);
            return page.contains("<title>LightUsher") || page.contains("<title>HouseLights");  // its name until 0.73.1
        } catch (IOException | RuntimeException e) {
            return false;
        } finally {
            if (c != null) c.disconnect();
        }
    }

    /**
     * What somebody typed as "host:port", or null. Only what can be on the church's own network: a private IPv4 address or a
     * name ending in .local, so that the PIN is never typed into a page from somewhere else.
     */
    static String address(String typed) {
        String s = typed.trim().toLowerCase(java.util.Locale.ROOT).replaceFirst("^http://", "").replaceFirst("/.*$", "");
        int port = PORT;
        int colon = s.indexOf(':');
        if (colon >= 0) {
            try {
                port = Integer.parseInt(s.substring(colon + 1));
            } catch (NumberFormatException e) {
                return null;
            }
            s = s.substring(0, colon);
        }
        if (port < 1 || port > 65535) return null;
        if (s.matches("[a-z0-9]([a-z0-9-]*[a-z0-9])?\\.local")) return s + ":" + port;
        if (!s.matches("\\d{1,3}(\\.\\d{1,3}){3}")) return null;
        int[] p = new int[4];
        String[] parts = s.split("\\.");
        for (int i = 0; i < 4; i++) if ((p[i] = Integer.parseInt(parts[i])) > 255) return null;
        boolean near = p[0] == 10 || p[0] == 192 && p[1] == 168 || p[0] == 172 && p[1] >= 16 && p[1] < 32 || p[0] == 169 && p[1] == 254;
        return near ? p[0] + "." + p[1] + "." + p[2] + "." + p[3] + ":" + port : null;
    }
}
