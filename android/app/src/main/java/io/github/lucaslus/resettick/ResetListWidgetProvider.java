package io.github.lucaslus.resettick;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.os.SystemClock;
import android.view.View;
import android.widget.RemoteViews;

import java.util.List;

/**
 * Medium 4x2 home-screen widget displaying up to 3 soonest resetting subscriptions with live
 * per-row countdown timers.
 */
public class ResetListWidgetProvider extends AppWidgetProvider {
    private static final int COLOR_READY = Color.parseColor("#10B981");
    private static final int COLOR_SOON = Color.parseColor("#F59E0B");
    private static final int COLOR_MUTED = Color.parseColor("#6B7280");
    private static final long DAY_MS = 24L * 3600L * 1000L;

    private static final int[] ROW_IDS = {R.id.row_1, R.id.row_2, R.id.row_3};
    private static final int[] NAME_IDS = {R.id.row_1_name, R.id.row_2_name, R.id.row_3_name};
    private static final int[] CLOCK_IDS = {R.id.row_1_clock, R.id.row_2_clock, R.id.row_3_clock};
    private static final int[] CHRONO_IDS = {R.id.row_1_chrono, R.id.row_2_chrono, R.id.row_3_chrono};
    private static final int[] TEXT_IDS = {R.id.row_1_text, R.id.row_2_text, R.id.row_3_text};

    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        updateIds(context, manager, ids);
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        super.onReceive(context, intent);
        if (WidgetData.ACTION_REFRESH.equals(intent.getAction())) {
            WidgetBridge.notifyChanged(context);
        }
    }

    static void updateAll(Context context) {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        int[] ids = manager.getAppWidgetIds(new ComponentName(context, ResetListWidgetProvider.class));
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
            RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget_list);
            views.setOnClickPendingIntent(R.id.widget_list_root, WidgetData.openAppIntent(context));
            views.setOnClickPendingIntent(
                    R.id.btn_refresh_list,
                    WidgetData.refreshBroadcastIntent(context, ResetListWidgetProvider.class, 2002)
            );

            int readyCount = 0;
            for (WidgetData.AccountItem item : items) {
                if (item.isReady(nowMs)) {
                    readyCount++;
                }
            }
            String summary = items.isEmpty()
                    ? (zh ? "暂无订阅" : "No accounts")
                    : (zh
                        ? (readyCount > 0 ? readyCount + " 个已刷新" : items.size() + " 个倒计时中")
                        : (readyCount > 0 ? readyCount + " ready" : items.size() + " active"));
            views.setTextViewText(R.id.tv_list_summary, summary);
            views.setTextColor(R.id.tv_list_summary, readyCount > 0 ? COLOR_READY : COLOR_MUTED);

            if (items.isEmpty()) {
                views.setViewVisibility(R.id.tv_empty, View.VISIBLE);
                views.setTextViewText(R.id.tv_empty, zh ? "点击打开 ResetTick 添加账号" : "Tap to add accounts in ResetTick");
                for (int rowId : ROW_IDS) {
                    views.setViewVisibility(rowId, View.GONE);
                }
            } else {
                views.setViewVisibility(R.id.tv_empty, View.GONE);
                int count = Math.min(ROW_IDS.length, items.size());
                for (int i = 0; i < ROW_IDS.length; i++) {
                    if (i >= count) {
                        views.setViewVisibility(ROW_IDS[i], View.GONE);
                        continue;
                    }
                    WidgetData.AccountItem item = items.get(i);
                    long remMs = item.remainingMs(nowMs);
                    views.setViewVisibility(ROW_IDS[i], View.VISIBLE);
                    views.setTextViewText(NAME_IDS[i], item.name);
                    views.setTextViewText(
                            CLOCK_IDS[i],
                            item.isReady(nowMs)
                                    ? (zh ? "周期 " : "Cycle ") + WidgetData.formatCycle(item.cycleSecs)
                                    : WidgetData.formatResetClock(item.resetAtMs, nowMs)
                    );

                    if (item.isReady(nowMs)) {
                        views.setViewVisibility(CHRONO_IDS[i], View.GONE);
                        views.setViewVisibility(TEXT_IDS[i], View.VISIBLE);
                        views.setTextViewText(TEXT_IDS[i], zh ? "已刷新" : "Ready");
                        views.setTextColor(TEXT_IDS[i], COLOR_READY);
                    } else if (remMs < DAY_MS) {
                        int accent = item.isSoon(nowMs) ? COLOR_SOON : countingColor;
                        views.setViewVisibility(TEXT_IDS[i], View.GONE);
                        views.setViewVisibility(CHRONO_IDS[i], View.VISIBLE);
                        views.setChronometerCountDown(CHRONO_IDS[i], true);
                        views.setChronometer(CHRONO_IDS[i], elapsedNow + remMs, null, true);
                        views.setTextColor(CHRONO_IDS[i], accent);
                    } else {
                        views.setViewVisibility(CHRONO_IDS[i], View.GONE);
                        views.setViewVisibility(TEXT_IDS[i], View.VISIBLE);
                        views.setTextViewText(TEXT_IDS[i], WidgetData.formatDaysHours(remMs));
                        views.setTextColor(TEXT_IDS[i], countingColor);
                    }
                }
            }

            manager.updateAppWidget(id, views);
        }
        WidgetData.scheduleNextBoundary(context, items, nowMs);
    }
}
