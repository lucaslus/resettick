package io.github.lucaslus.resettick;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.Comparator;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * Shared JSON reader, formatting helpers, and alarm scheduler for Android widgets.
 */
final class WidgetData {
    static final String DATA_FILE_NAME = "accounts.json";
    static final String ACTION_REFRESH = "io.github.lucaslus.resettick.ACTION_WIDGET_REFRESH";
    static final String ACTION_TICK = "io.github.lucaslus.resettick.ACTION_WIDGET_TICK";
    private static final int ALARM_REQUEST_CODE = 4201;

    static final class AccountItem {
        final String id;
        final String name;
        final long resetAtMs;
        final long cycleSecs;

        AccountItem(String id, String name, long resetAtMs, long cycleSecs) {
            this.id = id;
            this.name = name;
            this.resetAtMs = resetAtMs;
            this.cycleSecs = Math.max(60L, cycleSecs);
        }

        long remainingMs(long nowMs) {
            return resetAtMs - nowMs;
        }

        boolean isReady(long nowMs) {
            return resetAtMs <= nowMs;
        }

        boolean isSoon(long nowMs) {
            long rem = remainingMs(nowMs);
            return rem > 0L && rem <= 30L * 60L * 1000L;
        }

        int progressPercent(long nowMs) {
            long rem = remainingMs(nowMs);
            if (rem <= 0L) {
                return 100;
            }
            double cycleMs = cycleSecs * 1000.0;
            int pct = (int) Math.round((rem / cycleMs) * 100.0);
            return Math.max(2, Math.min(100, pct));
        }
    }

    private WidgetData() {}

    static boolean isChinese() {
        return Locale.getDefault().getLanguage().toLowerCase(Locale.ROOT).startsWith("zh");
    }

    static List<AccountItem> loadAccounts(Context context) {
        File file = new File(context.getFilesDir(), DATA_FILE_NAME);
        if (!file.exists()) {
            return Collections.emptyList();
        }
        try (FileInputStream in = new FileInputStream(file);
             ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buf = new byte[4096];
            int n;
            while ((n = in.read(buf)) >= 0) {
                out.write(buf, 0, n);
            }
            String raw = new String(out.toByteArray(), StandardCharsets.UTF_8);
            JSONObject root = new JSONObject(raw);
            JSONArray arr = root.optJSONArray("accounts");
            if (arr == null) {
                return Collections.emptyList();
            }
            List<AccountItem> items = new ArrayList<>(arr.length());
            for (int i = 0; i < arr.length(); i++) {
                JSONObject obj = arr.optJSONObject(i);
                if (obj == null) {
                    continue;
                }
                String id = obj.optString("id", String.valueOf(i));
                String name = obj.optString("name", "Subscription");
                long resetAtMs = obj.optLong("reset_at_ms", 0L);
                long cycleSecs = obj.optLong("cycle_secs", 3600L);
                items.add(new AccountItem(id, name, resetAtMs, cycleSecs));
            }
            items.sort(Comparator
                    .comparingLong((AccountItem a) -> a.resetAtMs)
                    .thenComparing(a -> a.name.toLowerCase(Locale.ROOT)));
            return items;
        } catch (Exception ignored) {
            return Collections.emptyList();
        }
    }

    static String formatDaysHours(long remainingMs) {
        long totalSecs = Math.max(0L, (remainingMs + 999L) / 1000L);
        long days = totalSecs / 86400L;
        long hours = (totalSecs % 86400L) / 3600L;
        long mins = (totalSecs % 3600L) / 60L;
        if (days > 0L) {
            return String.format(Locale.US, "%dd %02dh %02dm", days, hours, mins);
        }
        return String.format(Locale.US, "%02dh %02dm", hours, mins);
    }

    static String formatCycle(long cycleSecs) {
        long days = cycleSecs / 86400L;
        long hours = (cycleSecs % 86400L) / 3600L;
        long mins = (cycleSecs % 3600L) / 60L;
        if (days > 0L && hours == 0L) {
            return days + "d";
        }
        if (days > 0L) {
            return days + "d " + hours + "h";
        }
        if (hours > 0L && mins == 0L) {
            return hours + "h";
        }
        if (hours > 0L) {
            return hours + "h " + mins + "m";
        }
        return Math.max(1L, mins) + "m";
    }

    static String formatResetClock(long targetMs, long nowMs) {
        boolean zh = isChinese();
        Calendar now = Calendar.getInstance();
        now.setTimeInMillis(nowMs);
        Calendar target = Calendar.getInstance();
        target.setTimeInMillis(targetMs);

        SimpleDateFormat hm = new SimpleDateFormat("HH:mm", Locale.getDefault());
        String timeStr = hm.format(new Date(targetMs));

        int dayDiff = dayKey(target) - dayKey(now);
        if (dayDiff == 0) {
            return (zh ? "今天 " : "Today ") + timeStr;
        }
        if (dayDiff == 1) {
            return (zh ? "明天 " : "Tomorrow ") + timeStr;
        }
        if (target.get(Calendar.YEAR) == now.get(Calendar.YEAR)) {
            String pattern = zh ? "M月d日 HH:mm" : "MM/dd HH:mm";
            return new SimpleDateFormat(pattern, Locale.getDefault()).format(new Date(targetMs));
        }
        return new SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.getDefault()).format(new Date(targetMs));
    }

    private static int dayKey(Calendar cal) {
        return cal.get(Calendar.YEAR) * 366 + cal.get(Calendar.DAY_OF_YEAR);
    }

    static PendingIntent openAppIntent(Context context) {
        Intent launch = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (launch == null) {
            launch = new Intent();
            launch.setClassName(context.getPackageName(), "dev.cpui.CpuiActivity");
        }
        launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        return PendingIntent.getActivity(context, 1001, launch, flags);
    }

    static PendingIntent refreshBroadcastIntent(Context context, Class<?> receiverClass, int requestCode) {
        Intent intent = new Intent(context, receiverClass);
        intent.setAction(ACTION_REFRESH);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        return PendingIntent.getBroadcast(context, requestCode, intent, flags);
    }

    /**
     * Schedules an inexact wakeup at the next reset boundary or soon-threshold crossing so
     * widgets transition to "Ready" / "Soon" without needing the app open or special permissions.
     */
    static void scheduleNextBoundary(Context context, List<AccountItem> items, long nowMs) {
        AlarmManager alarms = (AlarmManager) context.getSystemService(Context.ALARM_SERVICE);
        if (alarms == null) {
            return;
        }
        Intent intent = new Intent(context, ResetCompactWidgetProvider.class);
        intent.setAction(ACTION_TICK);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        PendingIntent pending = PendingIntent.getBroadcast(context, ALARM_REQUEST_CODE, intent, flags);

        long nextTrigger = Long.MAX_VALUE;
        for (AccountItem item : items) {
            long rem = item.remainingMs(nowMs);
            if (rem <= 0L) {
                continue;
            }
            // Wake when crossing into <=24h (switch to live Chronometer), <=30m (Soon), or 0 (Ready).
            long[] offsets = {0L, 30L * 60L * 1000L, 24L * 3600L * 1000L};
            for (long offset : offsets) {
                long candidate = item.resetAtMs - offset;
                if (candidate > nowMs + 1000L && candidate < nextTrigger) {
                    nextTrigger = candidate;
                }
            }
        }

        if (nextTrigger == Long.MAX_VALUE) {
            alarms.cancel(pending);
            return;
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.KITKAT) {
            alarms.setWindow(AlarmManager.RTC, nextTrigger, 60_000L, pending);
        } else {
            alarms.set(AlarmManager.RTC, nextTrigger, pending);
        }
    }
}
