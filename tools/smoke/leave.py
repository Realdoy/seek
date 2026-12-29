"""Only for finding out: are the buttons of "Leave this page?" ever dead?"""
import os, sys, time
os.environ["SEEK_SMOKE_ONLY"] = "nothing at all"
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "boxes.py"), encoding="utf-8").read()
exec(compile(src[:src.index('@check("a question on')], "boxes.py", "exec"))


def all_named(name):
    eyes.stdin.write(
        f"$c=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty,'{name}'); $o=''; "
        "foreach($e in [Windows.Automation.AutomationElement]::RootElement.FindAll('Descendants',$c)){ $r=$e.Current.BoundingRectangle; if(-not $e.Current.IsOffscreen -and $r.Width -gt 1){ $o+=\"$($e.Current.ControlType.ProgrammaticName.Split('.')[1]),$([int]($r.X+$r.Width/2)),$([int]($r.Y+$r.Height/2));\" } }; Write-Output \"all $o\"\n")
    while True:
        line = eyes.stdout.readline()
        if line.startswith("all "):
            return [(k, int(x), int(y)) for k, x, y in (p.split(",") for p in line[4:].strip().split(";") if p)]


def the_button(name, seconds=10):
    end = time.time() + seconds
    while time.time() < end:
        got = all_named(name)
        for k, x, y in got:
            if k == "Button":
                return (x, y), got
    return None, all_named(name)


def gone(seconds):
    end = time.time() + seconds
    while time.time() < end:
        if not any(k == "Button" for k, _, _ in all_named("Stay")):
            return True
        time.sleep(.1)
    return False


t = go(f"{BASE}/leave")
until(lambda: "still here" in text(t))
time.sleep(1)
dead = first = 0
for n in range(24):
    if not look("type here"):
        time.sleep(1)
    press("type here")
    write("abc")
    name = "Stay" if n % 2 else "Leave"
    wait = (0, 0, .3, 1)[n // 2 % 4]
    t0 = time.time()
    keys(F5)
    at, got = the_button(name)
    seen = time.time() - t0
    time.sleep(wait)
    if not at:
        print(n, name, "NO BUTTON", got, flush=True)
        screen(f"none-{n}")
        continue
    click(at)
    one = gone(2)
    two = None
    if not one:
        first += 1
        screen(f"first-{n}")
        click(at)
        two = gone(3)
        if not two:
            dead += 1
            screen(f"dead-{n}")
            keys(ESC)
    print(n, name, "waited", wait, "seen after", round(seen, 2), "matches", got, "first click:", one, "second:", two, flush=True)
    time.sleep(1)
print("first click lost:", first, "dead:", dead)
app.kill()
eyes.kill()
os._exit(1 if dead else 0)
