package it.cedro.android;

import android.content.Context;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Size;
import android.view.Surface;

import java.io.FileOutputStream;
import java.nio.ByteBuffer;
import java.util.Arrays;

/**
 * La fotocamera di «Foto per il quaderno» (Cedro 4 Labs). Tutto il resto è Rust: questa classe apre la
 * fotocamera posteriore con Camera2, passa a Rust fotogrammi piccoli già dritti in RGBA (fotogramma()) e
 * scrive lo scatto in JPEG dove dice Rust (scatta()). Nessuna libreria in più.
 */
final class Fotocamera {
    /** Il lato lungo dei fotogrammi per il mirino: bastano per lo schermo e costano poco. */
    private static final int MIRINO = 640;

    private final Context ctx;
    private HandlerThread filo;
    private Handler gestore;
    private CameraDevice camera;
    private CameraCaptureSession sessione;
    private ImageReader anteprima;
    private ImageReader foto;
    private CaptureRequest.Builder ripetuta;
    private int orientamento = 90;
    private boolean torcia;
    private boolean haFlash;

    private byte[] ultimo;
    private boolean nuovo;
    private boolean vuole = true;
    private String errore;
    private String percorso;
    private String esito;

    Fotocamera(Context ctx) { this.ctx = ctx; }

    synchronized boolean aperta() { return camera != null; }

    synchronized void avvia() {
        if (filo != null) return;
        errore = null;
        filo = new HandlerThread("cedro-fotocamera");
        filo.start();
        gestore = new Handler(filo.getLooper());
        gestore.post(new Runnable() { @Override public void run() { apri(); } });
    }

    private void apri() {
        try {
            CameraManager cm = (CameraManager) ctx.getSystemService(Context.CAMERA_SERVICE);
            String scelta = null;
            for (String id : cm.getCameraIdList()) {
                Integer verso = cm.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING);
                if (verso != null && verso == CameraCharacteristics.LENS_FACING_BACK) { scelta = id; break; }
                if (scelta == null) scelta = id;
            }
            if (scelta == null) { sbaglio("Questo telefono non ha una fotocamera"); return; }
            CameraCharacteristics c = cm.getCameraCharacteristics(scelta);
            Integer o = c.get(CameraCharacteristics.SENSOR_ORIENTATION);
            orientamento = o == null ? 90 : o;
            Boolean f = c.get(CameraCharacteristics.FLASH_INFO_AVAILABLE);
            haFlash = f != null && f;
            StreamConfigurationMap mappa = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
            if (mappa == null) { sbaglio("La fotocamera non dice che misure fa"); return; }
            Size grande = piuGrande(mappa.getOutputSizes(ImageFormat.JPEG));
            Size piccola = vicina(mappa.getOutputSizes(ImageFormat.YUV_420_888), grande, 1280);
            if (grande == null || piccola == null) { sbaglio("La fotocamera non dice che misure fa"); return; }
            anteprima = ImageReader.newInstance(piccola.getWidth(), piccola.getHeight(), ImageFormat.YUV_420_888, 2);
            anteprima.setOnImageAvailableListener(new ImageReader.OnImageAvailableListener() {
                @Override public void onImageAvailable(ImageReader r) { fotogrammaArrivato(r); }
            }, gestore);
            foto = ImageReader.newInstance(grande.getWidth(), grande.getHeight(), ImageFormat.JPEG, 1);
            foto.setOnImageAvailableListener(new ImageReader.OnImageAvailableListener() {
                @Override public void onImageAvailable(ImageReader r) { scattoArrivato(r); }
            }, gestore);
            cm.openCamera(scelta, new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice d) {
                    synchronized (Fotocamera.this) {
                        // Fermata mentre si apriva: si richiude subito.
                        if (filo == null) { d.close(); return; }
                        camera = d;
                    }
                    sessione(d);
                }
                @Override public void onDisconnected(CameraDevice d) { d.close(); synchronized (Fotocamera.this) { camera = null; } }
                @Override public void onError(CameraDevice d, int e) {
                    d.close();
                    synchronized (Fotocamera.this) { camera = null; }
                    sbaglio(e == ERROR_CAMERA_IN_USE || e == ERROR_MAX_CAMERAS_IN_USE ? "La fotocamera è usata da un'altra app" : "La fotocamera non si apre (errore " + e + ")");
                }
            }, gestore);
        } catch (SecurityException e) {
            sbaglio("Serve il permesso della fotocamera");
        } catch (CameraAccessException e) {
            sbaglio("La fotocamera non si apre: " + e.getMessage());
        } catch (RuntimeException e) {
            sbaglio("La fotocamera non si apre: " + e);
        }
    }

    private void sessione(final CameraDevice d) {
        try {
            final Surface sa = anteprima.getSurface();
            final Surface sf = foto.getSurface();
            d.createCaptureSession(Arrays.asList(sa, sf), new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession s) {
                    synchronized (Fotocamera.this) { sessione = s; }
                    try {
                        ripetuta = d.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                        ripetuta.addTarget(sa);
                        ripetuta.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                        ripetuta.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON);
                        luce();
                    } catch (CameraAccessException | IllegalStateException e) {
                        sbaglio("La fotocamera non parte: " + e.getMessage());
                    }
                }
                @Override public void onConfigureFailed(CameraCaptureSession s) { sbaglio("La fotocamera non parte"); }
            }, gestore);
        } catch (CameraAccessException | IllegalStateException e) {
            sbaglio("La fotocamera non parte: " + e.getMessage());
        }
    }

    /** Rimette la richiesta del mirino con la torcia accesa o spenta. */
    private void luce() throws CameraAccessException {
        CameraCaptureSession s;
        synchronized (this) { s = sessione; }
        if (s == null || ripetuta == null) return;
        ripetuta.set(CaptureRequest.FLASH_MODE, torcia && haFlash ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
        s.setRepeatingRequest(ripetuta.build(), null, gestore);
    }

    synchronized void torcia(final boolean accesa) {
        if (torcia == accesa) return;
        torcia = accesa;
        if (gestore != null) gestore.post(new Runnable() { @Override public void run() {
            try { luce(); } catch (CameraAccessException | IllegalStateException e) { /* la sessione si sta chiudendo */ }
        } });
    }

    synchronized boolean flash() { return haFlash; }

    /** Uno scatto in JPEG alla misura più grande, scritto in `dove`. Rust legge l'esito con esitoScatto(). */
    synchronized void scatta(String dove) {
        if (sessione == null || camera == null) { esito = "La fotocamera non è pronta"; return; }
        percorso = dove;
        esito = null;
        final CameraCaptureSession s = sessione;
        final CameraDevice d = camera;
        gestore.post(new Runnable() { @Override public void run() {
            try {
                CaptureRequest.Builder b = d.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE);
                b.addTarget(foto.getSurface());
                b.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                b.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON);
                b.set(CaptureRequest.FLASH_MODE, torcia && haFlash ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
                // Il telefono si tiene dritto: l'orientamento va nell'EXIF e Rust raddrizza la foto.
                b.set(CaptureRequest.JPEG_ORIENTATION, orientamento);
                b.set(CaptureRequest.JPEG_QUALITY, (byte) 95);
                s.capture(b.build(), null, gestore);
            } catch (CameraAccessException | IllegalStateException e) {
                synchronized (Fotocamera.this) { esito = "Lo scatto non è riuscito: " + e.getMessage(); }
            }
        } });
    }

    private void scattoArrivato(ImageReader r) {
        Image img = r.acquireLatestImage();
        if (img == null) return;
        String dove;
        synchronized (this) { dove = percorso; }
        String e = "";
        try {
            ByteBuffer b = img.getPlanes()[0].getBuffer();
            byte[] dati = new byte[b.remaining()];
            b.get(dati);
            if (dove == null) {
                e = "Lo scatto non sa dove andare";
            } else {
                FileOutputStream out = new FileOutputStream(dove);
                try { out.write(dati); out.getFD().sync(); } finally { out.close(); }
            }
        } catch (Exception x) {
            e = "La foto non si salva: " + x.getMessage();
        } finally {
            img.close();
        }
        synchronized (this) { esito = e; percorso = null; }
    }

    /** null = ancora niente; "" = lo scatto è nel file; altro = l'errore. Si legge una volta sola. */
    synchronized String esitoScatto() {
        String e = esito;
        esito = null;
        return e;
    }

    synchronized String errore() { return errore; }

    private synchronized void sbaglio(String e) { errore = e; }

    /** Il fotogramma nuovo: 8 byte di misure (larghezza, altezza) e poi RGBA già dritto; null se non è cambiato. */
    synchronized byte[] fotogramma() {
        vuole = true;
        if (!nuovo) return null;
        nuovo = false;
        return ultimo;
    }

    private void fotogrammaArrivato(ImageReader r) {
        Image img = r.acquireLatestImage();
        if (img == null) return;
        try {
            synchronized (this) { if (!vuole) return; }
            byte[] rgba = converti(img);
            synchronized (this) { ultimo = rgba; nuovo = true; vuole = false; }
        } finally {
            img.close();
        }
    }

    /** YUV 4:2:0 → RGBA rimpicciolito e girato dritto (l'orientamento del sensore, in senso orario). */
    private byte[] converti(Image img) {
        int w = img.getWidth(), h = img.getHeight();
        int passo = Math.max(1, Math.max(w, h) / MIRINO);
        int sw = w / passo, sh = h / passo;
        boolean dritto = orientamento == 90 || orientamento == 270;
        int ow = dritto ? sh : sw, oh = dritto ? sw : sh;
        Image.Plane[] p = img.getPlanes();
        ByteBuffer by = p[0].getBuffer(), bu = p[1].getBuffer(), bv = p[2].getBuffer();
        int ry = p[0].getRowStride(), py = p[0].getPixelStride();
        int ru = p[1].getRowStride(), pu = p[1].getPixelStride();
        int rv = p[2].getRowStride(), pv = p[2].getPixelStride();
        byte[] out = new byte[8 + ow * oh * 4];
        scriviInt(out, 0, ow);
        scriviInt(out, 4, oh);
        for (int v = 0; v < oh; v++) {
            for (int u = 0; u < ow; u++) {
                int sx, sy;
                switch (orientamento) {
                    case 90: sx = v; sy = sh - 1 - u; break;
                    case 180: sx = sw - 1 - u; sy = sh - 1 - v; break;
                    case 270: sx = sw - 1 - v; sy = u; break;
                    default: sx = u; sy = v;
                }
                int x = sx * passo, y = sy * passo;
                int yy = (by.get(y * ry + x * py) & 0xff) - 16;
                int cu = (bu.get((y / 2) * ru + (x / 2) * pu) & 0xff) - 128;
                int cv = (bv.get((y / 2) * rv + (x / 2) * pv) & 0xff) - 128;
                int c = 1192 * Math.max(yy, 0);
                int rr = (c + 1634 * cv) >> 10;
                int gg = (c - 833 * cv - 400 * cu) >> 10;
                int bb = (c + 2066 * cu) >> 10;
                int o = 8 + (v * ow + u) * 4;
                out[o] = (byte) Math.min(255, Math.max(0, rr));
                out[o + 1] = (byte) Math.min(255, Math.max(0, gg));
                out[o + 2] = (byte) Math.min(255, Math.max(0, bb));
                out[o + 3] = (byte) 255;
            }
        }
        return out;
    }

    private static void scriviInt(byte[] b, int i, int v) {
        b[i] = (byte) (v >>> 24);
        b[i + 1] = (byte) (v >>> 16);
        b[i + 2] = (byte) (v >>> 8);
        b[i + 3] = (byte) v;
    }

    private static Size piuGrande(Size[] tutte) {
        Size m = null;
        if (tutte == null) return null;
        for (Size s : tutte) if (m == null || (long) s.getWidth() * s.getHeight() > (long) m.getWidth() * m.getHeight()) m = s;
        return m;
    }

    /** La misura del mirino con le stesse proporzioni dello scatto e il lato lungo vicino a `lato`. */
    private static Size vicina(Size[] tutte, Size come, int lato) {
        if (tutte == null || come == null) return null;
        double r = (double) come.getWidth() / come.getHeight();
        Size m = null;
        double meglio = Double.MAX_VALUE;
        for (Size s : tutte) {
            double rs = (double) s.getWidth() / s.getHeight();
            double d = Math.abs(rs - r) * 4000 + Math.abs(Math.max(s.getWidth(), s.getHeight()) - lato);
            if (d < meglio) { meglio = d; m = s; }
        }
        return m;
    }

    synchronized void ferma() {
        final HandlerThread f = filo;
        if (f == null) return;
        final CameraCaptureSession s = sessione;
        final CameraDevice d = camera;
        final ImageReader a = anteprima, fo = foto;
        sessione = null;
        camera = null;
        anteprima = null;
        foto = null;
        filo = null;
        torcia = false;
        ultimo = null;
        nuovo = false;
        vuole = true;
        gestore.post(new Runnable() { @Override public void run() {
            try { if (s != null) s.close(); } catch (RuntimeException e) { /* già chiusa */ }
            if (d != null) d.close();
            if (a != null) a.close();
            if (fo != null) fo.close();
            f.quitSafely();
        } });
        gestore = null;
    }
}
