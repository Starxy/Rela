import AppKit
import CoreGraphics
import Foundation

// The window's owner and layer are visible without requesting Screen Recording access.
let deadline = Date().addingTimeInterval(30)
while Date() < deadline {
    if let app = NSRunningApplication.runningApplications(withBundleIdentifier: "com.starxy.rela").first,
       let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]],
       windows.contains(where: {
           ($0[kCGWindowOwnerPID as String] as? Int32) == app.processIdentifier
               && ($0[kCGWindowLayer as String] as? Int) == 0
       }) {
        _ = app.terminate()
        exit(0)
    }
    Thread.sleep(forTimeInterval: 0.2)
}
fatalError("The installed Rela app did not show its main window")
