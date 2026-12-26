package com.theokun.houselights;

import android.content.Context;
import android.graphics.ImageFormat;
import android.hardware.Camera;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.ViewGroup;
import android.view.WindowManager;
import java.io.IOException;
import java.util.List;
import java.util.function.Consumer;

/**
 * What the camera sees, read for a QR code until one is found. The pictures are looked at here and kept nowhere. It uses
 * Android's older camera functions on purpose: they are a tenth of the code, and work on every version so far.
 */
@SuppressWarnings("deprecation")
final class Scanner extends ViewGroup implements SurfaceHolder.Callback {
    private final Consumer<String> found;
    private final Runnable broken;
    private final SurfaceView view;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private HandlerThread thread;
    private Handler reader;
    private Camera camera;
    private Camera.Size size;
    private int turn;

    /** {@code found} hears of every code that is read, {@code broken} when there is no picture, both on the main thread. */
    Scanner(Context context, Consumer<String> found, Runnable broken) {
        super(context);
        this.found = found;
        this.broken = broken;
        view = new SurfaceView(context);
        view.getHolder().addCallback(this);
        addView(view);
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        try {
            int which = 0;
            Camera.CameraInfo info = new Camera.CameraInfo();
            for (int i = 0; i < Camera.getNumberOfCameras(); i++) {
                Camera.getCameraInfo(i, info);
                if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) {
                    which = i;
                    break;
                }
            }
            Camera.getCameraInfo(which, info);
            camera = Camera.open(which);
            Camera.Parameters p = camera.getParameters();
            // Enough to read a code from the screen of a Mac, and quick on an old phone.
            size = p.getPreviewSize();
            for (Camera.Size s : p.getSupportedPreviewSizes()) {
                if (Math.abs(s.width * s.height - 1280 * 720) < Math.abs(size.width * size.height - 1280 * 720)) size = s;
            }
            p.setPreviewSize(size.width, size.height);
            p.setPreviewFormat(ImageFormat.NV21);
            List<String> focus = p.getSupportedFocusModes();
            if (focus.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) p.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
            else if (focus.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_VIDEO)) p.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_VIDEO);
            camera.setParameters(p);
            int at = ((WindowManager) getContext().getSystemService(Context.WINDOW_SERVICE)).getDefaultDisplay().getRotation();
            int degrees = at == Surface.ROTATION_90 ? 90 : at == Surface.ROTATION_180 ? 180 : at == Surface.ROTATION_270 ? 270 : 0;
            boolean front = info.facing == Camera.CameraInfo.CAMERA_FACING_FRONT;
            turn = front ? (720 - info.orientation - degrees) % 360 : (info.orientation - degrees + 360) % 360;
            camera.setDisplayOrientation(turn);
            camera.setPreviewDisplay(holder);
            thread = new HandlerThread("scan");
            thread.start();
            reader = new Handler(thread.getLooper());
            camera.startPreview();
            next();
            requestLayout();
        } catch (IOException | RuntimeException e) {
            // Another app holds it, or it is switched off for the whole phone.
            stop();
            ui.post(broken);
        }
    }

    /** One picture at a time: the next is asked for when this one has been read. */
    private void next() {
        if (camera == null) return;
        final int w = size.width, h = size.height;
        camera.setOneShotPreviewCallback((data, c) -> {
            if (reader == null) return;
            reader.post(() -> {
                String text = Code.read(data, w, h);
                ui.postDelayed(() -> {
                    if (camera == null) return;
                    if (text != null) found.accept(text);
                    next();
                }, text == null ? 0 : 300);
            });
        });
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        stop();
    }

    void stop() {
        if (camera != null) {
            camera.setOneShotPreviewCallback(null);
            camera.stopPreview();
            camera.release();
        }
        camera = null;
        reader = null;
        if (thread != null) thread.quitSafely();
        thread = null;
    }

    /** Fills the space without stretching the picture: what does not fit is cut off at the sides. */
    @Override
    protected void onLayout(boolean changed, int l, int t, int r, int b) {
        int w = r - l, h = b - t, pw = w, ph = h;
        if (size != null) {
            boolean upright = turn % 180 != 0;
            float shape = upright ? (float) size.height / size.width : (float) size.width / size.height;
            if (w > h * shape) ph = Math.round(w / shape);
            else pw = Math.round(h * shape);
        }
        view.layout((w - pw) / 2, (h - ph) / 2, (w + pw) / 2, (h + ph) / 2);
    }
}
