import AppKit
import Foundation
import SwiftUI
import WidgetKit
import Darwin

// MARK: - Shared JSON Schema (matches src/model.rs)

struct StoreData: Decodable {
    let version: Int?
    let updatedAtMs: Int64?
    let accounts: [AccountItem]

    enum CodingKeys: String, CodingKey {
        case version
        case updatedAtMs = "updated_at_ms"
        case accounts
    }
}

struct AccountItem: Decodable, Identifiable {
    let id: String
    let name: String
    let resetAtMs: Int64
    let cycleSecs: UInt64

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case resetAtMs = "reset_at_ms"
        case cycleSecs = "cycle_secs"
    }

    var resetDate: Date {
        Date(timeIntervalSince1970: Double(resetAtMs) / 1000.0)
    }

    var startDate: Date {
        let cycle = Double(max(60, cycleSecs))
        return resetDate.addingTimeInterval(-cycle)
    }

    var cycleLabel: String {
        let secs = max(60, cycleSecs)
        let d = secs / 86_400
        let h = (secs % 86_400) / 3_600
        let m = (secs % 3_600) / 60
        if d > 0 && h == 0 { return "\(d)d" }
        if d > 0 { return "\(d)d \(h)h" }
        if h > 0 && m == 0 { return "\(h)h" }
        if h > 0 { return "\(h)h \(m)m" }
        return "\(max(1, m))m"
    }
}

// MARK: - Localization & Colors

enum L10n {
    static var zh: Bool {
        Locale.preferredLanguages.first?.lowercased().hasPrefix("zh") ?? true
    }

    static var ready: String { zh ? "已刷新" : "Ready" }
    static var soon: String { zh ? "即将刷新" : "Soon" }
    static var emptyTitle: String { zh ? "未添加账号" : "No Accounts" }
    static var emptySubtitle: String { zh ? "打开 ResetTick 添加" : "Open ResetTick to add" }
    static func cycle(_ label: String) -> String { zh ? "周期 \(label)" : "Cycle \(label)" }
    static func resetsAt(_ date: Date, now: Date) -> String {
        let cal = Calendar.current
        let fmt = DateFormatter()
        fmt.dateFormat = "HH:mm"
        let hm = fmt.string(from: date)
        if cal.isDate(date, inSameDayAs: now) {
            return zh ? "今天 \(hm)" : "Today \(hm)"
        }
        if let tomorrow = cal.date(byAdding: .day, value: 1, to: now),
           cal.isDate(date, inSameDayAs: tomorrow) {
            return zh ? "明天 \(hm)" : "Tomorrow \(hm)"
        }
        fmt.dateFormat = zh ? "M月d日 HH:mm" : "MM/dd HH:mm"
        return fmt.string(from: date)
    }

    static func summary(_ items: [AccountItem], now: Date) -> String {
        let readyCount = items.filter { $0.resetDate <= now }.count
        if items.isEmpty {
            return zh ? "暂无监控" : "Idle"
        }
        if readyCount > 0 {
            return zh ? "\(readyCount) 个已刷新" : "\(readyCount) ready"
        }
        return zh ? "\(items.count) 个倒计时" : "\(items.count) active"
    }
}

enum Palette {
    static let ready = Color(red: 0.063, green: 0.725, blue: 0.506)   // #10B981
    static let soon = Color(red: 0.961, green: 0.620, blue: 0.043)    // #F59E0B
    static let accent = Color(nsColor: NSColor(name: nil) { appearance in
        let isDark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
        return isDark
            ? NSColor(srgbRed: 0.506, green: 0.549, blue: 0.973, alpha: 1.0) // #818CF8
            : NSColor(srgbRed: 0.310, green: 0.275, blue: 0.898, alpha: 1.0) // #4F46E5
    })

    static func tint(for item: AccountItem, now: Date) -> Color {
        let rem = item.resetDate.timeIntervalSince(now)
        if rem <= 0 { return ready }
        if rem <= 30 * 60 { return soon }
        return accent
    }
}

// MARK: - Store Reader

enum SharedStore {
    static let appGroupID = "group.io.github.lucaslus.resettick"
    static let fileName = "accounts.json"

    static func realHomeDirectory() -> URL {
        // Inside an App Sandbox extension, NSHomeDirectory() points to the container.
        // getpwuid returns the user's real home so temporary-exception read-only access matches.
        if let pw = getpwuid(getuid()), let dir = pw.pointee.pw_dir {
            return URL(fileURLWithPath: String(cString: dir), isDirectory: true)
        }
        return FileManager.default.homeDirectoryForCurrentUser
    }

    static func candidatePaths() -> [URL] {
        var urls: [URL] = []
        if let groupURL = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroupID) {
            urls.append(groupURL.appendingPathComponent(fileName))
        }
        let home = realHomeDirectory()
        urls.append(
            home.appendingPathComponent("Library/Application Support/ResetTick/\(fileName)")
        )
        return urls
    }

    static func loadAccounts() -> [AccountItem] {
        for url in candidatePaths() {
            guard let data = try? Data(contentsOf: url) else { continue }
            if let decoded = try? JSONDecoder().decode(StoreData.self, from: data) {
                return decoded.accounts.sorted {
                    if $0.resetAtMs != $1.resetAtMs {
                        return $0.resetAtMs < $1.resetAtMs
                    }
                    return $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending
                }
            }
        }
        return []
    }
}

// MARK: - Timeline

struct ResetEntry: TimelineEntry {
    let date: Date
    let accounts: [AccountItem]
}

struct ResetProvider: TimelineProvider {
    private static let sampleAccounts: [AccountItem] = {
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        return [
            AccountItem(id: "s1", name: "Claude Pro", resetAtMs: now + 2 * 3_600 * 1000, cycleSecs: 5 * 3_600),
            AccountItem(id: "s2", name: "ChatGPT Plus", resetAtMs: now + 18 * 3_600 * 1000, cycleSecs: 24 * 3_600),
            AccountItem(id: "s3", name: "Cursor", resetAtMs: now + 5 * 86_400 * 1000, cycleSecs: 7 * 86_400),
        ]
    }()

    func placeholder(in context: Context) -> ResetEntry {
        ResetEntry(date: Date(), accounts: Self.sampleAccounts)
    }

    func getSnapshot(in context: Context, completion: @escaping (ResetEntry) -> Void) {
        let items = SharedStore.loadAccounts()
        completion(ResetEntry(date: Date(), accounts: items.isEmpty && context.isPreview ? Self.sampleAccounts : items))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<ResetEntry>) -> Void) {
        let now = Date()
        let items = SharedStore.loadAccounts()
        var entries: [ResetEntry] = [ResetEntry(date: now, accounts: items)]

        // Pre-emit entries at upcoming reset boundaries and 30-minute "Soon" thresholds.
        var dates = Set<Date>()
        for item in items.prefix(6) {
            let target = item.resetDate
            if target > now {
                dates.insert(target)
            }
            let soon = target.addingTimeInterval(-30 * 60)
            if soon > now {
                dates.insert(soon)
            }
        }
        for d in dates.sorted().prefix(12) {
            entries.append(ResetEntry(date: d, accounts: items))
        }

        let fallback = now.addingTimeInterval(30 * 60)
        completion(Timeline(entries: entries, policy: .after(fallback)))
    }
}

// MARK: - Views

struct CountdownLabel: View {
    let item: AccountItem
    let now: Date
    let fontSize: CGFloat

    var body: some View {
        let tint = Palette.tint(for: item, now: now)
        let rem = item.resetDate.timeIntervalSince(now)
        if rem <= 0 {
            Text(L10n.ready)
                .font(.system(size: fontSize, weight: .bold, design: .rounded))
                .foregroundColor(tint)
        } else if rem < 86_400 {
            Text(timerInterval: now...item.resetDate, countsDown: true)
                .font(.system(size: fontSize, weight: .bold, design: .rounded))
                .monospacedDigit()
                .foregroundColor(tint)
        } else {
            let days = Int(rem / 86_400)
            let hours = Int((rem.truncatingRemainder(dividingBy: 86_400)) / 3_600)
            Text("\(days)d \(hours)h")
                .font(.system(size: fontSize, weight: .bold, design: .rounded))
                .monospacedDigit()
                .foregroundColor(tint)
        }
    }
}

struct SmallWidgetView: View {
    let entry: ResetEntry

    var body: some View {
        if let item = entry.accounts.first {
            let tint = Palette.tint(for: item, now: entry.date)
            let isReady = item.resetDate <= entry.date
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 5) {
                    Circle().fill(tint).frame(width: 7, height: 7)
                    Text(item.name)
                        .font(.system(size: 13, weight: .semibold))
                        .lineLimit(1)
                }

                Text(isReady ? L10n.cycle(item.cycleLabel) : item.cycleLabel)
                    .font(.system(size: 10, weight: .medium))
                    .foregroundColor(.secondary)

                Spacer(minLength: 2)

                CountdownLabel(item: item, now: entry.date, fontSize: 24)
                    .minimumScaleFactor(0.7)
                    .lineLimit(1)

                if isReady {
                    Text(L10n.cycle(item.cycleLabel))
                        .font(.system(size: 10))
                        .foregroundColor(.secondary)
                    Capsule().fill(Palette.ready).frame(height: 5)
                } else {
                    Text(L10n.resetsAt(item.resetDate, now: entry.date))
                        .font(.system(size: 10))
                        .foregroundColor(.secondary)
                    ProgressView(
                        value: min(1.0, max(0.04, item.resetDate.timeIntervalSince(entry.date) / Double(max(60, item.cycleSecs))))
                    )
                    .progressViewStyle(.linear)
                    .tint(tint)
                }
            }
            .padding(14)
        } else {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 5) {
                    Image(systemName: "clock.badge.checkmark")
                        .foregroundColor(Palette.accent)
                    Text("ResetTick")
                        .font(.system(size: 13, weight: .semibold))
                }
                Spacer()
                Text(L10n.emptyTitle)
                    .font(.system(size: 14, weight: .bold))
                    .foregroundColor(.secondary)
                Text(L10n.emptySubtitle)
                    .font(.system(size: 10))
                    .foregroundColor(.secondary)
            }
            .padding(14)
        }
    }
}

struct MediumWidgetView: View {
    let entry: ResetEntry

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            HStack {
                HStack(spacing: 5) {
                    Image(systemName: "clock.arrow.circlepath")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundColor(Palette.accent)
                    Text("ResetTick")
                        .font(.system(size: 13, weight: .bold))
                }
                Spacer()
                Text(L10n.summary(entry.accounts, now: entry.date))
                    .font(.system(size: 11, weight: .medium))
                    .foregroundColor(
                        entry.accounts.contains { $0.resetDate <= entry.date } ? Palette.ready : .secondary
                    )
            }

            if entry.accounts.isEmpty {
                Spacer()
                HStack {
                    Spacer()
                    VStack(spacing: 4) {
                        Text(L10n.emptyTitle)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundColor(.secondary)
                        Text(L10n.emptySubtitle)
                            .font(.system(size: 11))
                            .foregroundColor(.secondary)
                    }
                    Spacer()
                }
                Spacer()
            } else {
                ForEach(entry.accounts.prefix(3)) { item in
                    let tint = Palette.tint(for: item, now: entry.date)
                    HStack(spacing: 8) {
                        Circle().fill(tint).frame(width: 7, height: 7)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(item.name)
                                .font(.system(size: 12, weight: .semibold))
                                .lineLimit(1)
                            Text(
                                item.resetDate <= entry.date
                                    ? L10n.cycle(item.cycleLabel)
                                    : L10n.resetsAt(item.resetDate, now: entry.date)
                            )
                            .font(.system(size: 10))
                            .foregroundColor(.secondary)
                        }
                        Spacer()
                        CountdownLabel(item: item, now: entry.date, fontSize: 15)
                            .frame(minWidth: 74, alignment: .trailing)
                    }
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(
                        RoundedRectangle(cornerRadius: 9, style: .continuous)
                            .fill(Color.primary.opacity(0.05))
                    )
                }
                Spacer(minLength: 0)
            }
        }
        .padding(13)
    }
}

struct ResetTickWidgetEntryView: View {
    @Environment(\.widgetFamily) var family
    let entry: ResetEntry

    var body: some View {
        Group {
            switch family {
            case .systemMedium:
                MediumWidgetView(entry: entry)
            default:
                SmallWidgetView(entry: entry)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .modifier(WidgetBackgroundModifier())
    }
}

private struct WidgetBackgroundModifier: ViewModifier {
    func body(content: Content) -> some View {
        if #available(macOS 14.0, *) {
            content.containerBackground(.fill.tertiary, for: .widget)
        } else {
            content.background(Color(nsColor: .windowBackgroundColor))
        }
    }
}

@main
struct ResetTickWidget: Widget {
    let kind: String = "io.github.lucaslus.resettick.widget"

    var body: some WidgetConfiguration {
        StaticConfiguration(kind: kind, provider: ResetProvider()) { entry in
            ResetTickWidgetEntryView(entry: entry)
        }
        .configurationDisplayName("ResetTick")
        .description(L10n.zh ? "实时显示订阅重置倒计时。" : "Live subscription reset countdowns.")
        .supportedFamilies([.systemSmall, .systemMedium])
    }
}
