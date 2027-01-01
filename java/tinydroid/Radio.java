package tinydroid;

import android.graphics.Bitmap;
import android.net.*;
import android.net.nsd.INsdManager;
import android.net.nsd.NsdManager;
import android.net.wifi.*;
import android.os.*;
import android.telephony.*;
import com.android.internal.util.AsyncChannel;
import java.util.*;

/** The parts of a phone that reach out: Wi-Fi, the SIM card, how much went over the network, who else is there. */
final class Radio {
    /** As in core/src/fw/bits.rs. The computer is the router. */
    static final String IP = "10.0.2.16", GATE = "10.0.2.2";
    private static int number(String ip) { int n = 0, k = 0; for (String s : ip.split("\\.")) n |= Integer.parseInt(s) << 8 * k++; return n; }
    /** Who the computer asks for names, with commas between them. Sockets of apps are sockets of the computer, so they reach them too. */
    private static native String servers();
    /** interface, up (1/0), SSID hex, BSSID, RSSI, frequency MHz, link speed Mbps; null if this computer has no wireless interface. */
    private static native String[] wifi();
    /** SSID hex, BSSID, frequency MHz, RSSI, capabilities for each network of the last host scan. */
    private static native String[] wifiScan();
    private static native boolean wifiScanTrigger();
    static List<java.net.InetAddress> names() {
        ArrayList<java.net.InetAddress> l = new ArrayList<>();
        for (String s : servers().split(",")) if (!s.isEmpty()) l.add(InetAddresses.parseNumericAddress(s));
        return l;
    }
    static LinkProperties link() {
        LinkProperties l = new LinkProperties();
        l.setInterfaceName("wlan0");
        if (!Misc.online()) return l;
        l.addLinkAddress(new LinkAddress(IP + "/24"));
        l.addRoute(new RouteInfo(new IpPrefix(IP + "/24"), null, "wlan0"));
        l.addRoute(new RouteInfo(new IpPrefix("0.0.0.0/0"), InetAddresses.parseNumericAddress(GATE), "wlan0"));
        l.setDnsServers(names());
        return l;
    }

    public abstract static class Wifi extends IWifiManager.Stub {
        private static boolean perm(String p, String pkg) { return Pm.get().perm(p, pkg) == 0; }
        private static boolean op(int o, String pkg) { int m = Ops.get().mode(o, pkg); return m != android.app.AppOpsManager.MODE_IGNORED && m != android.app.AppOpsManager.MODE_ERRORED; }
        private static boolean locationOn() { String m = Settings.get().get("secure", "location_mode"); return m == null || !m.equals("0"); }
        /** As on Android 11: scan results and the SSID of the connected network need fine location, location on, and its AppOps switches. */
        private static boolean mayLook(String pkg) { return perm(android.Manifest.permission.ACCESS_FINE_LOCATION, pkg) && locationOn() && op(android.app.AppOpsManager.OP_FINE_LOCATION, pkg) && op(android.app.AppOpsManager.OP_WIFI_SCAN, pkg); }
        private static boolean up(String[] w) { return w != null && "1".equals(w[1]); }
        private static boolean connected(String[] w) { return up(w) && !w[2].isEmpty(); }
        public int getWifiEnabledState() { return up(wifi()) ? WifiManager.WIFI_STATE_ENABLED : WifiManager.WIFI_STATE_DISABLED; }
        public WifiInfo getConnectionInfo(String pkg, String feat) {
            WifiInfo i = new WifiInfo();
            String[] w = wifi();
            if (!up(w)) return i;
            if (!connected(w)) { i.setSupplicantState(SupplicantState.DISCONNECTED); return i; }
            i.setSupplicantState(SupplicantState.COMPLETED);
            if (!w[4].isEmpty()) i.setRssi(Integer.parseInt(w[4]));
            if (!w[5].isEmpty()) i.setFrequency(Integer.parseInt(w[5]));
            if (!w[6].isEmpty()) { int s = Integer.parseInt(w[6]); i.setLinkSpeed(s); i.setTxLinkSpeedMbps(s); i.setRxLinkSpeedMbps(s); i.setMaxSupportedTxLinkSpeedMbps(s); i.setMaxSupportedRxLinkSpeedMbps(s); }
            if (Misc.online()) i.setInetAddress(InetAddresses.parseNumericAddress(IP));
            if (mayLook(pkg)) {
                if (!w[3].isEmpty()) i.setBSSID(w[3]);
                i.setSSID(WifiSsid.createFromHex(w[2]));
            } else {
                i.setBSSID(WifiInfo.DEFAULT_MAC_ADDRESS);
            }
            return i;
        }
        public List<ScanResult> getScanResults(String pkg, String feat) {
            ArrayList<ScanResult> l = new ArrayList<>();
            if (!mayLook(pkg) || !up(wifi())) return l;
            String[] f = wifiScan();
            long at = SystemClock.elapsedRealtimeNanos() / 1000;
            for (int k = 0; k + 4 < f.length; k += 5) {
                ScanResult r = new ScanResult();
                r.wifiSsid = WifiSsid.createFromHex(f[k]);
                r.SSID = r.wifiSsid.toString();
                r.BSSID = f[k + 1];
                r.frequency = Integer.parseInt(f[k + 2]);
                r.level = Integer.parseInt(f[k + 3]);
                r.capabilities = f[k + 4] == null ? "" : f[k + 4];
                r.timestamp = at;
                l.add(r);
            }
            return l;
        }
        public boolean startScan(String pkg, String feat) {
            if (!perm(android.Manifest.permission.CHANGE_WIFI_STATE, pkg)) throw new SecurityException("Caller " + pkg + " does not have CHANGE_WIFI_STATE");
            if (!perm(android.Manifest.permission.ACCESS_FINE_LOCATION, pkg)) throw new SecurityException("Caller " + pkg + " does not have ACCESS_FINE_LOCATION");
            if (!locationOn() || !op(android.app.AppOpsManager.OP_FINE_LOCATION, pkg) || !op(android.app.AppOpsManager.OP_WIFI_SCAN, pkg) || !op(android.app.AppOpsManager.OP_CHANGE_WIFI_STATE, pkg)) return false;
            return up(wifi()) && wifiScanTrigger();
        }
        public boolean setWifiEnabled(String pkg, boolean on) {
            if (!perm(android.Manifest.permission.CHANGE_WIFI_STATE, pkg)) throw new SecurityException("Caller " + pkg + " does not have CHANGE_WIFI_STATE");
            if (!op(android.app.AppOpsManager.OP_CHANGE_WIFI_STATE, pkg)) return false;
            return false;
        }
        public int calculateSignalLevel(int rssi) { int n = 0; for (int x : new int[] { -88, -77, -66, -55 }) if (rssi >= x) n++; return n; }
        public DhcpInfo getDhcpInfo() {
            DhcpInfo d = new DhcpInfo();
            if (!connected(wifi()) || !Misc.online()) return d;
            d.ipAddress = number(IP); d.gateway = d.serverAddress = number(GATE); d.netmask = number("255.255.255.0"); d.leaseDuration = 86400;
            for (java.net.InetAddress a : names()) if (a instanceof java.net.Inet4Address) { if (d.dns1 == 0) d.dns1 = number(a.getHostAddress()); else if (d.dns2 == 0) d.dns2 = number(a.getHostAddress()); }
            return d;
        }
        public boolean is5GHzBandSupported() { return wifi() != null; }
        public boolean isScanAlwaysAvailable() { return false; }
        /** Nobody can connect to this device. */
        public int startLocalOnlyHotspot(ILocalOnlyHotspotCallback cb, String pkg, String feat, SoftApConfiguration c) { return WifiManager.LocalOnlyHotspotCallback.ERROR_GENERIC; }
    }

    /** The SIM card of the option --sim: a country, and neither number nor operator. */
    public abstract static class Card extends com.android.internal.telephony.ISub.Stub {
        static boolean in() { return "READY".equals(SystemProperties.get("gsm.sim.state")); }
        private static int id() { return in() ? 1 : SubscriptionManager.INVALID_SUBSCRIPTION_ID; }
        private static List<SubscriptionInfo> all(String pkg) {
            ArrayList<SubscriptionInfo> l = new ArrayList<>();
            if (!in() || Pm.get().perm(android.Manifest.permission.READ_PHONE_STATE, pkg) != 0) return l;
            String n = SystemProperties.get("gsm.sim.operator.numeric"), who = SystemProperties.get("gsm.sim.operator.alpha");
            l.add(new SubscriptionInfo(1, "", 0, who, who, SubscriptionManager.NAME_SOURCE_CARRIER, 0xFF00796B, "", 0, Bitmap.createBitmap(48, 48, Bitmap.Config.ALPHA_8), n.substring(0, 3), n.substring(3), SystemProperties.get("gsm.sim.operator.iso-country"), false, null, ""));
            return l;
        }
        public int getSimStateForSlotIndex(int s) { return s != 0 ? TelephonyManager.SIM_STATE_UNKNOWN : in() ? TelephonyManager.SIM_STATE_LOADED : TelephonyManager.SIM_STATE_ABSENT; }
        public int getDefaultSubId() { return id(); }
        public int getDefaultDataSubId() { return id(); }
        public int getDefaultSmsSubId() { return id(); }
        public int getDefaultVoiceSubId() { return id(); }
        public int getActiveDataSubscriptionId() { return id(); }
        public int getPreferredDataSubscriptionId() { return SubscriptionManager.DEFAULT_SUBSCRIPTION_ID; }
        public int getEnabledSubscriptionId(int slot) { return slot == 0 ? id() : SubscriptionManager.INVALID_SUBSCRIPTION_ID; }
        public int getSlotIndex(int sub) { return in() && sub == 1 ? 0 : SubscriptionManager.INVALID_SIM_SLOT_INDEX; }
        /** There is one phone, whether or not there is a card in it. */
        public int getPhoneId(int sub) { return 0; }
        public int[] getSubId(int slot) { return slot == 0 && in() ? new int[] { 1 } : null; }
        public int[] getActiveSubIdList(boolean seen) { return in() ? new int[] { 1 } : new int[0]; }
        public boolean isActiveSubId(int sub, String pkg, String feat) { return in() && sub == 1; }
        public boolean isSubscriptionEnabled(int sub) { return in() && sub == 1; }
        public int getActiveSubInfoCount(String pkg, String feat) { return all(pkg).size(); }
        public int getActiveSubInfoCountMax() { return 1; }
        public int getAllSubInfoCount(String pkg, String feat) { return all(pkg).size(); }
        public List<SubscriptionInfo> getActiveSubscriptionInfoList(String pkg, String feat) { return all(pkg); }
        public List<SubscriptionInfo> getAllSubInfoList(String pkg, String feat) { return all(pkg); }
        public SubscriptionInfo getActiveSubscriptionInfo(int sub, String pkg, String feat) { for (SubscriptionInfo i : all(pkg)) if (i.getSubscriptionId() == sub) return i; return null; }
        public SubscriptionInfo getActiveSubscriptionInfoForSimSlotIndex(int slot, String pkg, String feat) { for (SubscriptionInfo i : all(pkg)) if (i.getSimSlotIndex() == slot) return i; return null; }
    }

    /** What this app has sent and received since it started. */
    public abstract static class Traffic extends INetworkStatsService.Stub {
        /** Bytes received, packets received, bytes sent, packets sent */
        private static long of(int type) { return type < 0 || type > 3 ? TrafficStats.UNSUPPORTED : Sys.traffic()[type]; }
        public long getTotalStats(int type) { return of(type); }
        public long getUidStats(int uid, int type) { return uid == Pm.UID ? of(type) : TrafficStats.UNSUPPORTED; }
        public long getIfaceStats(String iface, int type) { return "wlan0".equals(iface) ? of(type) : 0; }
        public INetworkStatsSession openSession() { return Sys.implement(Look.class); }
        public INetworkStatsSession openSessionForUsageStats(int flags, String pkg) { return openSession(); }
        public DataUsageRequest registerUsageCallback(String pkg, DataUsageRequest r, Messenger m, IBinder b) { return new DataUsageRequest(1, r.template, r.thresholdInBytes); }

        abstract static class Look extends INetworkStatsSession.Stub {
            private static NetworkStats stats(NetworkTemplate t, long from, long to) {
                NetworkStats s = new NetworkStats(to - from, 1);
                long[] n = Sys.traffic();
                int rule = t == null ? 0 : t.getMatchRule();
                if (rule == NetworkTemplate.MATCH_WIFI || rule == NetworkTemplate.MATCH_WIFI_WILDCARD)
                    s.insertEntry(new NetworkStats.Entry(null, Pm.UID, NetworkStats.SET_DEFAULT, NetworkStats.TAG_NONE, n[0], n[1], n[2], n[3], 0));
                return s;
            }
            private static NetworkStatsHistory history(NetworkTemplate t, long from, long to) {
                NetworkStatsHistory h = new NetworkStatsHistory(android.text.format.DateUtils.HOUR_IN_MILLIS);
                NetworkStats s = stats(t, from, to);
                if (s.size() > 0 && to > from) h.recordData(Math.max(from, to - 3600000), to, s.getValues(0, null));
                return h;
            }
            public NetworkStats getDeviceSummaryForNetwork(NetworkTemplate t, long from, long to) { return stats(t, from, to); }
            public NetworkStats getSummaryForNetwork(NetworkTemplate t, long from, long to) { return stats(t, from, to); }
            public NetworkStats getSummaryForAllUid(NetworkTemplate t, long from, long to, boolean tags) { return stats(t, from, to); }
            public NetworkStatsHistory getHistoryForNetwork(NetworkTemplate t, int fields) { long now = System.currentTimeMillis(); return history(t, now - 3600000, now); }
            public NetworkStatsHistory getHistoryForUid(NetworkTemplate t, int uid, int set, int tag, int fields) { long now = System.currentTimeMillis(); return history(uid == Pm.UID ? t : null, now - 3600000, now); }
            public NetworkStatsHistory getHistoryIntervalForUid(NetworkTemplate t, int uid, int set, int tag, int fields, long from, long to) { return history(uid == Pm.UID ? t : null, from, Math.min(to, System.currentTimeMillis())); }
            public int[] getRelevantUids() { return new int[] { Pm.UID }; }
        }
    }

    /** Services in the same network: an app may announce its own and look for others, and finds none. */
    public abstract static class Near extends INsdManager.Stub {
        /** Answers right here: who asks waits for the answer, maybe on the only thread there is. */
        private static class Desk extends IMessenger.Stub {
            public void send(Message q) {
                Message r = Message.obtain();
                r.arg2 = q.arg2; r.obj = q.obj;
                switch (q.what) {
                    case AsyncChannel.CMD_CHANNEL_FULL_CONNECTION: r.what = AsyncChannel.CMD_CHANNEL_FULLY_CONNECTED; break;
                    case NsdManager.DISCOVER_SERVICES: r.what = NsdManager.DISCOVER_SERVICES_STARTED; break;
                    case NsdManager.STOP_DISCOVERY: r.what = NsdManager.STOP_DISCOVERY_SUCCEEDED; break;
                    case NsdManager.REGISTER_SERVICE: r.what = NsdManager.REGISTER_SERVICE_SUCCEEDED; break;
                    case NsdManager.UNREGISTER_SERVICE: r.what = NsdManager.UNREGISTER_SERVICE_SUCCEEDED; break;
                    case NsdManager.RESOLVE_SERVICE: r.what = NsdManager.RESOLVE_SERVICE_FAILED; r.arg1 = NsdManager.FAILURE_INTERNAL_ERROR; break;
                    default: return;
                }
                try { if (q.replyTo != null) q.replyTo.send(r); } catch (RemoteException e) { }
            }
        }
        private final Messenger m = new Messenger(new Desk());
        public Messenger getMessenger() { return m; }
    }

    /** The network cannot be shared from here. */
    public abstract static class Tether extends ITetheringConnector.Stub {
        public void registerTetheringEventCallback(ITetheringEventCallback c, String pkg) throws RemoteException {
            String[] none = new String[0];
            TetheringCallbackStartedParcel p = new TetheringCallbackStartedParcel();
            p.tetheredClients = new ArrayList<>();
            p.config = new TetheringConfigurationParcel(); p.config.subId = -1;
            p.config.tetherableUsbRegexs = p.config.tetherableWifiRegexs = p.config.tetherableBluetoothRegexs = p.config.legacyDhcpRanges = p.config.defaultIPv4DNS = p.config.provisioningApp = none; p.config.preferredUpstreamIfaceTypes = new int[0];
            p.states = new TetherStatesParcel(); p.states.availableList = p.states.tetheredList = p.states.localOnlyList = p.states.erroredIfaceList = none; p.states.lastErrorList = new int[0];
            c.onCallbackStarted(p);
        }
        private static void no(IIntResultListener l) throws RemoteException { l.onResult(TetheringManager.TETHER_ERROR_UNSUPPORTED); }
        public void isTetheringSupported(String pkg, IIntResultListener l) throws RemoteException { no(l); }
        public void tether(String i, String pkg, IIntResultListener l) throws RemoteException { no(l); }
        public void untether(String i, String pkg, IIntResultListener l) throws RemoteException { no(l); }
        public void setUsbTethering(boolean on, String pkg, IIntResultListener l) throws RemoteException { no(l); }
        public void startTethering(TetheringRequestParcel r, String pkg, IIntResultListener l) throws RemoteException { no(l); }
        public void stopTethering(int type, String pkg, IIntResultListener l) throws RemoteException { no(l); }
        public void stopAllTethering(String pkg, IIntResultListener l) throws RemoteException { no(l); }
    }
}
