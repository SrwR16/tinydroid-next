package tinydroid;

import android.hardware.display.DisplayManager;
import android.hardware.display.IVirtualDisplayCallback;
import android.media.projection.*;
import android.os.*;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * Screen capture through MediaProjection: the token service, the consent (Ask.java) and the displays that mirror the screen.
 * A projection is a token of the app that asked for it; a display created with it gets the screen as it is, with windows that forbid pictures black.
 */
public abstract class Screen extends IMediaProjectionManager.Stub {
    static Screen get() { return (Screen) Services.get("media_projection"); }

    private static final List<Projection> live = new ArrayList<>();
    private static final List<IMediaProjectionWatcherCallback> ears = new CopyOnWriteArrayList<>();

    public IMediaProjection createProjection(int uid, String pkg, int type, boolean permanent) { return new Projection(uid, pkg, type, permanent); }
    public boolean hasProjectionPermission(int uid, String pkg) { return false; }
    public boolean isValidMediaProjection(IMediaProjection p) { return valid(p); }
    public MediaProjectionInfo getActiveProjectionInfo() {
        synchronized (Screen.class) { for (int i = live.size() - 1; i >= 0; i--) if (live.get(i).active()) return live.get(i).info(); }
        return null;
    }
    public void addCallback(IMediaProjectionWatcherCallback c) { if (c != null) ears.add(c); }
    public void removeCallback(IMediaProjectionWatcherCallback c) { if (c != null) ears.removeIf(x -> x.asBinder() == c.asBinder()); }
    public void stopActiveProjection() {
        ArrayList<Projection> l;
        synchronized (Screen.class) { l = new ArrayList<>(live); }
        for (Projection p : l) if (p.active()) p.stop();
    }

    /** A token that may make displays of the screen now, and has not stopped. */
    static boolean valid(IMediaProjection p) {
        synchronized (Screen.class) { return p instanceof Projection && live.contains(p) && ((Projection) p).active(); }
    }
    static void started(Projection p) {
        MediaProjectionInfo i = p.info();
        synchronized (Screen.class) { if (!live.contains(p)) live.add(p); }
        for (IMediaProjectionWatcherCallback c : ears) try { c.onStart(i); } catch (RemoteException e) { }
    }
    static void ended(Projection p) {
        boolean had;
        synchronized (Screen.class) { had = live.remove(p); }
        if (!had) return;
        MediaProjectionInfo i = p.info();
        for (IMediaProjectionWatcherCallback c : ears) try { c.onStop(i); } catch (RemoteException e) { }
    }
    static void attach(IMediaProjection p, IVirtualDisplayCallback cb) { if (p instanceof Projection) ((Projection) p).attach(cb); }
    static void forget(IVirtualDisplayCallback cb) {
        ArrayList<Projection> l;
        synchronized (Screen.class) { l = new ArrayList<>(live); }
        for (Projection p : l) p.forget(cb);
    }

    /** The object behind a consent result: one app may see the screen until it stops or somebody stops it for it. */
    public static final class Projection extends IMediaProjection.Stub {
        final int uid, type;
        final String pkg;
        final boolean permanent;
        private final ArrayList<IMediaProjectionCallback> cbs = new ArrayList<>();
        private final ArrayList<IVirtualDisplayCallback> displays = new ArrayList<>();
        private boolean started, stopped;

        Projection(int uid, String pkg, int type, boolean permanent) { this.uid = uid; this.pkg = pkg; this.type = type; this.permanent = permanent; }
        synchronized boolean active() { return started && !stopped; }
        MediaProjectionInfo info() { return new MediaProjectionInfo(pkg, UserHandle.of(0)); }
        synchronized void attach(IVirtualDisplayCallback cb) { if (!stopped && cb != null && !shown(cb.asBinder())) displays.add(cb); }
        synchronized void forget(IVirtualDisplayCallback cb) { if (cb != null) displays.removeIf(x -> x.asBinder() == cb.asBinder()); }
        private boolean shown(IBinder b) { for (IVirtualDisplayCallback x : displays) if (x.asBinder() == b) return true; return false; }
        private boolean heard(IBinder b) { for (IMediaProjectionCallback x : cbs) if (x.asBinder() == b) return true; return false; }

        public void start(IMediaProjectionCallback cb) {
            boolean first = false, late;
            synchronized (this) {
                late = stopped;
                if (!late) {
                    if (cb != null && !heard(cb.asBinder())) cbs.add(cb);
                    if (!started) { started = true; first = true; }
                }
            }
            if (late) { if (cb != null) try { cb.onStop(); } catch (RemoteException e) { } return; }
            if (first) Screen.started(this);
        }
        public void stop() {
            ArrayList<IMediaProjectionCallback> cs;
            ArrayList<IVirtualDisplayCallback> ds;
            synchronized (this) {
                if (stopped) return;
                stopped = true;
                cs = new ArrayList<>(cbs); cbs.clear();
                ds = new ArrayList<>(displays); displays.clear();
            }
            for (IVirtualDisplayCallback cb : ds) Boards.release(cb);
            Screen.ended(this);
            for (IMediaProjectionCallback cb : cs) try { cb.onStop(); } catch (RemoteException e) { }
        }
        public void registerCallback(IMediaProjectionCallback cb) {
            boolean late;
            synchronized (this) { late = stopped; if (!late && cb != null && !heard(cb.asBinder())) cbs.add(cb); }
            if (late && cb != null) try { cb.onStop(); } catch (RemoteException e) { }
        }
        public void unregisterCallback(IMediaProjectionCallback cb) { if (cb != null) synchronized (this) { cbs.removeIf(x -> x.asBinder() == cb.asBinder()); } }
        public boolean canProjectVideo() { return type == MediaProjectionManager.TYPE_SCREEN_CAPTURE || type == MediaProjectionManager.TYPE_MIRRORING; }
        public boolean canProjectSecureVideo() { return false; }
        public boolean canProjectAudio() { return false; }
        public int applyVirtualDisplayFlags(int flags) {
            if (type == MediaProjectionManager.TYPE_SCREEN_CAPTURE || type == MediaProjectionManager.TYPE_MIRRORING) {
                return (flags & ~DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY) | DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR;
            }
            return flags;
        }
    }
}
