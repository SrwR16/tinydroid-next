// Some texts follow Android (Apache-2.0), see NOTICE
package tinydroid;

import android.app.*;
import android.content.IIntentSender;
import android.content.Intent;
import android.content.pm.ParceledListSlice;
import android.os.*;
import android.service.notification.StatusBarNotification;
import android.util.ArrayMap;
import java.io.File;
import java.nio.file.Files;
import java.util.*;

/** Channels for notifications stay with an app, as Android keeps them. Simple records of active notifications are kept across an app switch, with a dot in the status bar and a list below it (Shade). */
public abstract class Notes extends INotificationManager.Stub {
    private ArrayMap<String, NotificationChannel> chans; private ArrayMap<String, NotificationChannelGroup> groups;

    private static File file() { return new File("/data/user_de/0/" + Pm.get().app.packageName, "channels"); }
    private void load() {
        if (chans != null) return;
        chans = new ArrayMap<>(); groups = new ArrayMap<>();
        File f = file();
        if (!f.exists()) return;
        Parcel p = Parcel.obtain();
        try {
            byte[] b = Files.readAllBytes(f.toPath());
            p.unmarshall(b, 0, b.length); p.setDataPosition(0);
            for (NotificationChannelGroup g : p.createTypedArrayList(NotificationChannelGroup.CREATOR)) groups.put(g.getId(), g);
            for (NotificationChannel c : p.createTypedArrayList(NotificationChannel.CREATOR)) chans.put(c.getId(), c);
        } catch (java.io.IOException | RuntimeException e) { chans.clear(); groups.clear(); } finally { p.recycle(); }
    }
    private void save() {
        Parcel p = Parcel.obtain();
        p.writeTypedList(new ArrayList<>(groups.values())); p.writeTypedList(new ArrayList<>(chans.values()));
        Apps.write(file(), p.marshall());
        p.recycle();
    }
    private NotificationChannel find(String id) { load(); NotificationChannel c = chans.get(id); return c == null || c.isDeleted() ? null : c; }
    private ArrayList<NotificationChannel> list() { load(); ArrayList<NotificationChannel> l = new ArrayList<>(); for (NotificationChannel c : chans.values()) if (!c.isDeleted()) l.add(c); return l; }
    private NotificationChannelGroup full(NotificationChannelGroup g) { NotificationChannelGroup r = g.clone(); ArrayList<NotificationChannel> l = new ArrayList<>(); for (NotificationChannel c : list()) if (g.getId().equals(c.getGroup())) l.add(c); r.setChannels(l); return r; }

    public synchronized void createNotificationChannels(String p, ParceledListSlice l) {
        load();
        for (Object o : l.getList()) {
            NotificationChannel c = (NotificationChannel) o, old = chans.get(c.getId());
            if (c.getName() == null || c.getName().length() == 0) throw new IllegalArgumentException();
            if (c.getGroup() != null && !groups.containsKey(c.getGroup())) throw new IllegalArgumentException("NotificationChannelGroup doesn't exist");
            if (c.getImportance() < NotificationManager.IMPORTANCE_NONE || c.getImportance() > NotificationManager.IMPORTANCE_MAX) throw new IllegalArgumentException("Invalid importance level");
            if (old != null) {
                // what the user could have changed stays, even if it had been deleted; the app may only make it quieter
                old.setDeleted(false); old.setName(c.getName().toString()); old.setDescription(c.getDescription());
                if (old.getGroup() == null) old.setGroup(c.getGroup());
                if (old.getUserLockedFields() == 0 && c.getImportance() < old.getImportance()) old.setImportance(c.getImportance());
                continue;
            }
            // a copy: the app may go on changing its own
            Parcel q = Parcel.obtain();
            c.writeToParcel(q, 0); q.setDataPosition(0); c = NotificationChannel.CREATOR.createFromParcel(q); q.recycle();
            c.setBlockable(false); c.unlockFields(c.getUserLockedFields()); c.setOriginalImportance(c.getImportance());
            if (c.getLockscreenVisibility() == Notification.VISIBILITY_PUBLIC) c.setLockscreenVisibility(android.service.notification.NotificationListenerService.Ranking.VISIBILITY_NO_OVERRIDE);
            chans.put(c.getId(), c);
        }
        save();
    }
    public synchronized void createNotificationChannelGroups(String p, ParceledListSlice l) { load(); for (Object o : l.getList()) { NotificationChannelGroup g = (NotificationChannelGroup) o; groups.put(g.getId(), g.clone()); } save(); }
    public synchronized NotificationChannel getNotificationChannel(String p, int user, String q, String id) { return find(id); }
    public synchronized ParceledListSlice getNotificationChannels(String p, String q, int user) { return new ParceledListSlice<>(list()); }
    public synchronized NotificationChannel getConversationNotificationChannel(String p, int user, String q, String id, boolean parent, String talk) { for (NotificationChannel c : list()) if (id.equals(c.getParentChannelId()) && talk != null && talk.equals(c.getConversationId())) return c; return parent ? find(id) : null; }
    public synchronized void deleteNotificationChannel(String p, String id) { NotificationChannel c = find(id); if (c != null) { c.setDeleted(true); save(); } }
    public synchronized NotificationChannelGroup getNotificationChannelGroup(String p, String id) { load(); NotificationChannelGroup g = groups.get(id); return g == null ? null : full(g); }
    public synchronized ParceledListSlice getNotificationChannelGroups(String p) { load(); ArrayList<NotificationChannelGroup> l = new ArrayList<>(); for (NotificationChannelGroup g : groups.values()) l.add(full(g)); return new ParceledListSlice<>(l); }
    public synchronized void deleteNotificationChannelGroup(String p, String id) { load(); if (groups.remove(id) == null) return; for (NotificationChannel c : chans.values()) if (id.equals(c.getGroup())) c.setDeleted(true); save(); }

    public boolean areNotificationsEnabled(String p) { return true; }
    public boolean areNotificationsEnabledForPackage(String p, int uid) { return true; }
    /** 0 would mean that the user has switched them off. */
    public int getPackageImportance(String p) { return NotificationManager.IMPORTANCE_UNSPECIFIED; }
    public NotificationManager.Policy getNotificationPolicy(String p) { return new NotificationManager.Policy(0, 0, 0); }
    public NotificationManager.Policy getConsolidatedNotificationPolicy() { return new NotificationManager.Policy(0, 0, 0); }

    // ---- what is shown ----
    private static final int MOST = 25;
    private static final ArrayList<StatusBarNotification> shown = new ArrayList<>();
    private static final java.util.IdentityHashMap<StatusBarNotification, Rec> meta = new java.util.IdentityHashMap<>();
    private static boolean loaded;
    /** A simple notification that outlives this process: title, text, flags, timeout and a simple content intent. */
    private static final class Rec {
        String pkg, op, tag, channel, title, text, intent, action;
        int id, flags, kind;
        long postTime, expires;
    }
    private static File records() { return new File("/data/system/notifications"); }
    private static String str(CharSequence s) { return s == null ? null : s.toString(); }
    private static String uri(Intent i) {
        if (i == null) return null;
        try { return i.toUri(Intent.URI_INTENT_SCHEME); } catch (RuntimeException e) {
            try { Intent j = new Intent(i); j.replaceExtras((Bundle) null); return j.toUri(Intent.URI_INTENT_SCHEME); } catch (RuntimeException x) { return null; }
        }
    }
    private static void intentOf(Rec r, PendingIntent p) {
        if (p == null) return;
        try {
            IIntentSender t = p.getTarget();
            if (!(t instanceof Am.Pending)) return;
            Am.Pending q = (Am.Pending) t;
            if (q.dead || q.is == null || q.is.length == 0) return;
            Intent i = q.is[q.is.length - 1];
            r.kind = q.type;
            r.action = i.getAction();
            r.intent = uri(i);
        } catch (RuntimeException e) { }
    }
    private static Rec rec(StatusBarNotification s) {
        Rec r = new Rec();
        Notification n = s.getNotification();
        r.pkg = s.getPackageName(); r.op = s.getOpPkg(); r.tag = s.getTag(); r.id = s.getId();
        r.channel = n.getChannelId();
        r.title = n.extras == null ? null : str(n.extras.getCharSequence(Notification.EXTRA_TITLE));
        r.text = n.extras == null ? null : str(n.extras.getCharSequence(Notification.EXTRA_TEXT));
        if (r.text == null && n.extras != null) r.text = str(n.extras.getCharSequence(Notification.EXTRA_BIG_TEXT));
        if (r.title == null && n.tickerText != null) r.title = n.tickerText.toString();
        r.flags = n.flags; r.postTime = s.getPostTime();
        long timeout = n.getTimeoutAfter();
        r.expires = timeout > 0 ? s.getPostTime() + timeout : 0;
        intentOf(r, n.contentIntent);
        return r;
    }
    private static StatusBarNotification build(Rec r) {
        Notification n = new Notification();
        n.when = r.postTime; n.flags = r.flags; n.icon = android.R.drawable.ic_dialog_info; n.tickerText = r.title;
        if (r.title != null) n.extras.putCharSequence(Notification.EXTRA_TITLE, r.title);
        if (r.text != null) n.extras.putCharSequence(Notification.EXTRA_TEXT, r.text);
        if (r.channel != null) {
            n.extras.putString(Notification.EXTRA_CHANNEL_ID, r.channel);
            try { java.lang.reflect.Field f = Notification.class.getDeclaredField("mChannelId"); f.setAccessible(true); f.set(n, r.channel); } catch (Exception e) { }
        }
        if (r.expires > 0) try { java.lang.reflect.Field f = Notification.class.getDeclaredField("mTimeout"); f.setAccessible(true); f.setLong(n, Math.max(0, r.expires - r.postTime)); } catch (Exception e) { }
        return new StatusBarNotification(r.pkg, r.op, r.id, r.tag, Pm.UID, android.os.Process.myPid(), n, new UserHandle(0), null, r.postTime);
    }
    /** Foreground service notifications end with the process of their app, so only the others are kept. */
    private static void saveLocked() {
        Parcel p = Parcel.obtain();
        try {
            int n = 0;
            for (StatusBarNotification s : shown) if ((s.getNotification().flags & Notification.FLAG_FOREGROUND_SERVICE) == 0) n++;
            p.writeInt(1); p.writeInt(n);
            for (StatusBarNotification s : shown) {
                if ((s.getNotification().flags & Notification.FLAG_FOREGROUND_SERVICE) != 0) continue;
                Rec r = meta.get(s);
                if (r == null) { r = rec(s); meta.put(s, r); }
                r.flags = s.getNotification().flags;
                p.writeString(r.pkg); p.writeString(r.op); p.writeString(r.tag); p.writeInt(r.id);
                p.writeString(r.channel); p.writeString(r.title); p.writeString(r.text);
                p.writeInt(r.flags); p.writeLong(r.postTime); p.writeLong(r.expires);
                p.writeInt(r.kind); p.writeString(r.intent); p.writeString(r.action);
            }
            Apps.write(records(), p.marshall());
        } finally { p.recycle(); }
    }
    private static void loadLocked() {
        File f = records();
        if (!f.exists()) return;
        Parcel p = Parcel.obtain();
        try {
            byte[] b = Files.readAllBytes(f.toPath());
            p.unmarshall(b, 0, b.length); p.setDataPosition(0);
            if (p.readInt() != 1) return;
            int n = p.readInt();
            long now = System.currentTimeMillis();
            boolean pruned = false;
            for (int k = 0; k < n && k < MOST; k++) {
                Rec r = new Rec();
                r.pkg = p.readString(); r.op = p.readString(); r.tag = p.readString(); r.id = p.readInt();
                r.channel = p.readString(); r.title = p.readString(); r.text = p.readString();
                r.flags = p.readInt(); r.postTime = p.readLong(); r.expires = p.readLong();
                r.kind = p.readInt(); r.intent = p.readString(); r.action = p.readString();
                if (r.expires > 0 && r.expires <= now) { pruned = true; continue; }
                StatusBarNotification s = build(r);
                shown.add(s); meta.put(s, r);
                if (r.expires > 0 && Boot.looper != null) new Handler(Boot.looper).postDelayed(() -> gone(s), r.expires - now);
            }
            if (pruned) saveLocked();
        } catch (java.io.IOException | RuntimeException e) {
            android.util.Log.w("tinydroid", "notifications: " + e);
            shown.clear(); meta.clear();
        } finally { p.recycle(); }
    }
    private static void ensure() { synchronized (shown) { if (loaded) return; loaded = true; loadLocked(); } }
    /** Read the notifications that were there when the app was left. */
    static void restore() { synchronized (shown) { if (loaded) return; loaded = true; loadLocked(); } changed(); }
    static List<StatusBarNotification> shown() { ensure(); synchronized (shown) { return new ArrayList<>(shown); } }
    /** A simple content intent kept across a process switch, when there is no live one. */
    static Intent intent(StatusBarNotification s) {
        Rec r;
        synchronized (shown) { r = meta.get(s); }
        if (r == null || r.intent == null) return null;
        try { Intent i = Intent.parseUri(r.intent, Intent.URI_INTENT_SCHEME); i.setAction(r.action); return i; } catch (Exception e) { return null; }
    }
    static int kind(StatusBarNotification s) { synchronized (shown) { Rec r = meta.get(s); return r == null ? ActivityManager.INTENT_SENDER_ACTIVITY : r.kind; } }
    private static int find(int id, String tag) { for (int i = 0; i < shown.size(); i++) if (shown.get(i).getId() == id && Objects.equals(shown.get(i).getTag(), tag)) return i; return -1; }
    private static void changed() { int n; synchronized (shown) { n = shown.size(); } Sys.host("notes " + n); new Handler(Boot.looper).post(Shade::changed); }
    static void gone(StatusBarNotification s) { synchronized (shown) { if (!shown.remove(s)) return; meta.remove(s); saveLocked(); } changed(); }
    /** From the runtime: somebody has pulled at the status bar */
    static void open(String s) { Shade.open(); }
    /** `flags`: what the notification is besides, one of a service in the foreground */
    static void put(String pkg, String op, String tag, int id, Notification n, int flags) {
        ensure();
        NotificationChannel c = ((Notes) Services.get("notification")).channel(n.getChannelId());
        int target = Pm.get().app.applicationInfo.targetSdkVersion;
        if (c == null && target >= 26 && (flags & Notification.FLAG_FOREGROUND_SERVICE) == 0) { android.util.Log.e("NotificationService", "No Channel found for pkg=" + pkg + ", channelId=" + n.getChannelId() + ", id=" + id + ", tag=" + tag + ", opPkg=" + op); return; }
        if (c != null && c.getImportance() == NotificationManager.IMPORTANCE_NONE) return;
        n.flags = n.flags & ~Notification.FLAG_FOREGROUND_SERVICE | flags;
        StatusBarNotification s = new StatusBarNotification(pkg, op, id, tag, Pm.UID, android.os.Process.myPid(), n.clone(), new UserHandle(0), null, System.currentTimeMillis());
        synchronized (shown) {
            int i = find(id, tag);
            // an update of the one for a service still belongs to it
            if (i >= 0) { StatusBarNotification old = shown.get(i); s.getNotification().flags |= old.getNotification().flags & Notification.FLAG_FOREGROUND_SERVICE; shown.set(i, s); meta.remove(old); }
            else if (shown.size() >= MOST) { android.util.Log.e("NotificationService", "Package has already posted " + MOST + " notifications.  Not showing more.  package=" + pkg); return; }
            else shown.add(s);
            meta.put(s, rec(s));
            saveLocked();
        }
        changed();
        if (s.getNotification().getTimeoutAfter() > 0) new Handler(Boot.looper).postDelayed(() -> gone(s), s.getNotification().getTimeoutAfter());
    }
    /** `all`: also one that belongs to a service in the foreground, which the app itself cannot take away */
    static void remove(String tag, int id, boolean all) { synchronized (shown) { int i = find(id, tag); if (i < 0 || !all && (shown.get(i).getNotification().flags & Notification.FLAG_FOREGROUND_SERVICE) != 0) return; meta.remove(shown.remove(i)); saveLocked(); } changed(); }
    /** The service is no longer in the foreground, and its notification stays */
    static void release(int id) { synchronized (shown) { int i = find(id, null); if (i >= 0) { shown.get(i).getNotification().flags &= ~Notification.FLAG_FOREGROUND_SERVICE; saveLocked(); } } }
    private synchronized NotificationChannel channel(String id) { return id == null ? null : find(id); }
    public void enqueueNotificationWithTag(String pkg, String op, String tag, int id, Notification n, int user) { put(pkg, op, tag, id, n, 0); }
    public void cancelNotificationWithTag(String pkg, String op, String tag, int id, int user) { remove(tag, id, false); }
    public void cancelAllNotifications(String pkg, int user) {
        boolean any = false;
        synchronized (shown) { for (int i = shown.size() - 1; i >= 0; i--) { StatusBarNotification s = shown.get(i); if ((s.getNotification().flags & Notification.FLAG_FOREGROUND_SERVICE) == 0) { shown.remove(i); meta.remove(s); any = true; } } if (any) saveLocked(); }
        if (any) changed();
    }
    public ParceledListSlice getAppActiveNotifications(String pkg, int user) { ArrayList<StatusBarNotification> l = new ArrayList<>(); for (StatusBarNotification s : shown()) if (Objects.equals(s.getPackageName(), pkg)) l.add(s.clone()); return new ParceledListSlice<>(l); }

    // ---- toasts: one after the other, as on a phone ----
    private static class Bread { IBinder t; int dur; Runnable show, hide; }
    private final ArrayList<Bread> toasts = new ArrayList<>();
    private void toast(IBinder t, int dur, Runnable show, Runnable hide) {
        Bread b = new Bread();
        synchronized (toasts) {
            for (Bread x : toasts) if (x.t == t) { x.dur = dur; x.show = show; x.hide = hide; return; }
            if (toasts.size() >= 50) return;
            b.t = t; b.dur = dur; b.show = show; b.hide = hide;
            toasts.add(b);
            if (toasts.size() > 1) return;
        }
        rise(b);
    }
    private void rise(Bread b) { b.show.run(); new Handler(Boot.looper).postDelayed(() -> over(b), b.dur == 1 ? 3500 : 2000); }
    private void over(Bread b) {
        Bread next = null;
        synchronized (toasts) {
            int i = toasts.indexOf(b);
            if (i < 0) return;
            toasts.remove(i);
            if (i > 0) return;
            if (!toasts.isEmpty()) next = toasts.get(0);
        }
        b.hide.run();
        if (next != null) rise(next);
    }
    public void cancelToast(String pkg, IBinder t) { Bread b = null; synchronized (toasts) { for (Bread x : toasts) if (x.t == t) b = x; } if (b != null) over(b); }
    public void enqueueToast(String pkg, IBinder t, ITransientNotification cb, int dur, int disp) {
        toast(t, dur, () -> { try { cb.show(new Binder()); } catch (RemoteException e) { } }, () -> { try { cb.hide(); } catch (RemoteException e) { } });
    }
    public void enqueueTextToast(String pkg, IBinder t, CharSequence text, int dur, int disp, ITransientNotificationCallback cb) {
        toast(t, dur, () -> { Sys.host("toast " + (dur == 1 ? 3500 : 2000) + " " + text); if (cb != null) try { cb.onToastShown(); } catch (RemoteException e) { } }, () -> { Sys.host("toast 0 "); if (cb != null) try { cb.onToastHidden(); } catch (RemoteException e) { } });
    }
}
