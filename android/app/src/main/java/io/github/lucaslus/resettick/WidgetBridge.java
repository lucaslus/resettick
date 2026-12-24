package io.github.lucaslus.resettick;

import android.content.Context;

import java.util.List;

/**
 * Called via JNI from Rust whenever persisted accounts change so all home-screen widgets
 * refresh immediately and reschedule the next transition alarm.
 */
public final class WidgetBridge {
    private WidgetBridge() {}

    public static void notifyChanged(Context context) {
        if (context == null) {
            return;
        }
        Context appContext = context.getApplicationContext();
        ResetCompactWidgetProvider.updateAll(appContext);
        ResetListWidgetProvider.updateAll(appContext);
        List<WidgetData.AccountItem> items = WidgetData.loadAccounts(appContext);
        WidgetData.scheduleNextBoundary(appContext, items, System.currentTimeMillis());
    }
}
