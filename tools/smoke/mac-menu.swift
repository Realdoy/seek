// Presses the right mouse button at x, y, types the start of a menu entry's
// name and Return: real input, for smoke.py on the Mac.
import CoreGraphics
import Foundation
let a = CommandLine.arguments
let at = CGPoint(x: Double(a[1])!, y: Double(a[2])!)
func mouse(_ t: CGEventType, _ b: CGMouseButton) { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: at, mouseButton: b)?.post(tap: .cghidEventTap); usleep(150_000) }
func key(_ code: CGKeyCode, _ text: String = "") {
  for down in [true, false] {
    let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)
    if !text.isEmpty { let u = Array(text.utf16); e?.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u) }
    e?.post(tap: .cghidEventTap)
    usleep(40_000)
  }
}
mouse(.mouseMoved, .left)
mouse(.rightMouseDown, .right)
mouse(.rightMouseUp, .right)
sleep(2)
let p = Process()
p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
p.arguments = ["-x", a[4]]
try? p.run()
p.waitUntilExit()
let codes: [Character: CGKeyCode] = ["c": 8, "h": 4, "e": 14, "k": 40]
for c in a[3] { key(codes[c] ?? 0, String(c)) }
key(36)
