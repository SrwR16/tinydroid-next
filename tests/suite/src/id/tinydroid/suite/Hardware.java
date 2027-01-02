package id.tinydroid.suite;

import android.Manifest.permission;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.ImageFormat;
import android.hardware.Camera;
import android.location.Criteria;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Microphone, camera and location through the public Android APIs: permission, format and
 * callback paths. With TINYDROID_FAKE_HARDWARE=1 and debug.hardware=1 the host supplies fixed
 * fixtures (host/src/hardware.rs), so the checked samples and frames are exact. Without a
 * fixture, parts that need hardware that is not there are skipped.
 */
class Hardware {
    static void eq(Object a, Object b) { Suite.eq(a, b); }

    /** Is this fixture expected? tests/fake-hardware.sh passes debug.hardware=mic,camera,location. */
    static boolean fake(String part) {
        for (String p : Suite.prop("debug.hardware").split(",")) {
            String v = p.trim();
            if (v.equals(part) || v.equals("1") || v.equals("all")) return true;
        }
        return false;
    }

    static void all(Suite s) {
        s.test("hardware microphone", () -> microphone(s));
        s.test("hardware camera", () -> camera(s));
        s.test("hardware location", () -> location(s));
    }

    static void microphone(Suite s) throws Exception {
        int min = AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
        eq(min, 1920 * 2);
        if (s.checkSelfPermission(permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            AudioRecord no = new AudioRecord(MediaRecorder.AudioSource.MIC, 48000, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, min);
            eq(no.getState(), AudioRecord.STATE_UNINITIALIZED);
            no.release();
            eq(Phonebook.ask(s, Phonebook.want(s, permission.RECORD_AUDIO), "Allow"), "7[0]");
        }
        AudioRecord r = new AudioRecord(MediaRecorder.AudioSource.MIC, 48000, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, min);
        try {
            eq(r.getState(), AudioRecord.STATE_INITIALIZED);
            eq(r.getSampleRate(), 48000);
            eq(r.getChannelCount(), 1);
            eq(r.getAudioFormat(), AudioFormat.ENCODING_PCM_16BIT);
            CountDownLatch marker = new CountDownLatch(1), period = new CountDownLatch(1);
            r.setRecordPositionUpdateListener(new AudioRecord.OnRecordPositionUpdateListener() {
                @Override public void onMarkerReached(AudioRecord q) { marker.countDown(); }
                @Override public void onPeriodicNotification(AudioRecord q) { period.countDown(); }
            }, new Handler(Looper.getMainLooper()));
            eq(r.setNotificationMarkerPosition(240), 0);
            eq(r.setPositionNotificationPeriod(120), 0);
            r.startRecording();
            if (fake("mic")) eq(r.getRecordingState(), AudioRecord.RECORDSTATE_RECORDING);
            if (r.getRecordingState() == AudioRecord.RECORDSTATE_RECORDING) {
                short[] b = new short[480];
                int n = 0;
                long end = System.nanoTime() + 2_000_000_000L;
                while (n < b.length && System.nanoTime() < end) {
                    int k = r.read(b, n, b.length - n, AudioRecord.READ_NON_BLOCKING);
                    if (k < 0) throw new AssertionError("read " + k);
                    n += k;
                    if (k == 0) Thread.sleep(5);
                }
                eq(n, b.length);
                eq(marker.await(2, TimeUnit.SECONDS), true);
                eq(period.await(2, TimeUnit.SECONDS), true);
                if (fake("mic")) {
                    for (int i = 0; i < b.length; i++) eq(b[i], expectedSample(i));
                    short[] next = new short[256];
                    eq(r.read(next, 0, next.length, AudioRecord.READ_NON_BLOCKING), next.length);
                    for (int i = 0; i < next.length; i++) eq(next[i], expectedSample(b.length + i));
                }
            }
            r.stop();
            eq(r.getRecordingState(), AudioRecord.RECORDSTATE_STOPPED);
        } finally { r.release(); }

        // 8-bit and float recorders: configuration always, and exact conversions from the fixture
        for (int fmt : new int[] { AudioFormat.ENCODING_PCM_8BIT, AudioFormat.ENCODING_PCM_FLOAT }) {
            int n = AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_MONO, fmt);
            AudioRecord x = new AudioRecord(MediaRecorder.AudioSource.MIC, 48000, AudioFormat.CHANNEL_IN_MONO, fmt, n);
            try {
                eq(x.getState(), AudioRecord.STATE_INITIALIZED);
                eq(x.getAudioFormat(), fmt);
                if (fake("mic")) {
                    x.startRecording();
                    eq(x.getRecordingState(), AudioRecord.RECORDSTATE_RECORDING);
                    if (fmt == AudioFormat.ENCODING_PCM_8BIT) {
                        byte[] b = new byte[512];
                        int k = 0;
                        long end = System.nanoTime() + 2_000_000_000L;
                        while (k < b.length && System.nanoTime() < end) {
                            int g = x.read(b, k, b.length - k, AudioRecord.READ_NON_BLOCKING);
                            if (g < 0) throw new AssertionError("read " + g);
                            k += g;
                            if (g == 0) Thread.sleep(5);
                        }
                        eq(k, b.length);
                        for (int i = 0; i < b.length; i++) eq(b[i] & 255, i % 256);
                    } else {
                        float[] b = new float[256];
                        int k = 0;
                        long end = System.nanoTime() + 2_000_000_000L;
                        while (k < b.length && System.nanoTime() < end) {
                            int g = x.read(b, k, b.length - k, AudioRecord.READ_NON_BLOCKING);
                            if (g < 0) throw new AssertionError("read " + g);
                            k += g;
                            if (g == 0) Thread.sleep(5);
                        }
                        eq(k, b.length);
                        for (int i = 0; i < b.length; i++) eq(b[i], expectedSample(i) / 32768f);
                    }
                    x.stop();
                }
            } finally { x.release(); }
        }
    }

    static short expectedSample(int i) { return (short) (((i % 256) * 256) - 32768); }

    static void camera(Suite s) throws Exception {
        int count = Camera.getNumberOfCameras();
        if (fake("camera")) eq(count, 1);
        if (count == 0) return;
        if (s.checkSelfPermission(permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            boolean denied = false;
            try { Camera c = Camera.open(0); c.release(); } catch (RuntimeException e) { denied = true; }
            eq(denied, true);
            eq(Phonebook.ask(s, Phonebook.want(s, permission.CAMERA), "Allow"), "7[0]");
        }
        Camera c = Camera.open(0);
        try {
            Camera.CameraInfo info = new Camera.CameraInfo();
            Camera.getCameraInfo(0, info);
            eq(info.facing, Camera.CameraInfo.CAMERA_FACING_BACK);
            eq(info.orientation, 0);
            Camera.Parameters p = c.getParameters();
            eq(p.getPreviewFormat(), ImageFormat.NV21);
            eq(p.getPictureFormat(), ImageFormat.JPEG);
            p.setPreviewSize(64, 48);
            p.setPictureSize(64, 48);
            c.setParameters(p);
            eq(c.getParameters().getPreviewSize().width, 64);
            eq(c.getParameters().getPreviewSize().height, 48);
            eq(c.getParameters().getPictureFormat(), ImageFormat.JPEG);
            boolean preview = false;
            try { c.startPreview(); preview = true; } catch (RuntimeException e) { if (fake("camera")) throw e; }
            if (!preview) return;
            CountDownLatch focus = new CountDownLatch(1);
            boolean[] focused = new boolean[1];
            c.autoFocus((ok, cam) -> { focused[0] = ok; focus.countDown(); });
            eq(focus.await(2, TimeUnit.SECONDS), true);
            eq(focused[0], true);
            CountDownLatch shutter = new CountDownLatch(1), picture = new CountDownLatch(1);
            byte[][] jpeg = new byte[1][];
            c.takePicture(() -> shutter.countDown(), null, (data, cam) -> { jpeg[0] = data; picture.countDown(); });
            eq(shutter.await(3, TimeUnit.SECONDS), true);
            eq(picture.await(3, TimeUnit.SECONDS), true);
            eq(jpeg[0] != null, true);
            Bitmap bmp = BitmapFactory.decodeByteArray(jpeg[0], 0, jpeg[0].length);
            eq(bmp != null, true);
            if (fake("camera")) {
                eq(bmp.getWidth() + "x" + bmp.getHeight(), "64x48");
                int left = bmp.getPixel(1, 24) & 255, right = bmp.getPixel(62, 24) & 255;
                eq(left < 60, true);
                eq(right > 190, true);
                eq(right - left > 120, true);
            } else {
                eq(bmp.getWidth() > 0 && bmp.getHeight() > 0, true);
            }
        } finally { c.release(); }
    }

    static void location(Suite s) throws Exception {
        LocationManager m = s.getSystemService(LocationManager.class);
        boolean fine = s.checkSelfPermission(permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED;
        boolean coarse = s.checkSelfPermission(permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED;
        if (!fine && !coarse) {
            boolean denied = false;
            try { m.getLastKnownLocation(LocationManager.GPS_PROVIDER); } catch (SecurityException e) { denied = true; }
            eq(denied, true);
            eq(Phonebook.ask(s, Phonebook.want(s, permission.ACCESS_FINE_LOCATION, permission.ACCESS_COARSE_LOCATION), "Allow"), "7[0, 0]");
        }
        eq(m.getAllProviders().contains(LocationManager.GPS_PROVIDER), true);
        eq(m.isLocationEnabled(), true);
        eq(m.isProviderEnabled(LocationManager.GPS_PROVIDER), true);
        Criteria criteria = new Criteria();
        criteria.setAccuracy(Criteria.ACCURACY_FINE);
        eq(m.getBestProvider(criteria, true), LocationManager.GPS_PROVIDER);
        Location last = m.getLastKnownLocation(LocationManager.GPS_PROVIDER);
        if (last == null) {
            // No fix configured on this computer: updates and removal still have to work
            LocationListener none = x -> { };
            m.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1000, 0, none, Looper.getMainLooper());
            m.removeUpdates(none);
            return;
        }
        check(last, LocationManager.GPS_PROVIDER);
        if (fake("location")) exact(last);
        CountDownLatch current = new CountDownLatch(1);
        Location[] got = new Location[1];
        m.getCurrentLocation(LocationManager.GPS_PROVIDER, new CancellationSignal(), command -> command.run(), x -> { got[0] = x; current.countDown(); });
        eq(current.await(5, TimeUnit.SECONDS), true);
        check(got[0], LocationManager.GPS_PROVIDER);
        if (fake("location")) exact(got[0]);
        CountDownLatch update = new CountDownLatch(1);
        AtomicInteger updates = new AtomicInteger();
        Location[] periodic = new Location[1];
        LocationListener listener = new LocationListener() {
            @Override public void onLocationChanged(Location l) { periodic[0] = l; updates.incrementAndGet(); update.countDown(); }
        };
        m.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1000, 0, listener, Looper.getMainLooper());
        eq(update.await(5, TimeUnit.SECONDS), true);
        check(periodic[0], LocationManager.GPS_PROVIDER);
        if (fake("location")) exact(periodic[0]);
        m.removeUpdates(listener);
        int had = updates.get();
        Thread.sleep(150);
        eq(updates.get(), had);
    }

    static void check(Location l, String provider) {
        eq(l.getProvider(), provider);
        eq(Math.abs(l.getLatitude()) <= 90 && Math.abs(l.getLongitude()) <= 180 && l.getAccuracy() > 0, true);
        eq(l.getTime() > 0 && l.getElapsedRealtimeNanos() > 0, true);
    }

    static void exact(Location l) {
        eq(l.getLatitude(), -6.25);
        eq(l.getLongitude(), 106.75);
        eq(l.getAccuracy(), 15f);
    }
}
