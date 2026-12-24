import WidgetKit

/// Exported C symbol invoked from Rust whenever `accounts.json` is saved or crosses a reset boundary.
@_cdecl("resettick_reload_widgets")
public func resettickReloadWidgets() {
    WidgetCenter.shared.reloadAllTimelines()
}
