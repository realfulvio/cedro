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

    /** Quello che ha un giro della fotocamera (da avvia() a ferma()): il suo filo e i suoi lettori di immagini. */
    private static final class Roba {
        final HandlerThread filo;
        final Handler gestore;
        ImageReader anteprima;
        ImageReader foto;
        Roba(HandlerThread filo) { this.filo = filo; gestore = new Handler(filo.getLooper()); }
    }

    private final Context ctx;
    /** I giri: le risposte di Camera2 per un giro già fermato non toccano quello nuovo (vedi GiriFotocamera). */
    private final GiriFotocamera<Roba> giri = new GiriFotocamera<Roba>();
    private CameraDevice camera;
    private CameraCaptureSession sessione;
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
        if (giri.vivo() != null) return;
        errore = null;
        HandlerThread f = new HandlerThread("cedro-fotocamera");
        f.start();
        final GiriFotocamera.Giro<Roba> g = giri.avvia(new Roba(f));
        g.roba.gestore.post(new Runnable() { @Override public void run() { apri(g); } });
    }

    private void apri(final GiriFotocamera.Giro<Roba> g) {
        if (!giri.vivo(g)) return;
        final Roba r = g.roba;
        try {
            CameraManager cm = (CameraManager) ctx.getSystemService(Context.CAMERA_SERVICE);
            String scelta = null;
            for (String id : cm.getCameraIdList()) {
                Integer verso = cm.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING);
                if (verso != null && verso == CameraCharacteristics.LENS_FACING_BACK) { scelta = id; break; }
                if (scelta == null) scelta = id;
            }
            if (scelta == null) { sbaglio(g, "Questo telefono non ha una fotocamera"); return; }
            CameraCharacteristics c = cm.getCameraCharacteristics(scelta);
            Integer o = c.get(CameraCharacteristics.SENSOR_ORIENTATION);
            Boolean f = c.get(CameraCharacteristics.FLASH_INFO_AVAILABLE);
            synchronized (this) {
                orientamento = o == null ? 90 : o;
                haFlash = f != null && f;
            }
            StreamConfigurationMap mappa = c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
            if (mappa == null) { sbaglio(g, "La fotocamera non dice che misure fa"); return; }
            Size grande = piuGrande(mappa.getOutputSizes(ImageFormat.JPEG));
            Size piccola = vicina(mappa.getOutputSizes(ImageFormat.YUV_420_888), grande, 1280);
            if (grande == null || piccola == null) { sbaglio(g, "La fotocamera non dice che misure fa"); return; }
            final ImageReader a = ImageReader.newInstance(piccola.getWidth(), piccola.getHeight(), ImageFormat.YUV_420_888, 2);
            a.setOnImageAvailableListener(new ImageReader.OnImageAvailableListener() {
                @Override public void onImageAvailable(ImageReader ir) { fotogrammaArrivato(g, ir); }
            }, r.gestore);
            final ImageReader fo = ImageReader.newInstance(grande.getWidth(), grande.getHeight(), ImageFormat.JPEG, 1);
            fo.setOnImageAvailableListener(new ImageReader.OnImageAvailableListener() {
                @Override public void onImageAvailable(ImageReader ir) { scattoArrivato(ir); }
            }, r.gestore);
            // I lettori sono del giro: se ferma() arriva adesso li chiude lui, che gira dopo su questo filo.
            synchronized (this) { r.anteprima = a; r.foto = fo; }
            if (!giri.apre(g)) return;
            cm.openCamera(scelta, new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice d) {
                    synchronized (Fotocamera.this) {
                        // Fermata (o fermata e riavviata, Home e ritorno) mentre si apriva: si richiude subito.
                        if (!giri.risposta(g)) { d.close(); finisci(g); return; }
                        camera = d;
                    }
                    sessione(g, d);
                }
                @Override public void onDisconnected(CameraDevice d) {
                    d.close();
                    synchronized (Fotocamera.this) { giri.risposta(g); if (camera == d) camera = null; finisci(g); }
                }
                @Override public void onError(CameraDevice d, int e) {
                    d.close();
                    boolean mio;
                    synchronized (Fotocamera.this) { mio = giri.risposta(g); if (camera == d) camera = null; finisci(g); }
                    if (mio) sbaglio(g, e == ERROR_CAMERA_IN_USE || e == ERROR_MAX_CAMERAS_IN_USE ? "La fotocamera è usata da un'altra app" : "La fotocamera non si apre (errore " + e + ")");
                }
            }, r.gestore);
        } catch (SecurityException e) {
            nonAperta(g, "Serve il permesso della fotocamera");
        } catch (CameraAccessException e) {
            nonAperta(g, "La fotocamera non si apre: " + e.getMessage());
        } catch (RuntimeException e) {
            nonAperta(g, "La fotocamera non si apre: " + e);
        }
    }

    /** openCamera non è partita: nessuna risposta arriverà, il giro non la aspetta più. */
    private void nonAperta(GiriFotocamera.Giro<Roba> g, String e) {
        synchronized (this) { giri.risposta(g); finisci(g); }
        sbaglio(g, e);
    }

    /** Chiude il filo di un giro fermato che non aspetta più niente da Camera2. */
    private synchronized void finisci(GiriFotocamera.Giro<Roba> g) {
        if (giri.chiudiFilo(g)) g.roba.filo.quitSafely();
    }

    private void sessione(final GiriFotocamera.Giro<Roba> g, final CameraDevice d) {
        final ImageReader a, fo;
        synchronized (this) { a = g.roba.anteprima; fo = g.roba.foto; }
        if (a == null || fo == null) return;
        try {
            final Surface sa = a.getSurface();
            final Surface sf = fo.getSurface();
            d.createCaptureSession(Arrays.asList(sa, sf), new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession s) {
                    synchronized (Fotocamera.this) {
                        if (!giri.vivo(g) || camera != d) {
                            try { s.close(); } catch (RuntimeException e) { /* già chiusa con la fotocamera */ }
                            return;
                        }
                        sessione = s;
                    }
                    try {
                        CaptureRequest.Builder b = d.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                        b.addTarget(sa);
                        b.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                        b.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON);
                        synchronized (Fotocamera.this) { if (!giri.vivo(g)) return; ripetuta = b; }
                        luce(g);
                    } catch (CameraAccessException | IllegalStateException e) {
                        sbaglio(g, "La fotocamera non parte: " + e.getMessage());
                    }
                }
                @Override public void onConfigureFailed(CameraCaptureSession s) { sbaglio(g, "La fotocamera non parte"); }
            }, g.roba.gestore);
        } catch (CameraAccessException | IllegalStateException e) {
            sbaglio(g, "La fotocamera non parte: " + e.getMessage());
        }
    }

    /** Rimette la richiesta del mirino con la torcia accesa o spenta. */
    private void luce(GiriFotocamera.Giro<Roba> g) throws CameraAccessException {
        CameraCaptureSession s;
        CaptureRequest.Builder b;
        boolean accesa;
        synchronized (this) {
            if (!giri.vivo(g)) return;
            s = sessione;
            b = ripetuta;
            accesa = torcia && haFlash;
        }
        if (s == null || b == null) return;
        b.set(CaptureRequest.FLASH_MODE, accesa ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
        s.setRepeatingRequest(b.build(), null, g.roba.gestore);
    }

    synchronized void torcia(final boolean accesa) {
        if (torcia == accesa) return;
        torcia = accesa;
        final GiriFotocamera.Giro<Roba> g = giri.vivo();
        if (g != null) g.roba.gestore.post(new Runnable() { @Override public void run() {
            try { luce(g); } catch (CameraAccessException | IllegalStateException e) { /* la sessione si sta chiudendo */ }
        } });
    }

    synchronized boolean flash() { return haFlash; }

    /** Uno scatto in JPEG alla misura più grande, scritto in `dove`. Rust legge l'esito con esitoScatto(). */
    synchronized void scatta(String dove) {
        final GiriFotocamera.Giro<Roba> g = giri.vivo();
        if (g == null || sessione == null || camera == null || g.roba.foto == null) { esito = "La fotocamera non è pronta"; return; }
        percorso = dove;
        esito = null;
        final CameraCaptureSession s = sessione;
        final CameraDevice d = camera;
        // Il lettore si prende adesso: ferma() lo chiude dopo questo scatto, sullo stesso filo.
        final ImageReader fo = g.roba.foto;
        final boolean accesa = torcia && haFlash;
        final int verso = orientamento;
        g.roba.gestore.post(new Runnable() { @Override public void run() {
            try {
                CaptureRequest.Builder b = d.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE);
                b.addTarget(fo.getSurface());
                b.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                b.set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON);
                b.set(CaptureRequest.FLASH_MODE, accesa ? CaptureRequest.FLASH_MODE_TORCH : CaptureRequest.FLASH_MODE_OFF);
                // Il telefono si tiene dritto: l'orientamento va nell'EXIF e Rust raddrizza la foto.
                b.set(CaptureRequest.JPEG_ORIENTATION, verso);
                b.set(CaptureRequest.JPEG_QUALITY, (byte) 95);
                s.capture(b.build(), null, g.roba.gestore);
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

    /** L'errore di un giro conta solo finché il giro è vivo: quello di un giro fermato non si mostra. */
    private synchronized void sbaglio(GiriFotocamera.Giro<Roba> g, String e) { if (giri.vivo(g)) errore = e; }

    /** Il fotogramma nuovo: 8 byte di misure (larghezza, altezza) e poi RGBA già dritto; null se non è cambiato. */
    synchronized byte[] fotogramma() {
        vuole = true;
        if (!nuovo) return null;
        nuovo = false;
        return ultimo;
    }

    private void fotogrammaArrivato(GiriFotocamera.Giro<Roba> g, ImageReader r) {
        Image img = r.acquireLatestImage();
        if (img == null) return;
        try {
            int verso;
            synchronized (this) { if (!vuole || !giri.vivo(g)) return; verso = orientamento; }
            byte[] rgba = converti(img, verso);
            synchronized (this) { if (!giri.vivo(g)) return; ultimo = rgba; nuovo = true; vuole = false; }
        } finally {
            img.close();
        }
    }

    /** YUV 4:2:0 → RGBA rimpicciolito e girato dritto (l'orientamento del sensore, in senso orario). */
    private static byte[] converti(Image img, int orientamento) {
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
        final GiriFotocamera.Giro<Roba> g = giri.ferma();
        if (g == null) return;
        final CameraCaptureSession s = sessione;
        final CameraDevice d = camera;
        sessione = null;
        camera = null;
        ripetuta = null;
        torcia = false;
        ultimo = null;
        nuovo = false;
        vuole = true;
        g.roba.gestore.post(new Runnable() { @Override public void run() {
            try { if (s != null) s.close(); } catch (RuntimeException e) { /* già chiusa */ }
            if (d != null) d.close();
            synchronized (Fotocamera.this) {
                if (g.roba.anteprima != null) g.roba.anteprima.close();
                if (g.roba.foto != null) g.roba.foto.close();
                g.roba.anteprima = null;
                g.roba.foto = null;
                // Se openCamera non ha ancora risposto il filo resta acceso: la risposta chiude la fotocamera e poi il filo.
                finisci(g);
            }
        } });
    }
}
