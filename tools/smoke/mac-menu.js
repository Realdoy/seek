// Presses the right mouse button at x, y, types the start of a menu entry's
// name and Return: real input, for smoke.py on the Mac. GitHub's Macs only let
// osascript do that: osascript -l JavaScript mac-menu.js x y check picture.png
ObjC.import("CoreGraphics");
ObjC.import("stdlib");
function run(a) {
  const at = { x: +a[0], y: +a[1] }, wait = (s) => delay(s);
  const mouse = (type, button) => { $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateMouseEvent(null, type, at, button)); wait(0.15); };
  const key = (code) => [true, false].forEach((down) => { $.CGEventPost($.kCGHIDEventTap, $.CGEventCreateKeyboardEvent(null, code, down)); wait(0.05); });
  mouse($.kCGEventMouseMoved, $.kCGMouseButtonLeft);
  if (a[2] === "left") { // just a click
    mouse($.kCGEventLeftMouseDown, $.kCGMouseButtonLeft);
    mouse($.kCGEventLeftMouseUp, $.kCGMouseButtonLeft);
    return;
  }
  mouse($.kCGEventRightMouseDown, $.kCGMouseButtonRight);
  mouse($.kCGEventRightMouseUp, $.kCGMouseButtonRight);
  wait(30); // the first menu waits for macOS's Services: 25 s on GitHub's Macs
  const sh = Application.currentApplication();
  sh.includeStandardAdditions = true;
  sh.doShellScript("/usr/sbin/screencapture -x " + JSON.stringify(a[3]));
  const codes = { c: 8, h: 4, e: 14, k: 40 };
  for (const c of a[2]) key(codes[c]);
  key(36);
}
