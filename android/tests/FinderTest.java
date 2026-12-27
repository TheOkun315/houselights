package com.theokun.houselights;

import com.sun.net.httpserver.HttpServer;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/** Tries the search on this computer, without a phone: android/test.sh. */
final class FinderTest {
    public static void main(String[] none) throws Exception {
        List<String> home = Finder.neighbours(InetAddress.getByName("192.168.4.20"), 24);
        same(253, home.size());
        same(false, home.contains("192.168.4.20") || home.contains("192.168.4.0") || home.contains("192.168.4.255"));
        List<String> wide = Finder.neighbours(InetAddress.getByName("10.1.6.9"), 16);
        same(1021, wide.size());
        same(true, wide.get(0).startsWith("10.1.6.") && wide.get(254).startsWith("10.1.6.") && !wide.get(255).startsWith("10.1.6."));
        same(true, wide.contains("10.1.4.1") && wide.contains("10.1.7.254"));
        same(0, Finder.neighbours(InetAddress.getByName("8.8.8.8"), 24).size());
        same(0, Finder.neighbours(InetAddress.getByName("fe80::1"), 64).size());

        same("192.168.1.20:7701", Finder.address(" 192.168.1.20 "));
        same("192.168.1.20:7702", Finder.address("http://192.168.1.20:7702/panel?x=1"));
        same("church-mac.local:7701", Finder.address("Church-Mac.local"));
        for (String bad : Arrays.asList("", "8.8.8.8", "example.com", "192.168.1", "192.168.1.300", "10.0.0.1:0", "10.0.0.1:x", "10.0.0.1:70000",
            "evil.com#.local", "a@b.local", "192.168.1.20.evil.com", "[::1]:7701", "https://192.168.1.20")) same(null, Finder.address(bad));

        HttpServer real = serve("127.0.0.1", 0, 200, "<!doctype html><title>LightUsher remote</title>");
        int port = real.getAddress().getPort();
        HttpServer older = serve("127.0.0.1", 0, 200, "<!doctype html><title>HouseLights remote</title>");
        HttpServer other = serve("127.0.0.1", 0, 200, "<title>Printer</title>");
        HttpServer error = serve("127.0.0.1", 0, 500, "<title>LightUsher remote</title>");
        same(true, Finder.isLightUsher("127.0.0.1:" + port));
        same(true, Finder.isLightUsher("127.0.0.1:" + older.getAddress().getPort()));
        same(false, Finder.isLightUsher("127.0.0.1:" + other.getAddress().getPort()));
        same(false, Finder.isLightUsher("127.0.0.1:" + error.getAddress().getPort()));
        same(false, Finder.isLightUsher("127.0.0.1:1"));
        List<String> found = new CopyOnWriteArrayList<>();
        Finder.look(Arrays.asList("127.0.0.2", "127.0.0.1", "nobody.invalid"), port, found::add);
        same(Arrays.asList("127.0.0.1:" + port), found);
        for (HttpServer s : Arrays.asList(real, older, other, error)) s.stop(0);

        // A whole network with nobody at most of the addresses, as at church: how long somebody waits.
        if (none.length > 0) {
            found.clear();
            long start = System.nanoTime();
            Finder.look(Finder.neighbours(InetAddress.getByName(none[0]), 24), Finder.PORT, found::add);
            System.out.println("this network: " + found.size() + " found besides this computer, in " + (System.nanoTime() - start) / 1_000_000 + " ms");
        }
        System.out.println("ok");
    }

    private static HttpServer serve(String host, int port, int code, String page) throws Exception {
        HttpServer s = HttpServer.create(new InetSocketAddress(host, port), 0);
        s.createContext("/", x -> {
            byte[] b = page.getBytes(StandardCharsets.UTF_8);
            x.sendResponseHeaders(code, b.length);
            x.getResponseBody().write(b);
            x.close();
        });
        s.start();
        return s;
    }

    private static void same(Object want, Object got) {
        if (want == null ? got != null : !want.equals(got)) throw new AssertionError("expected " + want + ", got " + got);
    }
}
