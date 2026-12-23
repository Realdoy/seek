set -x
mkdir -p pictures d; P=$PWD
for db in "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "/Library/Application Support/com.apple.TCC/TCC.db"; do sudo sqlite3 "$db" "select service,client,auth_value from access where service like '%Access%' or service like '%Post%' or service like '%Screen%' or service like '%Listen%'"; done
echo '{"onboardingDone":"99","claudeControl":false,"askedDefault":true,"askedClaudePlugin":true,"holiday":"off"}' > d/settings.json
(cd tools/smoke/www; python3 -m http.server 8123 --bind 127.0.0.1 >/dev/null 2>&1 &)
sleep 2
shot() { screencapture -x pictures/$1.png; }
cat > click.js <<'J'
ObjC.import("CoreGraphics");
function run(a){ const at={x:+a[0],y:+a[1]}; const right=a[2]==="right";
 const m=(t,b)=>{const e=$.CGEventCreateMouseEvent($(),t,at,b); $.CGEventPost(0,e); delay(0.2);};
 m(5,0); m(right?3:1,right?1:0); m(right?4:2,right?1:0);
 const p=$.CGEventGetLocation($.CGEventCreate($())); return "cursor "+p.x+" "+p.y; }
J
osascript -l JavaScript click.js 900 393 left; sleep 1   # the system's question
run() { SEEK_DATA_DIR=$P/$1 app/Seek.app/Contents/MacOS/seek $2 > pictures/$1.log 2>&1 & sleep 20; }
mkdir -p a b; cp d/settings.json a/; sed 's/"claudeControl":false/"claudeControl":true/' d/settings.json > b/settings.json
run a http://localhost:8123/biglink.html; shot a-1
osascript -l JavaScript click.js 1020 540 right; sleep 3; shot a-2-link
osascript -e 'tell application "System Events" to key code 53'; sleep 1
osascript -l JavaScript click.js 1020 860 left; sleep 1
osascript -e 'tell application "System Events" to keystroke "a" using command down'; sleep 1
osascript -l JavaScript click.js 1020 860 right; sleep 3; shot a-3-text
osascript -e 'tell application "System Events" to key code 53'; sleep 1
osascript -l JavaScript click.js 1020 540 right; sleep 3; shot a-4-again
log show --last 2m --style compact --predicate 'process == "seek"' 2>/dev/null | grep -i "exception\|error\|menu\|fault" | tail -40
pkill -x seek; sleep 3
run b http://localhost:8123/biglink.html
osascript -l JavaScript click.js 1020 540 right; sleep 3; shot b-2-link
osascript -e 'tell application "System Events" to keystroke "check"'; sleep 1; shot b-3-typed; osascript -e 'tell application "System Events" to key code 36'; sleep 6; shot b-4-picked
true
