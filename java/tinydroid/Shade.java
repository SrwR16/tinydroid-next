package tinydroid;

import android.app.*;
import android.content.*;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.*;
import android.service.notification.StatusBarNotification;
import android.util.Log;
import android.view.*;
import android.widget.*;
import java.util.List;
import java.util.Objects;

import static tinydroid.Sys.tr;

/** The notifications of the app, pulled down from the status bar (core/src/machine.rs). A window and not an activity: what lies below goes on, as on a phone. */
final class Shade {
    private static Shade now;
    private final Context c = new ContextThemeWrapper(Boot.thread.getApplication(), android.R.style.Theme_DeviceDefault_Light);
    private final WindowManager w = c.getSystemService(WindowManager.class);
    private final LinearLayout l = new LinearLayout(c);
    private final FrameLayout all = new FrameLayout(c) {
        @Override public boolean dispatchKeyEvent(KeyEvent e) { if (e.getKeyCode() == KeyEvent.KEYCODE_BACK) { if (e.getAction() == KeyEvent.ACTION_UP) shut(); return true; } return super.dispatchKeyEvent(e); }
    };
    private int dp(float v) { return Math.round(v * c.getResources().getDisplayMetrics().density); }

    static void open() { if (now != null) { shut(); return; } if (Notes.shown().isEmpty()) return; now = new Shade(); }
    static void shut() { Shade s = now; now = null; if (s != null) s.w.removeView(s.all); }
    /** Some have come or gone */
    static void changed() { if (now == null) return; if (Notes.shown().isEmpty()) shut(); else now.fill(); }

    private Shade() {
        all.setBackgroundColor(0x99000000);
        all.setOnClickListener(v -> shut());
        l.setOrientation(LinearLayout.VERTICAL); l.setPadding(dp(8), dp(28), dp(8), dp(16));
        ScrollView s = new ScrollView(c);
        s.addView(l);
        all.addView(s, new FrameLayout.LayoutParams(-1, -2));
        fill();
        WindowManager.LayoutParams p = new WindowManager.LayoutParams(-1, -1, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN | WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS, PixelFormat.TRANSLUCENT);
        p.setTitle("Shade");
        w.addView(all, p);
    }
    private void fill() {
        l.removeAllViews();
        List<StatusBarNotification> n = Notes.shown();
        boolean clear = false;
        // the newest one comes first
        for (int i = n.size() - 1; i >= 0; i--) {
            StatusBarNotification s = n.get(i);
            clear |= s.isClearable();
            FrameLayout f = new FrameLayout(c);
            GradientDrawable g = new GradientDrawable(); g.setColor(Color.WHITE); g.setCornerRadius(dp(14));
            f.setBackground(g); f.setClipToOutline(true);
            f.setForeground(new RippleDrawable(ColorStateList.valueOf(0x22000000), null, new ColorDrawable(-1)));
            Notification note = s.getNotification();
            View view = null;
            if (Objects.equals(s.getPackageName(), c.getPackageName())) try {
                RemoteViews r = look(note);
                // a view from another app cannot be inflated with the resources here
                if (r != null && r.getPackage() != null && !r.getPackage().equals(c.getPackageName())) r = null;
                if (r != null) view = r.apply(c, f, (v, p, res) -> act(v, p, res));
            } catch (RuntimeException e) { Log.w("tinydroid", "notification: " + e); }
            if (view == null) view = plain(note);
            f.addView(view);
            f.setOnClickListener(v -> tap(s));
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.bottomMargin = dp(8);
            l.addView(f, p);
        }
        if (!clear) return;
        TextView t = new TextView(c);
        t.setText(tr("Clear all")); t.setTextColor(Color.WHITE); t.setTextSize(14); t.setPadding(dp(16), dp(10), dp(16), dp(10)); t.setTypeface(Typeface.create("sans-serif-medium", 0));
        t.setOnClickListener(v -> { for (StatusBarNotification s : Notes.shown()) if (s.isClearable()) { Notes.gone(s); send(s.getNotification().deleteIntent, null); } shut(); });
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2); p.gravity = Gravity.END;
        l.addView(t, p);
    }
    /** What the app has made itself, or what the platform makes out of title, text, style and buttons */
    private RemoteViews look(Notification n) {
        Notification.Builder b = Notification.Builder.recoverBuilder(c, n);
        RemoteViews r = n.bigContentView != null ? n.bigContentView : b.createBigContentView();
        return r != null ? r : n.contentView != null ? n.contentView : b.createContentView();
    }
    /** What a notification says without its own views, for one from another app or when its views cannot be used. */
    private View plain(Notification n) {
        LinearLayout v = new LinearLayout(c);
        v.setOrientation(LinearLayout.VERTICAL); v.setPadding(dp(16), dp(14), dp(16), dp(14));
        CharSequence title = n.extras == null ? null : n.extras.getCharSequence(Notification.EXTRA_TITLE);
        CharSequence text = n.extras == null ? null : n.extras.getCharSequence(Notification.EXTRA_TEXT);
        if (text == null && n.extras != null) text = n.extras.getCharSequence(Notification.EXTRA_BIG_TEXT);
        if (title == null) title = n.tickerText;
        if (title != null) {
            TextView t = new TextView(c); t.setText(title); t.setTextColor(0xff17233d); t.setTextSize(16); t.setTypeface(Typeface.create("sans-serif-medium", 0));
            v.addView(t);
        }
        if (text != null) {
            TextView t = new TextView(c); t.setText(text); t.setTextColor(0xff4a5a78); t.setTextSize(14);
            v.addView(t);
        }
        return v;
    }
    private void tap(StatusBarNotification s) {
        Notification n = s.getNotification();
        Intent simple = Notes.intent(s);
        if (n.contentIntent == null && simple == null) return;
        shut();
        if (n.contentIntent != null) send(n.contentIntent, null);
        else click(simple, Notes.kind(s));
        if ((n.flags & Notification.FLAG_AUTO_CANCEL) != 0) Notes.gone(s);
    }
    private void click(Intent i, int kind) {
        if (i == null) return;
        try {
            if (kind == ActivityManager.INTENT_SENDER_BROADCAST) c.sendBroadcast(i);
            else if (kind == ActivityManager.INTENT_SENDER_SERVICE || kind == ActivityManager.INTENT_SENDER_FOREGROUND_SERVICE) c.startService(i);
            else c.startActivity(new Intent(i).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (RuntimeException e) { Log.w("tinydroid", "notification: " + e); }
    }
    private void send(PendingIntent p, Intent more) { if (p != null) try { p.send(c, 0, more); } catch (PendingIntent.CanceledException e) { Log.w("tinydroid", "notification: " + e); } }
    /** A button. One that wants an answer gets a line to write it. */
    private boolean act(View v, PendingIntent p, RemoteViews.RemoteResponse r) {
        Object o = v.getTag(com.android.internal.R.id.remote_input_tag);
        RemoteInput[] want = o instanceof RemoteInput[] ? (RemoteInput[]) o : null;
        RemoteInput free = null;
        if (want != null) for (RemoteInput i : want) if (i.getAllowFreeFormInput()) free = i;
        if (free == null) { if (p.isActivity()) shut(); return RemoteViews.startPendingIntent(v, p, r.getLaunchOptions(v)); }
        RemoteInput in = free;
        LinearLayout line = new LinearLayout(c);
        EditText e = new EditText(c);
        e.setSingleLine(); e.setHint(in.getLabel()); line.addView(e, new LinearLayout.LayoutParams(0, -2, 1));
        Button b = new Button(c, null, android.R.attr.borderlessButtonStyle);
        b.setText(tr("Send")); line.addView(b);
        b.setOnClickListener(x -> { Bundle a = new Bundle(); a.putCharSequence(in.getResultKey(), e.getText().toString()); Intent i = new Intent(); RemoteInput.addResultsToIntent(want, i, a); send(p, i); fill(); });
        ViewGroup f = null;
        for (ViewParent q = v.getParent(); q != l && q instanceof ViewGroup; q = q.getParent()) f = (ViewGroup) q;
        line.setBackgroundColor(Color.WHITE); line.setPadding(dp(12), 0, dp(4), 0); line.setClickable(true);
        f.addView(line, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));
        e.requestFocus();
        return true;
    }
}
