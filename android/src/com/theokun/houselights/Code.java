package com.theokun.houselights;

import com.google.zxing.Binarizer;
import com.google.zxing.BinaryBitmap;
import com.google.zxing.DecodeHintType;
import com.google.zxing.LuminanceSource;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.GlobalHistogramBinarizer;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.Collections;
import java.util.Map;

/** Reads a QR code in a picture. No Android in here, so that it can be tried on a computer. */
final class Code {
    private static final Map<DecodeHintType, Object> HARD = Collections.singletonMap(DecodeHintType.TRY_HARDER, Boolean.TRUE);

    private Code() {}

    /** {@code data} begins with one byte of brightness for each point, row by row, as a camera gives it. Null: no code in it. */
    static String read(byte[] data, int width, int height) {
        // As it is for a small code; at a half and a quarter for a large one, whose grain is then gone.
        for (int part = 1; part <= 4; part *= 2) {
            LuminanceSource picture = part == 1 ? new PlanarYUVLuminanceSource(data, width, height, 0, 0, width, height, false) : smaller(data, width, height, part);
            String text = read(new HybridBinarizer(picture));
            if (text == null) text = read(new GlobalHistogramBinarizer(picture));
            if (text != null) return text;
        }
        return null;
    }

    private static String read(Binarizer how) {
        try {
            return new QRCodeReader().decode(new BinaryBitmap(how), HARD).getText();
        } catch (ReaderException | RuntimeException e) {
            return null;
        }
    }

    private static LuminanceSource smaller(byte[] data, int width, int height, int part) {
        int w = width / part, h = height / part;
        byte[] out = new byte[w * h];
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
            int sum = 0;
            for (int j = 0; j < part; j++) for (int i = 0; i < part; i++) sum += data[(y * part + j) * width + x * part + i] & 255;
            out[y * w + x] = (byte) (sum / (part * part));
        }
        return new PlanarYUVLuminanceSource(out, w, h, 0, 0, w, h, false);
    }
}
