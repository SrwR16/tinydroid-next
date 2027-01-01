package tinydroid;

import android.graphics.Rect;
import android.hardware.display.*;
import android.os.RemoteException;
import android.view.*;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * Displays that an app makes for itself (DisplayManager.createVirtualDisplay). All that it puts on one becomes a picture in the surface that it has brought: the texture of a toolkit
 * that draws everything by itself and has maps and web pages in between, a reader, an encoder. Nobody sees or touches these windows, so the window manager keeps them apart from
 * the others: they never have the focus, and no bar lies above them. What is on the screen comes into no such picture: that takes a consent which nobody gives here (Ask.java).
 */
final class Boards {
    static final class Board {
        final int id, flags; final String name; final IVirtualDisplayCallback cb; final boolean mirror; int w, h, dpi; /* without a surface it is switched off */ boolean on; /* null: it has gone */ SurfaceControl sc; Surface surface;
        Board(int id, VirtualDisplayConfig c, IVirtualDisplayCallback cb, int flags, boolean mirror) { this.id = id; this.cb = cb; this.flags = flags; this.mirror = mirror; name = c.getName(); w = c.getWidth(); h = c.getHeight(); dpi = c.getDensityDpi(); surface = c.getSurface(); on = surface != null; }
        Rect all() { return new Rect(0, 0, w, h); }
    }
    private static final List<Board> all = new CopyOnWriteArrayList<>();
    static final List<Wm.Win> wins = new CopyOnWriteArrayList<>();
    private static int last;

    /** From now on what lies on this one goes there (core/src/fw/view.rs `boards`), or nowhere. `mirror`: the screen goes there, with windows that forbid pictures black. */
    private static native void into(SurfaceControl board, Surface to, boolean mirror);

    static Board of(int id) { for (Board b : all) if (b.id == id) return b; return null; }
    private static Board of(IVirtualDisplayCallback cb) { for (Board b : all) if (b.cb.asBinder() == cb.asBinder()) return b; return null; }
    /** The screen, and these */
    static int[] ids() { int[] r = new int[1]; for (Board b : all) { r = java.util.Arrays.copyOf(r, r.length + 1); r[r.length - 1] = b.id; } return r; }

    static synchronized int make(VirtualDisplayConfig c, IVirtualDisplayCallback cb, android.media.projection.IMediaProjection token) {
        boolean valid = token != null && Screen.valid(token), shows;
        int f = c.getFlags();
        if (token != null && !valid) throw new SecurityException("Media projection is not valid");
        if (valid) try { f = token.applyVirtualDisplayFlags(f); } catch (RemoteException e) { throw new SecurityException("Media projection is not valid"); }
        // one that everybody may see shows the screen as long as it has nothing of its own, unless it says that it does not want that
        shows = (f & (DisplayManager.VIRTUAL_DISPLAY_FLAG_PUBLIC | DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR)) != 0 && (f & DisplayManager.VIRTUAL_DISPLAY_FLAG_OWN_CONTENT_ONLY) == 0;
        if (!valid && (shows || (f & DisplayManager.VIRTUAL_DISPLAY_FLAG_SECURE) != 0)) throw new SecurityException("Requires CAPTURE_VIDEO_OUTPUT or CAPTURE_SECURE_VIDEO_OUTPUT permission, or an appropriate MediaProjection token in order to create a screen sharing virtual display.");
        boolean mirror = valid && shows;
        Board b = new Board(++last, c, cb, f, mirror);
        b.sc = new SurfaceControl.Builder(Wm.get().ss).setName(b.name).setBufferSize(b.w, b.h).setHidden(false).build();
        into(b.sc, b.surface, mirror);
        all.add(b);
        if (valid) Screen.attach(token, cb);
        Misc.Display.tell(b.id, DisplayManagerGlobal.EVENT_DISPLAY_ADDED);
        try { cb.onResumed(); } catch (RemoteException e) { }
        return b.id;
    }
    static synchronized void resize(IVirtualDisplayCallback cb, int w, int h, int dpi) {
        Board b = of(cb);
        if (b == null || b.w == w && b.h == h && b.dpi == dpi) return;
        b.w = w; b.h = h; b.dpi = dpi;
        try (SurfaceControl.Transaction t = new SurfaceControl.Transaction()) { t.setBufferSize(b.sc, w, h).apply(); }
        into(b.sc, b.surface, b.mirror);
        Misc.Display.tell(b.id, DisplayManagerGlobal.EVENT_DISPLAY_CHANGED);
        for (Wm.Win v : wins) if (v.on == b) Wm.get().moved(v, v.shown(), Boot.config());
    }
    static synchronized void surface(IVirtualDisplayCallback cb, Surface s) {
        Board b = of(cb);
        if (b == null) return;
        b.surface = s;
        into(b.sc, s, b.mirror);
        if (b.on == (s != null)) return;
        b.on = s != null;
        Misc.Display.tell(b.id, DisplayManagerGlobal.EVENT_DISPLAY_CHANGED);
    }
    /** A window that is still there lies nowhere from now on, until the app takes it away. */
    static synchronized void release(IVirtualDisplayCallback cb) {
        Board b = of(cb);
        if (b == null) return;
        all.remove(b);
        Screen.forget(cb);
        for (Wm.Win v : wins) if (v.on == b) Wm.bare(v);
        b.sc.release();
        b.sc = null;
        Misc.Display.tell(b.id, DisplayManagerGlobal.EVENT_DISPLAY_REMOVED);
        try { cb.onStopped(); } catch (RemoteException e) { }
    }
    static DisplayInfo info(int id) {
        Board b = of(id);
        if (b == null) return null;
        String pkg = Pm.get().app.packageName;
        DisplayInfo i = Misc.Display.sized(id, b.w, b.h, b.dpi);
        i.type = Display.TYPE_VIRTUAL; i.name = b.name; i.uniqueId = "virtual:" + pkg + "," + Pm.UID + "," + b.name + "," + id; i.ownerUid = Pm.UID; i.ownerPackageName = pkg;
        i.flags = ((b.flags & DisplayManager.VIRTUAL_DISPLAY_FLAG_PUBLIC) == 0 ? Display.FLAG_PRIVATE : 0) | ((b.flags & DisplayManager.VIRTUAL_DISPLAY_FLAG_PRESENTATION) != 0 ? Display.FLAG_PRESENTATION : 0);
        i.state = b.on ? Display.STATE_ON : Display.STATE_OFF;
        i.supportedModes = new Display.Mode[] { new Display.Mode(1, b.w, b.h, 60) };
        i.presentationDeadlineNanos = 1000000000 / 60;
        return i;
    }
}
