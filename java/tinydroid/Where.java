// Some texts follow Android (Apache-2.0), see NOTICE
package tinydroid;

import android.app.PendingIntent;
import android.location.*;
import android.os.*;
import com.android.internal.location.ProviderProperties;
import java.io.File;
import java.io.IOException;
import java.util.*;

/**
 * The location service. There is no GPS or radio here: a fix comes from `TINYDROID_LOCATION` of the host or from
 * `/data/system/location`, which `adb shell location set LAT LON [ACCURACY]` writes. Apps see the normal providers,
 * permission checks and update callbacks, and get no fix when none is configured.
 */
public abstract class Where extends ILocationManager.Stub {
    private static final String[] NAMES = { LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER, LocationManager.PASSIVE_PROVIDER, LocationManager.FUSED_PROVIDER };
    private static final String FILE = "/data/system/location";
    private final Handler h = new Handler(Looper.getMainLooper());
    private final ArrayList<Req> reqs = new ArrayList<>();
    private Location injected;

    private static boolean known(String p) { return Arrays.asList(NAMES).contains(p); }
    private static boolean fine(String pkg) { return Pm.get().perm(android.Manifest.permission.ACCESS_FINE_LOCATION, pkg) == 0; }
    private static boolean coarse(String pkg) { return Pm.get().perm(android.Manifest.permission.ACCESS_COARSE_LOCATION, pkg) == 0; }
    private static void need(String pkg) { if (!fine(pkg) && !coarse(pkg)) throw new SecurityException("Caller does not have ACCESS_FINE_LOCATION or ACCESS_COARSE_LOCATION"); }
    private static String app() { Pm m = Pm.get(); return m.app == null ? "android" : m.app.packageName; }
    private static boolean enabled() { String m = Settings.get().get("secure", "location_mode"); return m == null || !m.equals("0"); }

    private static double[] parse(String s) {
        if (s == null) return null;
        String[] p = s.trim().split("[,\\s]+");
        if (p.length < 2) return null;
        try {
            double lat = Double.parseDouble(p[0]), lon = Double.parseDouble(p[1]);
            double acc = p.length > 2 ? Double.parseDouble(p[2]) : 25.;
            if (!Double.isFinite(lat) || !Double.isFinite(lon) || !Double.isFinite(acc) || acc <= 0) return null;
            if (lat < -90 || lat > 90 || lon < -180 || lon > 180) return null;
            return new double[] { lat, lon, acc };
        } catch (NumberFormatException e) { return null; }
    }

    private static double[] host() {
        try {
            File f = new File(FILE);
            if (f.exists()) {
                double[] v = parse(Apps.read(f));
                if (v != null) return v;
            }
        } catch (IOException e) { }
        return Sys.location();
    }

    private Location fix(String provider, String pkg) {
        double lat, lon, acc;
        synchronized (this) {
            if (injected != null) {
                lat = injected.getLatitude(); lon = injected.getLongitude(); acc = Math.max(injected.getAccuracy(), 1f);
            } else {
                double[] v = host();
                if (v == null) return null;
                lat = v[0]; lon = v[1]; acc = v[2];
            }
        }
        if (!fine(pkg)) { lat = Math.round(lat * 100.) / 100.; lon = Math.round(lon * 100.) / 100.; acc = Math.max(acc, 1000.); }
        Location l = new Location(provider);
        l.setLatitude(lat); l.setLongitude(lon); l.setAccuracy((float) acc);
        l.setTime(System.currentTimeMillis()); l.setElapsedRealtimeNanos(SystemClock.elapsedRealtimeNanos());
        l.setAltitude(0); l.setSpeed(0); l.setBearing(0);
        l.makeComplete();
        return l;
    }

    private static String pick(LocationRequest request, String pkg) {
        String p = request == null ? null : request.getProvider();
        if (p == null || p.isEmpty()) p = fine(pkg) ? LocationManager.GPS_PROVIDER : LocationManager.NETWORK_PROVIDER;
        if (!known(p)) throw new IllegalArgumentException("provider doesn't exist: " + p);
        return p;
    }

    @Override public Location getLastLocation(LocationRequest request, String packageName, String featureId) {
        need(packageName);
        String p = pick(request, packageName);
        return enabled() ? fix(p, packageName) : null;
    }

    @Override public boolean getCurrentLocation(LocationRequest request, ICancellationSignal cancellationSignal, ILocationListener listener, String packageName, String featureId, String listenerId) {
        need(packageName);
        if (listener == null) return false;
        final String p = pick(request, packageName);
        final Location loc = enabled() ? fix(p, packageName) : null;
        h.post(() -> { try { listener.onLocationChanged(loc); } catch (RemoteException e) { } });
        return true;
    }

    private final class Req implements Runnable {
        final ILocationListener l; final String pkg, provider, id; final long interval; int left;
        Req(ILocationListener l, String pkg, String provider, String id, long interval, int left) {
            this.l = l; this.pkg = pkg; this.provider = provider; this.id = id; this.interval = interval; this.left = left;
        }
        @Override public void run() {
            synchronized (Where.this) { if (!reqs.contains(this)) return; }
            Location loc = enabled() ? fix(provider, pkg) : null;
            if (loc != null) try { l.onLocationChanged(loc); } catch (RemoteException e) { }
            synchronized (Where.this) {
                if (!reqs.contains(this)) return;
                if (left != Integer.MAX_VALUE) { left--; if (left <= 0) { reqs.remove(this); return; } }
            }
            h.postDelayed(this, interval);
        }
    }

    @Override public void requestLocationUpdates(LocationRequest request, ILocationListener listener, PendingIntent intent, String packageName, String featureId, String listenerId) {
        need(packageName);
        if (listener == null) return;
        LocationRequest r = request == null ? LocationRequest.create() : request;
        String p = pick(r, packageName);
        int n = r.getNumUpdates();
        if (n <= 0) n = 1;
        Req q = new Req(listener, packageName, p, listenerId, Math.max(1000L, r.getInterval()), n);
        synchronized (this) { reqs.add(q); }
        h.post(q);
    }

    @Override public void removeUpdates(ILocationListener listener, PendingIntent intent) {
        if (listener == null) return;
        ArrayList<Req> drop = new ArrayList<>();
        synchronized (this) { for (Req q : reqs) if (q.l == listener) drop.add(q); reqs.removeAll(drop); }
        for (Req q : drop) h.removeCallbacks(q);
        if (!drop.isEmpty()) try { listener.onRemoved(); } catch (RemoteException e) { }
    }

    @Override public void locationCallbackFinished(ILocationListener listener) { }

    @Override public List<String> getAllProviders() { return new ArrayList<>(Arrays.asList(NAMES)); }

    @Override public List<String> getProviders(Criteria criteria, boolean enabledOnly) {
        ArrayList<String> l = new ArrayList<>();
        if (enabledOnly && !enabled()) return l;
        String pkg = app();
        if (!fine(pkg) && !coarse(pkg)) return l;
        for (String n : NAMES) if (!enabledOnly || isProviderEnabledForUser(n, 0)) l.add(n);
        return l;
    }

    @Override public String getBestProvider(Criteria criteria, boolean enabledOnly) {
        List<String> l = getProviders(criteria, enabledOnly);
        if (l.isEmpty()) return null;
        if (criteria != null && criteria.getAccuracy() == Criteria.ACCURACY_COARSE && l.contains(LocationManager.NETWORK_PROVIDER)) return LocationManager.NETWORK_PROVIDER;
        return l.contains(LocationManager.GPS_PROVIDER) ? LocationManager.GPS_PROVIDER : l.get(0);
    }

    @Override public ProviderProperties getProviderProperties(String provider) {
        if (LocationManager.GPS_PROVIDER.equals(provider)) return new ProviderProperties(false, true, false, false, true, true, true, Criteria.POWER_HIGH, Criteria.ACCURACY_FINE);
        if (LocationManager.NETWORK_PROVIDER.equals(provider)) return new ProviderProperties(true, false, false, false, true, true, true, Criteria.POWER_LOW, Criteria.ACCURACY_COARSE);
        if (LocationManager.PASSIVE_PROVIDER.equals(provider)) return new ProviderProperties(false, false, false, false, false, false, false, Criteria.POWER_LOW, Criteria.ACCURACY_COARSE);
        if (LocationManager.FUSED_PROVIDER.equals(provider)) return new ProviderProperties(true, true, false, false, true, true, true, Criteria.POWER_LOW, Criteria.ACCURACY_FINE);
        return null;
    }

    @Override public boolean isProviderPackage(String packageName) { return false; }
    @Override public List<String> getProviderPackages(String provider) { return new ArrayList<>(); }
    @Override public boolean isProviderEnabledForUser(String provider, int userId) { return known(provider) && enabled(); }
    @Override public boolean isLocationEnabledForUser(int userId) { return enabled(); }
    @Override public void setLocationEnabledForUser(boolean on, int userId) { Settings.get().put("secure", "location_mode", on ? "3" : "0"); }
    @Override public void setExtraLocationControllerPackage(String packageName) { }
    @Override public String getExtraLocationControllerPackage() { return null; }
    @Override public void setExtraLocationControllerPackageEnabled(boolean on) { }
    @Override public boolean isExtraLocationControllerPackageEnabled() { return false; }
    @Override public void injectLocation(Location location) { synchronized (this) { injected = location == null ? null : new Location(location); } }
    @Override public boolean sendExtraCommand(String provider, String command, Bundle extras) { return false; }
    @Override public boolean geocoderIsPresent() { return false; }
    @Override public String getFromLocation(double latitude, double longitude, int maxResults, GeocoderParams params, List<Address> addrs) { return "Service not available"; }
    @Override public String getFromLocationName(String locationName, double lowerLeftLatitude, double lowerLeftLongitude, double upperRightLatitude, double upperRightLongitude, int maxResults, GeocoderParams params, List<Address> addrs) { return "Service not available"; }
    @Override public String[] getBackgroundThrottlingWhitelist() { return new String[0]; }
    @Override public String[] getIgnoreSettingsWhitelist() { return new String[0]; }
    @Override public int getGnssYearOfHardware() { return 2020; }
    @Override public String getGnssHardwareModelName() { return "Tinydroid"; }
    @Override public boolean registerGnssStatusCallback(IGnssStatusListener callback, String packageName, String featureId) { return false; }
    @Override public void unregisterGnssStatusCallback(IGnssStatusListener callback) { }
}
