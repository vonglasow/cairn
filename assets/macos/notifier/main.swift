// cairn's notifier: posts a notification as cairn, and runs the command of what the person clicks.
import AppKit
import UserNotifications

let center = UNUserNotificationCenter.current()

final class Notifier: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    func userNotificationCenter(
        _ c: UNUserNotificationCenter, willPresent n: UNNotification,
        withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        done([.banner, .sound])
    }

    func userNotificationCenter(
        _ c: UNUserNotificationCenter, didReceive r: UNNotificationResponse,
        withCompletionHandler done: @escaping () -> Void
    ) {
        let content = r.notification.request.content
        let info = content.userInfo
        let runs = info["runs"] as? [String: [String]] ?? [:]
        switch r.actionIdentifier {
        case UNNotificationDefaultActionIdentifier:
            run(info["open"] as? [String] ?? [])
        case "later":
            let after = info["later"] as? Double ?? 3600
            let trigger = UNTimeIntervalNotificationTrigger(timeInterval: after, repeats: false)
            center.add(UNNotificationRequest(identifier: r.notification.request.identifier, content: content, trigger: trigger))
        default:
            run(runs[r.actionIdentifier] ?? [])
        }
        done()
        quit(after: 2)
    }
}

func run(_ argv: [String]) {
    guard let program = argv.first else { return }
    let p = Process()
    p.executableURL = URL(fileURLWithPath: program)
    p.arguments = Array(argv.dropFirst())
    try? p.run()
}

func quit(after seconds: Double) {
    DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { NSApp.terminate(nil) }
}

func post(_ said: [String: Any]) {
    let id = said["id"] as? String ?? UUID().uuidString
    let content = UNMutableNotificationContent()
    content.title = said["title"] as? String ?? ""
    content.body = said["said"] as? String ?? ""
    content.sound = .default
    var actions: [UNNotificationAction] = []
    var runs: [String: [String]] = [:]
    for (i, b) in (said["buttons"] as? [[String: Any]] ?? []).enumerated() {
        let key = "button-\(i)"
        actions.append(UNNotificationAction(identifier: key, title: b["label"] as? String ?? "", options: [.foreground]))
        runs[key] = b["run"] as? [String] ?? []
    }
    var info: [String: Any] = ["open": said["open"] as? [String] ?? [], "runs": runs]
    if let l = said["later"] as? [String: Any] {
        actions.append(UNNotificationAction(identifier: "later", title: l["label"] as? String ?? "", options: []))
        info["later"] = l["after"] as? Double ?? 3600
    }
    content.userInfo = info
    let kind = UNNotificationCategory(identifier: id, actions: actions, intentIdentifiers: [], options: [])
    center.getNotificationCategories { kinds in
        center.setNotificationCategories(Set(kinds.filter { $0.identifier != id }).union([kind]))
        content.categoryIdentifier = id
        center.requestAuthorization(options: [.alert, .sound]) { _, _ in
            center.add(UNNotificationRequest(identifier: id, content: content, trigger: nil)) { _ in
                DispatchQueue.main.async { NSApp.terminate(nil) }
            }
        }
    }
}

let app = NSApplication.shared
let notifier = Notifier()
app.delegate = notifier
app.setActivationPolicy(.accessory)
center.delegate = notifier
let args = CommandLine.arguments
switch (args.count > 2 ? args[1] : "", args.count > 2 ? args[2] : "") {
case ("post", let json):
    let said = (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [String: Any] ?? [:]
    post(said)
case ("clear", let id):
    center.removeDeliveredNotifications(withIdentifiers: [id])
    quit(after: 1)
default:
    quit(after: 10)
}
app.run()
