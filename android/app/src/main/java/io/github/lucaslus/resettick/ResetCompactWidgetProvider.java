package io.github.lucaslus.resettick;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.os.Build;
import android.os.SystemClock;
import android.view.View;
import android.widget.RemoteViews;

import java.util.List;

/**
 * Compact 2x2 home-screen widget displaying the soonest resetting subscription with a native
 * Chronometer countdown (zero polling) when under 24 hours.
 */
public class ResetCompactWidgetProvider extends AppWidgetProvider {
    private static final int COLOR_READY = Color.parseColor("#10B981");
    private static final int COLOR_SOON = Color.parseColor("#F59E0B");
    private static final int COLOR_MUTED = Color.parseColor("#6B7280");
    private static final long DAY_MS = 24L * 3600L * 1000L;

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        updateIds(context, manager, ids);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        super.onReceive(context, intent);
        String action = intent.getAction();
        if (WidgetData.ACTION_REFRESH.equals(action)
                || WidgetData.ACTION_TICK.equals(action)
                || Intent.ACTION_BOOT_COMPLETED.equals(action)
                || Intent.ACTION_TIME_CHANGED.equals(action)
                || Intent.ACTION_TIMEZONE_CHANGED.equals(action)
                || Intent.ACTION_MY_PACKAGE_REPLACED.equals(action)) {
            WidgetBridge.notifyChanged(context);
        }
    }

    static void updateAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = manager.getAppWidgetIds(new ComponentName(context, ResetCompactWidgetProvider.class));
        if (ids.length > 0) {
            updateIds(context, manager, ids);
        }
    }

    private static void updateIds(Context context, AppWidgetManager manager, int[] ids) {
        long nowMs = System.currentTimeMillis();
        long elapsedNow = SystemClock.elapsedRealtime();
        List<WidgetData.AccountItem> items = WidgetData.loadAccounts(context);
        boolean zh = WidgetData.isChinese();
        int countingColor = context.getColor(R.color.widget_accent);

        for (int id : ids) {
            RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_compact);
            views.setOnClickPendingIntent(R.id.widget_root, WidgetData.openAppIntent(context));
            views.setOnClickPendingIntent(
                    R.id.btn_refresh,
                    WidgetData.refreshBroadcastIntent(context, ResetCompactWidgetProvider.class, 2001)
            );

            if (items.isEmpty()) {
                views.setTextViewText(R.id.tv_name, zh ? "ResetTick" : "ResetTick");
                views.setTextViewText(R.id.tv_badge, zh ? "空" : "Empty");
                views.setTextColor(R.id.tv_badge, COLOR_MUTED);
                views.setViewVisibility(R.id.chronometer, View.GONE);
                views.setViewVisibility(R.id.tv_countdown, View.VISIBLE);
                views.setTextViewText(R.id.tv_countdown, zh ? "未添加账号" : "No accounts");
                views.setTextColor(R.id.tv_countdown, COLOR_MUTED);
                views.setTextViewText(R.id.tv_sub, zh ? "点击打开应用添加" : "Tap to add one");
                views.setProgressBar(R.id.progress_bar, 100, 0, false);
            } else {
                WidgetData.AccountItem item = items.get(0);
                long remMs = item.remainingMs(nowMs);
                views.setTextViewText(R.id.tv_name, item.name);

                if (item.isReady(nowMs)) {
                    views.setTextViewText(R.id.tv_badge, zh ? "已刷新" : "Ready");
                    views.setTextColor(R.id.tv_badge, COLOR_READY);
                    views.setViewVisibility(R.id.chronometer, View.GONE);
                    views.setViewVisibility(R.id.tv_countdown, View.VISIBLE);
                    views.setTextViewText(R.id.tv_countdown, zh ? "已刷新" : "Ready");
                    views.setTextColor(R.id.tv_countdown, COLOR_READY);
                    views.setTextViewText(
                            R.id.tv_sub,
                            (zh ? "周期 " : "Cycle ") + WidgetData.formatCycle(item.cycleSecs)
                    );
                    views.setProgressBar(R.id.progress_bar, 100, 100, false);
                    if (Build.VERSION.SDK_INT >= 31) {
                        views.setColorStateList(R.id.progress_bar, "setProgressTintList", ColorStateList.valueOf(COLOR_READY));
                    }
                } else if (remMs < DAY_MS) {
                    int accent = item.isSoon(nowMs) ? COLOR_SOON : countingColor;
                    views.setTextViewText(
                            R.id.tv_badge,
                            item.isSoon(nowMs) ? (zh ? "即将刷新" : "Soon") : WidgetData.formatCycle(item.cycleSecs)
                    );
                    views.setTextColor(R.id.tv_badge, accent);
                    views.setViewVisibility(R.id.tv_countdown, View.GONE);
                    views.setViewVisibility(R.id.chronometer, View.VISIBLE);
                    views.setChronometerCountDown(R.id.chronometer, true);
                    views.setChronometer(R.id.chronometer, elapsedNow + remMs, null, true);
                    views.setTextColor(R.id.chronometer, accent);
                    views.setTextViewText(
                            R.id.tv_sub,
                            WidgetData.formatResetClock(item.resetAtMs, nowMs) + (zh ? " 刷新" : "")
                    );
                    views.setProgressBar(R.id.progress_bar, 100, item.progressPercent(nowMs), false);
                    if (Build.VERSION.SDK_INT >= 31) {
                        views.setColorStateList(R.id.progress_bar, "setProgressTintList", ColorStateList.valueOf(accent));
                    }
                } else {
                    views.setTextViewText(R.id.tv_badge, WidgetData.formatCycle(item.cycleSecs));
                    views.setTextColor(R.id.tv_badge, countingColor);
                    views.setViewVisibility(R.id.chronometer, View.GONE);
                    views.setViewVisibility(R.id.tv_countdown, View.VISIBLE);
                    views.setTextViewText(R.id.tv_countdown, WidgetData.formatDaysHours(remMs));
                    views.setTextColor(R.id.tv_countdown, countingColor);
                    views.setTextViewText(
                            R.id.tv_sub,
                            WidgetData.formatResetClock(item.resetAtMs, nowMs) + (zh ? " 刷新" : "")
                    );
                    views.setProgressBar(R.id.progress_bar, 100, item.progressPercent(nowMs), false);
                    if (Build.VERSION.SDK_INT >= 31) {
                        views.setColorStateList(R.id.progress_bar, "setProgressTintList", ColorStateList.valueOf(countingColor));
                    }
                }
            }

            manager.updateAppWidget(id, views);
        }
        WidgetData.scheduleNextBoundary(context, items, nowMs);
    }
}
