package tinydroid;

import android.bluetooth.*;
import android.content.Intent;
import android.os.Handler;
import android.os.IBinder;
import android.os.SystemClock;
import java.util.*;

/**
 * Bluetooth, on top of the adapter of the computer (BlueZ on Linux). There is one adapter and no made-up
 * hardware: without one there is no service. State, address, name, bonded devices and discovery are here;
 * pairing, connections, profiles and BLE are not.
 */
final class Bluetooth {
    private static final int SCAN_MS = 12000;
    private static Boolean there;
    private static boolean discovering;
    private static long scanEnd;
    private static Handler handler;
    private static IBluetooth service;
    private static final ArrayList<IBluetoothCallback> callbacks = new ArrayList<>();
    private static final ArrayList<IBluetoothManagerCallback> managers = new ArrayList<>();
    private static final ArrayList<IBluetoothStateChangeCallback> watchers = new ArrayList<>();
    private static final LinkedHashMap<String, Dev> known = new LinkedHashMap<>();
    private static final HashSet<String> reported = new HashSet<>();
    private static final Runnable poll = new Runnable() { public void run() { Bluetooth.poll(); } };

    private static native String[] adapter();
    private static native boolean power(boolean on);
    private static native boolean rename(String name);
    private static native String[] bonded();
    private static native String[] found();
    private static native boolean scan(boolean on);
    private static native boolean scanning();
    private static native String info(String address);

    private static final class Dev {
        String address, name;
        int cls, type;
        boolean bonded;
        Integer rssi;
    }

    private static Dev parse(String s) {
        if (s == null) return null;
        String[] f = s.split("\t", -1);
        if (f.length < 6 || f[0].isEmpty()) return null;
        Dev d = new Dev();
        d.address = f[0]; d.name = f[1];
        try { d.cls = Integer.parseInt(f[2]); } catch (RuntimeException e) { d.cls = 0; }
        try { d.type = Integer.parseInt(f[3]); } catch (RuntimeException e) { d.type = 0; }
        d.bonded = "1".equals(f[4]);
        if (!f[5].isEmpty()) try { d.rssi = Integer.valueOf(Integer.parseInt(f[5])); } catch (RuntimeException e) { }
        return d;
    }

    static boolean available() {
        if (there == null) there = adapter() != null;
        return there;
    }

    static int state() {
        String[] a = adapter();
        return a != null && a.length >= 3 && "1".equals(a[2]) ? BluetoothAdapter.STATE_ON : BluetoothAdapter.STATE_OFF;
    }

    static String address() { String[] a = adapter(); return a == null ? null : a[0]; }

    static String name() { String[] a = adapter(); return a == null ? null : a[1]; }

    static int scanMode() { return state() == BluetoothAdapter.STATE_ON ? BluetoothAdapter.SCAN_MODE_CONNECTABLE : BluetoothAdapter.SCAN_MODE_NONE; }

    private static Handler handler() {
        if (handler == null) handler = new Handler(Boot.looper);
        return handler;
    }

    private static void send(Intent i) {
        try { Am a = Am.get(); if (a.app != null) a.tell(i); } catch (Throwable t) { }
    }

    private static void changed(int old, int now) {
        if (old == now) return;
        Intent i = new Intent(BluetoothAdapter.ACTION_STATE_CHANGED);
        i.putExtra(BluetoothAdapter.EXTRA_STATE, now);
        i.putExtra(BluetoothAdapter.EXTRA_PREVIOUS_STATE, old);
        send(i);
        for (IBluetoothCallback c : new ArrayList<>(callbacks)) try { c.onBluetoothStateChange(old, now); } catch (Exception e) { }
        boolean up = now == BluetoothAdapter.STATE_ON;
        for (IBluetoothStateChangeCallback c : new ArrayList<>(watchers)) try { c.onBluetoothStateChange(up); } catch (Exception e) { }
    }

    static boolean enable() {
        if (!available()) return false;
        int old = state();
        if (old == BluetoothAdapter.STATE_ON) return true;
        if (!power(true)) return false;
        int now = state();
        if (now != BluetoothAdapter.STATE_ON) return false;
        changed(old, now);
        return true;
    }

    static boolean disable() {
        if (!available()) return false;
        int old = state();
        if (old == BluetoothAdapter.STATE_OFF) return true;
        if (discovering) cancelDiscovery();
        if (!power(false)) return false;
        int now = state();
        if (now != BluetoothAdapter.STATE_OFF) return false;
        changed(old, now);
        return true;
    }

    static boolean setName(String name) {
        if (!available() || name == null || name.isEmpty()) return false;
        if (name.equals(name())) return true;
        if (!rename(name)) return false;
        String now = name();
        if (now == null || !now.equals(name)) return false;
        send(new Intent(BluetoothAdapter.ACTION_LOCAL_NAME_CHANGED).putExtra(BluetoothAdapter.EXTRA_LOCAL_NAME, now));
        return true;
    }

    private static Dev device(String address) {
        if (address == null) return null;
        Dev d = parse(info(address));
        if (d != null) { known.put(address, d); return d; }
        return known.get(address);
    }

    private static List<Dev> bondedList() {
        ArrayList<Dev> l = new ArrayList<>();
        for (String s : bonded()) {
            Dev d = parse(s);
            if (d == null) continue;
            d.bonded = true;
            known.put(d.address, d);
            l.add(d);
        }
        return l;
    }

    static BluetoothDevice[] bondedDevices() {
        if (state() != BluetoothAdapter.STATE_ON) return new BluetoothDevice[0];
        List<Dev> l = bondedList();
        BluetoothAdapter a = BluetoothAdapter.getDefaultAdapter();
        if (a == null) return new BluetoothDevice[0];
        BluetoothDevice[] r = new BluetoothDevice[l.size()];
        for (int i = 0; i < r.length; i++) r[i] = a.getRemoteDevice(l.get(i).address);
        return r;
    }

    static String remoteName(BluetoothDevice d) { Dev x = d == null ? null : device(d.getAddress()); return x == null || x.name == null || x.name.isEmpty() ? null : x.name; }

    static String remoteAlias(BluetoothDevice d) { return remoteName(d); }

    static int remoteClass(BluetoothDevice d) { Dev x = d == null ? null : device(d.getAddress()); return x != null && x.cls != 0 ? x.cls : 0xff000000; }

    static int remoteType(BluetoothDevice d) { Dev x = d == null ? null : device(d.getAddress()); return x == null ? 0 : x.type; }

    static int bondState(BluetoothDevice d) {
        if (state() != BluetoothAdapter.STATE_ON) return BluetoothDevice.BOND_NONE;
        Dev x = d == null ? null : device(d.getAddress());
        return x != null && x.bonded ? BluetoothDevice.BOND_BONDED : BluetoothDevice.BOND_NONE;
    }

    static boolean startDiscovery() {
        if (state() != BluetoothAdapter.STATE_ON || discovering) return false;
        if (!scan(true)) return false;
        discovering = true;
        scanEnd = SystemClock.uptimeMillis() + SCAN_MS;
        reported.clear();
        send(new Intent(BluetoothAdapter.ACTION_DISCOVERY_STARTED));
        handler().removeCallbacks(poll);
        handler().postDelayed(poll, 100);
        return true;
    }

    static boolean cancelDiscovery() {
        if (!discovering) return true;
        finishScan();
        return true;
    }

    static boolean isDiscovering() { return discovering; }

    static long discoveryEnd() { return discovering ? scanEnd : 0; }

    private static void finishScan() {
        if (!discovering) return;
        discovering = false;
        handler().removeCallbacks(poll);
        scan(false);
        send(new Intent(BluetoothAdapter.ACTION_DISCOVERY_FINISHED));
    }

    private static void poll() {
        if (!discovering) return;
        for (String s : found()) {
            Dev d = parse(s);
            if (d == null) continue;
            known.put(d.address, d);
            if (!reported.add(d.address)) continue;
            BluetoothAdapter a = BluetoothAdapter.getDefaultAdapter();
            if (a == null) continue;
            Intent i = new Intent(BluetoothDevice.ACTION_FOUND);
            i.putExtra(BluetoothDevice.EXTRA_DEVICE, a.getRemoteDevice(d.address));
            if (d.rssi != null) i.putExtra(BluetoothDevice.EXTRA_RSSI, d.rssi.intValue());
            if (d.name != null && !d.name.isEmpty()) i.putExtra(BluetoothDevice.EXTRA_NAME, d.name);
            send(i);
        }
        if (SystemClock.uptimeMillis() >= scanEnd || !scanning()) finishScan();
        else handler().postDelayed(poll, 200);
    }

    static void registerCallback(IBluetoothCallback cb) { if (cb != null) callbacks.add(cb); }

    static void unregisterCallback(IBluetoothCallback cb) { callbacks.remove(cb); }

    static IBluetooth service() {
        if (service == null) service = Sys.implement(Adapter.class);
        return service;
    }

    public abstract static class Adapter extends IBluetooth.Stub {
        public int getState() { return Bluetooth.state(); }
        public boolean enable(boolean quiet) { return Bluetooth.enable(); }
        public boolean disable() { return Bluetooth.disable(); }
        public String getAddress() { return Bluetooth.address(); }
        public String getName() { return Bluetooth.name(); }
        public boolean setName(String n) { return Bluetooth.setName(n); }
        public BluetoothDevice[] getBondedDevices() { return Bluetooth.bondedDevices(); }
        public String getRemoteName(BluetoothDevice d) { return Bluetooth.remoteName(d); }
        public String getRemoteAlias(BluetoothDevice d) { return Bluetooth.remoteAlias(d); }
        public int getRemoteClass(BluetoothDevice d) { return Bluetooth.remoteClass(d); }
        public int getRemoteType(BluetoothDevice d) { return Bluetooth.remoteType(d); }
        public int getBondState(BluetoothDevice d) { return Bluetooth.bondState(d); }
        public boolean startDiscovery(String pkg, String tag) { return Bluetooth.startDiscovery(); }
        public boolean cancelDiscovery() { return Bluetooth.cancelDiscovery(); }
        public boolean isDiscovering() { return Bluetooth.isDiscovering(); }
        public int getScanMode() { return Bluetooth.scanMode(); }
        public long getDiscoveryEndMillis() { return Bluetooth.discoveryEnd(); }
        public void registerCallback(IBluetoothCallback cb) { Bluetooth.registerCallback(cb); }
        public void unregisterCallback(IBluetoothCallback cb) { Bluetooth.unregisterCallback(cb); }
        public int getAdapterConnectionState() { return BluetoothAdapter.STATE_DISCONNECTED; }
        public int getConnectionState(BluetoothDevice d) { return BluetoothAdapter.STATE_DISCONNECTED; }
        public int getProfileConnectionState(int profile) { return BluetoothAdapter.STATE_DISCONNECTED; }
        public long getSupportedProfiles() { return 0; }
        public int getBatteryLevel(BluetoothDevice d) { return BluetoothDevice.BATTERY_LEVEL_UNKNOWN; }
    }

    public abstract static class Manager extends IBluetoothManager.Stub {
        public IBluetooth registerAdapter(IBluetoothManagerCallback cb) {
            if (!Bluetooth.available()) return null;
            if (cb != null) managers.add(cb);
            return Bluetooth.service();
        }
        public void unregisterAdapter(IBluetoothManagerCallback cb) { managers.remove(cb); }
        public void registerStateChangeCallback(IBluetoothStateChangeCallback cb) { if (cb != null) watchers.add(cb); }
        public void unregisterStateChangeCallback(IBluetoothStateChangeCallback cb) { watchers.remove(cb); }
        public int getState() { return Bluetooth.state(); }
        public boolean isEnabled() { return Bluetooth.state() == BluetoothAdapter.STATE_ON; }
        public String getAddress() { return Bluetooth.address(); }
        public String getName() { return Bluetooth.name(); }
        public boolean enable(String pkg) { return Bluetooth.enable(); }
        public boolean enableNoAutoConnect(String pkg) { return Bluetooth.enable(); }
        public boolean disable(String pkg, boolean persist) { return Bluetooth.disable(); }
        public boolean enableBle(String pkg, IBinder token) { return false; }
        public boolean disableBle(String pkg, IBinder token) { return false; }
        public boolean isBleAppPresent() { return false; }
        public boolean isBleScanAlwaysAvailable() { return false; }
        public boolean isHearingAidProfileSupported() { return false; }
        public boolean onFactoryReset() { return false; }
        public List<String> getSystemConfigEnabledProfilesForPackage(String pkg) { return new ArrayList<>(); }
    }
}
