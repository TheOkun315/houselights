package com.theokun.houselights;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Outline;
import android.net.ConnectivityManager;
import android.net.LinkAddress;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The phone remote of HouseLights as an app: it finds the Mac on the church's network and shows the page that HouseLights
 * itself serves, full screen. So it is always as new as the HouseLights on the Mac, and knows nothing of its own but the
 * Mac's address.
 */
public final class MainActivity extends Activity {
    private static final String ADDRESS = "address";
    /** The version of the built-in browser (Chromium) that knows everything the page is written with. */
    private static final int OLDEST = 86;
    /** In the place of an address: the practice remote inside the app (scripts/practice-page.py), with a pretend Mac. */
    private static final String PRACTICE = "practice.invalid";

    private FrameLayout root;
    private SharedPreferences kept;
    private WebView web;
    /** "host:port" of the page that is shown. */
    private String address;
    private boolean failed;
    private Thread search;
    /** The camera, while a code is being looked for. */
    private Scanner scanner;
    private ConnectivityManager net;
    /** The network that everything here goes over. */
    private volatile Network over;
    /** The screen says that there is no Wi-Fi: it looks by itself once there is. */
    private boolean noWifi;
    /** Where each address answered, when the phone is on more than one network. */
    private final Map<String, Network> where = new ConcurrentHashMap<>();
    /** The last search that was begun, which may still be stopping. */
    private Thread looking;
    /** Counts the searches: what an earlier one still finds is not listed. */
    private volatile int round;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        kept = getSharedPreferences("remote", Context.MODE_PRIVATE);
        net = (ConnectivityManager) getSystemService(CONNECTIVITY_SERVICE);
        net.registerNetworkCallback(LOCAL, wifi);
        root = new FrameLayout(this);
        root.setBackgroundColor(getColor0(R.color.ground));
        // Clear of the status bar, the camera's notch and the keyboard: from Android 15 an app is drawn under all of them.
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(i.left, i.top, i.right, i.bottom);
                return WindowInsets.CONSUMED;
            }
            v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets.consumeSystemWindowInsets();
        });
        setContentView(root);
        // Somebody waits for a cue with it in the hand.
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::back);
        }
        look(null, true);
    }

    /** Wi-Fi or cable, with or without internet behind it. */
    private static final NetworkRequest LOCAL = new NetworkRequest.Builder()
        .addTransportType(NetworkCapabilities.TRANSPORT_WIFI).addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET).build();

    /** The phone moves to another access point, or the Wi-Fi comes back: the page goes on over the new one. */
    private final ConnectivityManager.NetworkCallback wifi = new ConnectivityManager.NetworkCallback() {
        @Override
        public void onAvailable(Network n) {
            if (over == null) use(n);
            runOnUiThread(() -> {
                if (noWifi && !isFinishing()) look(null, true);
            });
        }

        @Override
        public void onLost(Network n) {
            if (!n.equals(over)) return;
            List<Network> left = networks();
            left.remove(n);
            use(left.isEmpty() ? null : left.get(0));
        }
    };

    /**
     * Everything goes over this network. Without it, Android sends it over mobile data when the church's Wi-Fi has no
     * internet, and the Mac is never found.
     */
    private void use(Network n) {
        over = net.bindProcessToNetwork(n) ? n : null;
    }

    /** The networks HouseLights can be on: Wi-Fi and cable, never mobile data or a VPN. */
    private List<Network> networks() {
        List<Network> all = new ArrayList<>();
        for (Network n : net.getAllNetworks()) {
            NetworkCapabilities can = net.getNetworkCapabilities(n);
            if (can == null || can.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) continue;
            if (can.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || can.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) all.add(n);
        }
        return all;
    }

    @SuppressWarnings("deprecation")
    private int getColor0(int id) {
        return Build.VERSION.SDK_INT >= 23 ? getColor(id) : getResources().getColor(id);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (web != null) web.onResume();
    }

    @Override
    protected void onPause() {
        // Its polling rests while nobody sees it.
        if (web != null) web.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        stopLooking();
        dropWeb();
        net.unregisterNetworkCallback(wifi);
        net.bindProcessToNetwork(null);
        super.onDestroy();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        back();
    }

    /** Back never leaves by accident in the middle of a service. */
    private void back() {
        if (scanner != null) {
            stopScanning();
            return;
        }
        if (web == null) {
            finish();
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle(R.string.back_title)
            .setMessage(R.string.back_note)
            .setPositiveButton(R.string.close, (d, w) -> finish())
            .setNeutralButton(R.string.other, (d, w) -> look(null, false))
            .setNegativeButton(R.string.cancel, null)
            .show();
    }

    // The remote ---------------------------------------------------------------------------------------------------

    @SuppressLint("SetJavaScriptEnabled")
    private void show(String at) {
        stopLooking();
        dropWeb();
        root.removeAllViews();
        address = at;
        failed = false;
        Network on = where.get(at);
        if (on != null && !on.equals(over) && networks().contains(on)) use(on);
        final WebView page = web = new WebView(this);
        page.setBackgroundColor(getColor0(R.color.ground));
        page.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings s = page.getSettings();
        s.setJavaScriptEnabled(true);
        // The page remembers its PIN there, as in a browser.
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setGeolocationEnabled(false);
        s.setSupportMultipleWindows(false);
        // A phone that never updated its built-in browser would show an empty page, and not say why.
        Matcher version = Pattern.compile("Chrome/(\\d+)").matcher(s.getUserAgentString());
        if (version.find() && Integer.parseInt(version.group(1)) < OLDEST) {
            look(getString(R.string.old_browser), false);
            tell(R.string.old_browser);
            return;
        }
        // The page then leaves out its tip about adding it to the home screen.
        s.setUserAgentString(s.getUserAgentString() + " HouseLightsApp/1");
        // Shows the questions the page asks ("Are you sure?"), which Android otherwise answers with no.
        page.setWebChromeClient(new WebChromeClient());
        page.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
                Uri to = request.getUrl();
                if (("http://" + address).equals(to.getScheme() + "://" + to.getEncodedAuthority())) return false;
                // Anything else belongs in the browser, and only when a finger asked for it.
                if (request.hasGesture() && ("http".equals(to.getScheme()) || "https".equals(to.getScheme()))) {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, to));
                    } catch (ActivityNotFoundException ignored) {
                        // No browser: nothing to open it with.
                    }
                }
                return true;
            }

            @Override
            public void onReceivedError(WebView v, WebResourceRequest request, WebResourceError error) {
                // Only when the page itself does not come. Once it is there, it says by itself that the Mac is gone, and goes on when it is back.
                if (v == web && request.isForMainFrame()) lost();
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                if (v == web && !failed && !address.equals(PRACTICE)) kept.edit().putString(ADDRESS, address).apply();
            }

            @Override
            public boolean onRenderProcessGone(WebView v, RenderProcessGoneDetail detail) {
                // Android took its memory back: start the page again rather than close the app.
                if (v == web) show(address);
                return true;
            }
        });
        root.addView(page, new FrameLayout.LayoutParams(-1, -1));
        if (at.equals(PRACTICE)) {
            // An address that nobody can have, so that what it keeps stays apart from the real remote.
            page.loadDataWithBaseURL("http://" + PRACTICE + "/", asset("practice.html"), "text/html", "utf-8", null);
        } else {
            page.loadUrl("http://" + at + "/");
        }
    }

    private String asset(String name) {
        try (InputStream in = getAssets().open(name)) {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] part = new byte[16384];
            for (int n; (n = in.read(part)) > 0; ) all.write(part, 0, n);
            return all.toString("UTF-8");
        } catch (IOException e) {
            throw new IllegalStateException(e); // build.sh puts it there
        }
    }

    /** The Mac is not where it was: off, or it has another address today. Looked for at once. */
    private void lost() {
        if (failed) return;
        failed = true;
        final String before = address;
        root.post(() -> {
            if (!isFinishing() && failed && before.equals(address)) look(getString(R.string.lost), true);
        });
    }

    private void dropWeb() {
        if (web == null) return;
        WebView old = web;
        web = null;
        root.removeView(old);
        old.stopLoading();
        old.destroy();
    }

    // Looking for the Mac ----------------------------------------------------------------------------------------------

    private void stopLooking() {
        round++;
        noWifi = false;
        stopScanning();
        if (search != null) search.interrupt();
        search = null;
    }

    /** {@code why}: said first. {@code open}: the Mac of last time is opened as soon as it answers, or else the only one found. */
    private void look(final String why, final boolean open) {
        stopLooking();
        dropWeb();
        root.removeAllViews();
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setGravity(Gravity.CENTER_HORIZONTAL);
        int edge = dp(24);
        list.setPadding(edge, dp(56), edge, edge);
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(list, new ViewGroup.LayoutParams(-1, -2));
        root.addView(scroll, new FrameLayout.LayoutParams(-1, -1));

        android.widget.ImageView logo = new android.widget.ImageView(this);
        logo.setImageResource(R.drawable.icon_round);
        logo.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View v, Outline line) {
                line.setOval(0, 0, v.getWidth(), v.getHeight());
            }
        });
        logo.setClipToOutline(true);
        logo.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        list.addView(logo, new LinearLayout.LayoutParams(dp(132), dp(132)));
        TextView title = text(getString(R.string.app), 26);
        list.addView(title);
        final TextView says = text((why == null ? "" : why + "\n") + getString(R.string.looking), 16);
        says.setTextColor(Color.rgb(174, 182, 193));
        says.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        list.addView(says);
        final ProgressBar turning = new ProgressBar(this);
        list.addView(turning, below(16));
        final LinearLayout macs = new LinearLayout(this);
        macs.setOrientation(LinearLayout.VERTICAL);
        list.addView(macs, below(8));
        final Button again = button(R.string.again, v -> look(null, false));
        again.setVisibility(View.GONE);
        list.addView(again, below(16));
        if (getPackageManager().hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)) list.addView(button(R.string.scan, v -> scan()), below(8));
        list.addView(button(R.string.type, v -> type()), below(8));
        list.addView(button(R.string.practice, v -> show(PRACTICE)), below(8));
        list.addView(button(R.string.privacy, v -> new AlertDialog.Builder(this).setTitle(R.string.privacy).setMessage(asset("privacy.txt"))
            .setPositiveButton(android.R.string.ok, null).show()), below(24));

        final List<Network> networks = networks();
        if (networks.isEmpty()) {
            turning.setVisibility(View.GONE);
            again.setVisibility(View.VISIBLE);
            says.setText(R.string.no_wifi);
            noWifi = true;
            return;
        }
        final String last = kept.getString(ADDRESS, null);
        final List<String> found = new ArrayList<>();
        final int mine = round;
        final Thread before = looking;
        search = looking = new Thread(() -> {
            try {
                // One search at a time: each one chooses the network that the whole app goes over.
                if (before != null) before.join();
                // Where it was last time comes first, and before the page is loaded: a browser may wait minutes for an
                // address that nobody has any more.
                for (Network n : networks) {
                    if (mine != round) return;
                    use(n);
                    if (last == null || !Finder.isHouseLights(last)) continue;
                    where.put(last, n);
                    if (open) {
                        runOnUiThread(() -> {
                            if (mine == round && !isFinishing()) show(last);
                        });
                        return;
                    }
                    add(mine, found, last, macs, says);
                    break;
                }
                for (Network n : networks) {
                    if (mine != round) return;
                    use(n);
                    Finder.look(neighbours(n), Finder.PORT, at -> {
                        where.put(at, n);
                        add(mine, found, at, macs, says);
                    });
                }
            } catch (InterruptedException e) {
                return;
            }
            runOnUiThread(() -> {
                if (mine != round || isFinishing()) return;
                done(found, open, says, turning, again);
            });
        }, "look");
        search.start();
    }

    private void add(int of, List<String> found, String at, LinearLayout macs, TextView says) {
        runOnUiThread(() -> {
            if (of != round || isFinishing() || found.contains(at)) return;
            found.add(at);
            says.setText(R.string.found);
            Button open = new Button(this);
            open.setAllCaps(false);
            open.setText(at);
            open.setTextSize(18);
            open.setOnClickListener(v -> show(at));
            macs.addView(open, below(8));
        });
    }

    private void done(List<String> found, boolean openOne, TextView says, View turning, View again) {
        turning.setVisibility(View.GONE);
        again.setVisibility(View.VISIBLE);
        if (found.isEmpty()) says.setText(R.string.none);
        // Not from under somebody who is holding the camera to a code: it is on the list.
        else if (openOne && found.size() == 1 && scanner == null) show(found.get(0));
    }

    /** The other addresses on this network. */
    private List<String> neighbours(Network n) {
        Set<String> all = new LinkedHashSet<>();
        LinkProperties link = net.getLinkProperties(n);
        if (link != null) for (LinkAddress a : link.getLinkAddresses()) all.addAll(Finder.neighbours(a.getAddress(), a.getPrefixLength()));
        return new ArrayList<>(all);
    }

    // The QR code that HouseLights shows under Remote: it holds the address, never the PIN ----------------------------------

    private void scan() {
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.CAMERA}, 1);
            return;
        }
        if (scanner != null) return;
        final FrameLayout over = new FrameLayout(this);
        over.setBackgroundColor(Color.BLACK);
        final TextView says = text(getString(R.string.scan_hint), 17);
        says.setBackgroundColor(Color.argb(170, 0, 0, 0));
        says.setPadding(dp(16), dp(14), dp(16), dp(14));
        says.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        scanner = new Scanner(this, read -> {
            String at = Finder.address(read);
            if (at == null) says.setText(R.string.scan_wrong);
            else show(at);
        }, () -> {
            stopScanning();
            tell(R.string.no_camera);
        });
        over.addView(scanner, new FrameLayout.LayoutParams(-1, -1));
        over.addView(says, new FrameLayout.LayoutParams(-1, -2, Gravity.TOP));
        FrameLayout.LayoutParams low = new FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        low.bottomMargin = dp(24);
        over.addView(button(R.string.cancel, v -> stopScanning()), low);
        // Over the search, which goes on below it. No press goes through to what is there.
        over.setClickable(true);
        root.addView(over, new FrameLayout.LayoutParams(-1, -1));
    }

    private void stopScanning() {
        if (scanner == null) return;
        Scanner old = scanner;
        scanner = null;
        old.stop();
        root.removeView((View) old.getParent());
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] asked, int[] answers) {
        super.onRequestPermissionsResult(request, asked, answers);
        // An empty answer is a question that was interrupted.
        if (answers.length == 0 || web != null) return;
        if (answers[0] == PackageManager.PERMISSION_GRANTED) scan();
        else tell(R.string.no_camera);
    }

    private void tell(int words) {
        new AlertDialog.Builder(this).setMessage(words).setPositiveButton(android.R.string.ok, null).show();
    }

    private void type() {
        final EditText field = new EditText(this);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        field.setSingleLine();
        field.setHint("192.168.1.20:7701");
        String last = kept.getString(ADDRESS, null);
        if (last != null) field.setText(last);
        // Typing replaces the old one.
        field.setSelectAllOnFocus(true);
        field.setImeOptions(EditorInfo.IME_ACTION_GO);
        FrameLayout around = new FrameLayout(this);
        around.setPadding(dp(20), 0, dp(20), 0);
        around.addView(field);
        final AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle(R.string.type)
            .setMessage(R.string.type_hint)
            .setView(around)
            .setPositiveButton(R.string.open, null)
            .setNegativeButton(R.string.cancel, null)
            .create();
        dialog.show();
        // Not through the builder, which would close it on a mistyped address too.
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v -> {
            String at = Finder.address(field.getText().toString());
            if (at == null) {
                field.setError(getString(R.string.bad_address));
                return;
            }
            dialog.dismiss();
            show(at);
        });
        field.setOnEditorActionListener((v, action, key) -> {
            if (key == null || key.getAction() == KeyEvent.ACTION_DOWN) dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
            return true;
        });
    }

    // Small things -------------------------------------------------------------------------------------------------------

    private int dp(int n) {
        return Math.round(n * getResources().getDisplayMetrics().density);
    }

    private LinearLayout.LayoutParams below(int gap) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2);
        p.gravity = Gravity.CENTER_HORIZONTAL;
        p.topMargin = dp(gap);
        return p;
    }

    private TextView text(String words, int size) {
        TextView t = new TextView(this);
        t.setText(words);
        t.setTextSize(size);
        t.setTextColor(Color.WHITE);
        t.setGravity(Gravity.CENTER);
        t.setPadding(0, dp(8), 0, 0);
        return t;
    }

    private Button button(int words, View.OnClickListener press) {
        Button b = new Button(this);
        b.setAllCaps(false);
        b.setText(words);
        b.setOnClickListener(press);
        return b;
    }
}
