package com.mohov.android;

import android.app.Activity;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.webkit.JavascriptInterface;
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
import android.widget.Space;
import android.widget.TextView;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/**
 * MoHov para Android: un cliente ligero que se conecta por Wi-Fi al servidor
 * local del PC (por defecto en el puerto 17876) y muestra la biblioteca en un WebView.
 */
public class MainActivity extends Activity {
    private static final int BG = Color.parseColor("#0e0b10");
    private static final int PANEL = Color.parseColor("#1a141b");
    private static final int PANEL_SOFT = Color.parseColor("#251c27");
    private static final int ACCENT = Color.parseColor("#b22b33");
    private static final int ACCENT_SOFT = Color.parseColor("#e05058");
    private static final int TEXT = Color.parseColor("#f4eef1");
    private static final int MUTED = Color.parseColor("#b59aa6");
    private static final int SUBTLE = Color.parseColor("#8a6f7b");
    private static final int ERROR = Color.parseColor("#ff9c94");
    private static final int DEFAULT_PORT = 17876;
    private static final String PREFS = "mohov";
    private static final String KEY_SERVER = "server_url";

    private FrameLayout root;
    private LinearLayout contentLayout;
    private LinearLayout topBar;
    private WebView webView;
    private ScrollView setupView;
    private LinearLayout loadingView;
    private EditText serverInput;
    private TextView setupError;
    private String currentUrl;
    private String lastTried;
    private boolean playerMode = false;
    private float appBrightness = -1f;

    /**
     * Puente JavaScript → Android para el reproductor: orientación horizontal automática,
     * pantalla completa inmersiva, brillo de la ventana y volumen multimedia del sistema.
     * Los métodos se invocan desde el hilo de JavaScript del WebView; lo que toca la
     * interfaz se ejecuta en el hilo principal con runOnUiThread.
     */
    public class NativeBridge {
        @JavascriptInterface
        public boolean isAndroidApp() {
            return true;
        }

        @JavascriptInterface
        public void setPlayerMode(final boolean active) {
            runOnUiThread(() -> applyPlayerMode(active));
        }

        @JavascriptInterface
        public void setOrientation(final String mode) {
            runOnUiThread(() -> applyOrientation(mode));
        }

        @JavascriptInterface
        public void setBrightness(final float value) {
            runOnUiThread(() -> applyBrightness(value));
        }

        @JavascriptInterface
        public float getBrightness() {
            if (appBrightness >= 0f) return appBrightness;
            try {
                int sys = android.provider.Settings.System.getInt(
                        getContentResolver(),
                        android.provider.Settings.System.SCREEN_BRIGHTNESS,
                        128);
                return Math.max(0.01f, Math.min(1f, sys / 255f));
            } catch (Exception e) {
                return 0.5f;
            }
        }

        @JavascriptInterface
        public void setVolume(final float value) {
            AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am == null) return;
            try {
                int max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
                int index = Math.round(Math.max(0f, Math.min(1f, value)) * max);
                am.setStreamVolume(AudioManager.STREAM_MUSIC, index, 0);
            } catch (Exception e) {
                // Algunos fabricantes restringen el volumen multimedia en segundo plano.
            }
        }

        @JavascriptInterface
        public float getVolume() {
            AudioManager am = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
            if (am == null) return 0f;
            try {
                int max = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
                if (max <= 0) return 0f;
                return Math.max(0f, Math.min(1f, am.getStreamVolume(AudioManager.STREAM_MUSIC) / (float) max));
            } catch (Exception e) {
                return 0f;
            }
        }

        @JavascriptInterface
        public void keepScreenOn(final boolean on) {
            runOnUiThread(() -> {
                if (on) {
                    getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                } else {
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                }
            });
        }
    }

    private void applyOrientation(String mode) {
        int requested = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT;
        if ("landscape".equals(mode)) {
            requested = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE;
        } else if ("sensor".equals(mode)) {
            requested = ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR;
        } else if ("auto".equals(mode)) {
            requested = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED;
        }
        try {
            setRequestedOrientation(requested);
        } catch (Exception e) {
            // Algunos dispositivos ignoran el bloqueo de orientación.
        }
    }

    /** Activa o desactiva el modo reproductor: horizontal, inmersivo y sin barra superior. */
    private void applyPlayerMode(boolean active) {
        playerMode = active;
        if (active) {
            applyOrientation("landscape");
            if (topBar != null) topBar.setVisibility(View.GONE);
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            applyImmersive(true);
        } else {
            applyOrientation("portrait");
            if (topBar != null && (setupView == null || setupView.getVisibility() != View.VISIBLE)) {
                topBar.setVisibility(View.VISIBLE);
            }
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            applyImmersive(false);
            applyBrightness(-1f);
        }
    }

    @SuppressWarnings("deprecation")
    private void applyImmersive(boolean immersive) {
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowInsetsController controller = window.getInsetsController();
            if (controller != null) {
                if (immersive) {
                    controller.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                    controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                } else {
                    controller.show(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                }
            }
        } else {
            View decor = window.getDecorView();
            int flags = decor.getSystemUiVisibility();
            if (immersive) {
                flags |= View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN;
            } else {
                flags &= ~(View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
            }
            decor.setSystemUiVisibility(flags);
        }
    }

    /** Brillo solo para la ventana de MoHov; un valor negativo restaura el brillo del sistema. */
    private void applyBrightness(float value) {
        WindowManager.LayoutParams lp = getWindow().getAttributes();
        if (value < 0f) {
            lp.screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE;
            appBrightness = -1f;
        } else {
            float clamped = Math.max(0.01f, Math.min(1f, value));
            lp.screenBrightness = clamped;
            appBrightness = clamped;
        }
        getWindow().setAttributes(lp);
    }

    private int dp(float value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private GradientDrawable rounded(int color, float radiusDp) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(dp(radiusDp));
        return g;
    }

    private GradientDrawable roundedStroke(int fill, int strokeColor, float radiusDp) {
        GradientDrawable g = rounded(fill, radiusDp);
        g.setStroke(dp(1), strokeColor);
        return g;
    }

    private TextView textView(String text, float sp, int color, boolean bold) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextSize(sp);
        tv.setTextColor(color);
        tv.setTypeface(Typeface.create("sans-serif", bold ? Typeface.BOLD : Typeface.NORMAL));
        tv.setLineSpacing(dp(2), 1f);
        return tv;
    }

    private LinearLayout.LayoutParams lp(int w, int h) {
        return new LinearLayout.LayoutParams(w, h);
    }

    private LinearLayout.LayoutParams matchWidth(int h) {
        return new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, h);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Window w = getWindow();
        w.setStatusBarColor(BG);
        w.setNavigationBarColor(BG);
        buildUi();
        String saved = getSharedPreferences(PREFS, MODE_PRIVATE).getString(KEY_SERVER, "");
        if (saved != null && !saved.isEmpty()) {
            serverInput.setText(saved);
            connectTo(saved);
        } else {
            showSetup(null);
        }
    }

    private void buildUi() {
        root = new FrameLayout(this);
        root.setBackgroundColor(BG);

        contentLayout = new LinearLayout(this);
        contentLayout.setOrientation(LinearLayout.VERTICAL);
        contentLayout.setBackgroundColor(BG);

        // Barra superior nativa con opción de cambiar de servidor.
        topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setBackgroundColor(BG);
        topBar.setPadding(dp(16), dp(12), dp(10), dp(8));
        TextView brand = textView("MoHov", 18, TEXT, true);
        brand.setLetterSpacing(-0.02f);
        topBar.addView(brand);
        TextView tag = textView("  Wi-Fi local", 11, SUBTLE, true);
        topBar.addView(tag);
        View spacer = new View(this);
        topBar.addView(spacer, new LinearLayout.LayoutParams(0, 1, 1f));
        Button change = new Button(this);
        change.setText("Cambiar servidor");
        change.setAllCaps(false);
        change.setTextSize(12);
        change.setTextColor(Color.parseColor("#ffb0a8"));
        change.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        change.setBackground(rounded(PANEL_SOFT, 999));
        change.setPadding(dp(14), 0, dp(14), 0);
        change.setMinHeight(0);
        change.setMinimumHeight(0);
        change.setMinWidth(0);
        change.setMinimumWidth(0);
        LinearLayout.LayoutParams changeLp = lp(ViewGroup.LayoutParams.WRAP_CONTENT, dp(36));
        topBar.addView(change, changeLp);
        change.setOnClickListener(v -> showSetup(null));
        contentLayout.addView(topBar, matchWidth(ViewGroup.LayoutParams.WRAP_CONTENT));

        webView = new WebView(this);
        webView.setBackgroundColor(BG);
        WebSettings s = webView.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setMixedContentMode(WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE);
        s.setUserAgentString(s.getUserAgentString() + " MoHovAndroid/1.2");
        webView.addJavascriptInterface(new NativeBridge(), "MoHovNative");
        webView.setWebChromeClient(new WebChromeClient());
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                hideLoading();
                view.setVisibility(View.VISIBLE);
            }

            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
                if (request != null && request.isForMainFrame()) {
                    showSetup("No se pudo abrir la biblioteca en " + currentUrl + ". Comprueba que el PC y el teléfono sigan en la misma Wi-Fi y que el servidor local esté activo en MoHov.");
                }
            }
        });
        contentLayout.addView(webView, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        root.addView(contentLayout, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        buildSetupView();
        buildLoadingView();

        setContentView(root);
    }

    private void buildSetupView() {
        setupView = new ScrollView(this);
        setupView.setBackgroundColor(BG);
        setupView.setFillViewport(true);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(24), dp(34), dp(24), dp(32));

        TextView icon = textView("▶", 30, Color.WHITE, true);
        icon.setGravity(Gravity.CENTER);
        icon.setBackground(rounded(ACCENT, 18));
        box.addView(icon, lp(dp(64), dp(64)));

        Space gap = new Space(this);
        box.addView(gap, lp(1, dp(18)));

        TextView title = textView("MoHov", 36, TEXT, true);
        title.setLetterSpacing(-0.03f);
        box.addView(title);

        TextView sub = textView("Tu biblioteca, en tu Android por Wi-Fi", 16, Color.parseColor("#ffb0a8"), true);
        LinearLayout.LayoutParams subLp = lp(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        subLp.topMargin = dp(4);
        box.addView(sub, subLp);

        TextView desc = textView("Conéctate al mismo Wi-Fi que tu PC, abre MoHov en el ordenador, activa «Servidor local» en Configuración → Sistema y escribe aquí la dirección que aparece.", 14, MUTED, false);
        LinearLayout.LayoutParams descLp = lp(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        descLp.topMargin = dp(14);
        box.addView(desc, descLp);

        TextView label = textView("Dirección del servidor", 12, MUTED, true);
        LinearLayout.LayoutParams labelLp = lp(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        labelLp.topMargin = dp(26);
        box.addView(label, labelLp);

        serverInput = new EditText(this);
        serverInput.setHint("192.168.1.20:17876");
        serverInput.setHintTextColor(SUBTLE);
        serverInput.setTextColor(TEXT);
        serverInput.setTextSize(17);
        serverInput.setSingleLine(true);
        serverInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        serverInput.setImeOptions(EditorInfo.IME_ACTION_DONE);
        serverInput.setBackground(roundedStroke(PANEL, Color.parseColor("#26ffffff"), 16));
        serverInput.setPadding(dp(16), dp(14), dp(16), dp(14));
        LinearLayout.LayoutParams inputLp = lp(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        inputLp.topMargin = dp(8);
        box.addView(serverInput, inputLp);
        serverInput.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId == EditorInfo.IME_ACTION_DONE) {
                connectTo(serverInput.getText().toString());
                return true;
            }
            return false;
        });

        setupError = textView("", 13, ERROR, false);
        LinearLayout.LayoutParams errLp = lp(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        errLp.topMargin = dp(10);
        box.addView(setupError, errLp);

        Button connect = new Button(this);
        connect.setText("Conectar");
        connect.setAllCaps(false);
        connect.setTextSize(16);
        connect.setTextColor(Color.WHITE);
        connect.setTypeface(Typeface.create("sans-serif-medium", Typeface.BOLD));
        connect.setBackground(rounded(ACCENT, 999));
        connect.setMinHeight(0);
        connect.setMinimumHeight(0);
        LinearLayout.LayoutParams connectLp = lp(ViewGroup.LayoutParams.MATCH_PARENT, dp(54));
        connectLp.topMargin = dp(12);
        box.addView(connect, connectLp);
        connect.setOnClickListener(v -> connectTo(serverInput.getText().toString()));

        LinearLayout help = new LinearLayout(this);
        help.setOrientation(LinearLayout.VERTICAL);
        help.setBackground(rounded(PANEL, 20));
        help.setPadding(dp(18), dp(16), dp(18), dp(16));
        LinearLayout.LayoutParams helpLp = lp(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        helpLp.topMargin = dp(26);
        box.addView(help, helpLp);
        help.addView(textView("¿Cómo conecto?", 14, TEXT, true));
        TextView steps = textView("1. En el PC, abre MoHov y ve a Configuración → Sistema.\n2. Activa «Servidor local». La app mostrará una dirección como http://192.168.1.20:17876.\n3. Escribe esa dirección arriba (sin importar mayúsculas ni la barra final) y pulsa Conectar.\n\nLa app recuerda el servidor. Las películas y series se reproducen directamente desde tu PC por el Wi-Fi de casa, sin pasar por internet.", 13, MUTED, false);
        LinearLayout.LayoutParams stepsLp = lp(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        stepsLp.topMargin = dp(8);
        help.addView(steps, stepsLp);

        Space bottom = new Space(this);
        box.addView(bottom, lp(1, dp(24)));

        setupView.addView(box);
        root.addView(setupView, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        setupView.setVisibility(View.GONE);
    }

    private void buildLoadingView() {
        loadingView = new LinearLayout(this);
        loadingView.setOrientation(LinearLayout.VERTICAL);
        loadingView.setGravity(Gravity.CENTER);
        loadingView.setBackgroundColor(BG);
        ProgressBar bar = new ProgressBar(this);
        loadingView.addView(bar, lp(dp(42), dp(42)));
        TextView label = textView("Conectando con tu PC…", 14, MUTED, true);
        LinearLayout.LayoutParams labelLp = lp(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        labelLp.topMargin = dp(16);
        loadingView.addView(label, labelLp);
        root.addView(loadingView, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        loadingView.setVisibility(View.GONE);
    }

    private void hideLoading() {
        if (loadingView != null) loadingView.setVisibility(View.GONE);
    }

    private void showSetup(String error) {
        hideLoading();
        if (playerMode) applyPlayerMode(false);
        if (webView != null) webView.setVisibility(View.GONE);
        if (topBar != null) topBar.setVisibility(View.GONE);
        if (setupView != null) setupView.setVisibility(View.VISIBLE);
        if (setupError != null) setupError.setText(error == null ? "" : error);
        if (serverInput != null) {
            if (currentUrl != null && (serverInput.getText() == null || serverInput.getText().toString().trim().isEmpty())) {
                serverInput.setText(currentUrl.replace("http://", ""));
            }
            serverInput.requestFocus();
        }
    }

    private String normalizeServer(String raw) {
        String s = raw == null ? "" : raw.trim();
        if (s.isEmpty()) return "";
        s = s.replace(" ", "");
        if (!s.startsWith("http://") && !s.startsWith("https://")) s = "http://" + s;
        while (s.endsWith("/")) s = s.substring(0, s.length() - 1);
        Uri uri = Uri.parse(s);
        String host = uri.getHost();
        if (host == null || host.isEmpty()) return "";
        String scheme = uri.getScheme() == null ? "http" : uri.getScheme();
        int port = uri.getPort() == -1 ? DEFAULT_PORT : uri.getPort();
        return scheme + "://" + host + ":" + port;
    }

    private void connectTo(String raw) {
        final String normalized = normalizeServer(raw);
        if (normalized.isEmpty()) {
            showSetup("Escribe una dirección válida, por ejemplo 192.168.1.20:17876.");
            return;
        }
        lastTried = normalized;
        setupView.setVisibility(View.GONE);
        topBar.setVisibility(View.VISIBLE);
        webView.setVisibility(View.INVISIBLE);
        loadingView.setVisibility(View.VISIBLE);

        new Thread(() -> {
            final boolean ok = ping(normalized);
            runOnUiThread(() -> {
                if (isFinishing() || isDestroyed()) return;
                if (!ok) {
                    showSetup("No se encontró MoHov en " + normalized + ". Comprueba que estés en la misma Wi-Fi, que el servidor local esté activo y que la dirección sea correcta.");
                    return;
                }
                currentUrl = normalized;
                SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
                prefs.edit().putString(KEY_SERVER, normalized).apply();
                serverInput.setText(normalized.replace("http://", ""));
                topBar.setVisibility(View.VISIBLE);
                webView.setVisibility(View.VISIBLE);
                webView.loadUrl(normalized);
            });
        }, "mohov-connect").start();
    }

    private boolean ping(String base) {
        HttpURLConnection conn = null;
        try {
            URL url = new URL(base + "/api/ping");
            conn = (HttpURLConnection) url.openConnection();
            conn.setConnectTimeout(4500);
            conn.setReadTimeout(4500);
            conn.setRequestMethod("GET");
            conn.setRequestProperty("Accept", "application/json");
            int code = conn.getResponseCode();
            if (code != 200) return false;
            try (BufferedReader br = new BufferedReader(new InputStreamReader(conn.getInputStream(), StandardCharsets.UTF_8))) {
                String line = br.readLine();
                return line != null && line.contains("MoHov");
            }
        } catch (Exception e) {
            return false;
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    @Override
    public void onBackPressed() {
        if (setupView != null && setupView.getVisibility() == View.VISIBLE) {
            if (currentUrl != null) {
                showWebAgain();
            } else {
                super.onBackPressed();
            }
            return;
        }
        if (webView != null && setupView != null && setupView.getVisibility() != View.VISIBLE && loadingView.getVisibility() == View.GONE) {
            // Primero pedimos a la web móvil que cierre el reproductor o la ficha si están abiertos.
            webView.evaluateJavascript(
                "(function(){try{return (window.__mohovHandleBack && window.__mohovHandleBack()) ? '1' : '0';}catch(e){return '0';}})()",
                value -> {
                    if ("\"1\"".equals(value)) return;
                    if (webView != null && webView.canGoBack()) {
                        webView.goBack();
                    } else if (webView != null) {
                        finish();
                    }
                }
            );
            return;
        }
        super.onBackPressed();
    }

    private void showWebAgain() {
        hideLoading();
        setupView.setVisibility(View.GONE);
        topBar.setVisibility(View.VISIBLE);
        if (webView != null) {
            webView.setVisibility(View.VISIBLE);
            if (currentUrl != null) webView.loadUrl(currentUrl);
        }
    }

    @Override
    protected void onPause() {
        if (webView != null) {
            webView.evaluateJavascript("(function(){var v=document.getElementById('video'); if(v && !v.paused){ v.pause(); } })();", null);
            webView.onPause();
        }
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (webView != null) webView.onResume();
        if (playerMode) applyImmersive(true);
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            if (webView.getParent() instanceof ViewGroup) ((ViewGroup) webView.getParent()).removeView(webView);
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }
}
