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
mkdir old; gh release download v2.1.4 -p "*.dmg" -D old; hdiutil attach -nobrowse -mountpoint /tmp/dmg old/*.dmg; cp -R /tmp/dmg/Seek.app old/; xattr -dr com.apple.quarantine old/Seek.app
for n in old app; do
  mkdir -p d-$n; cp d/settings.json d-$n/
  SEEK_DATA_DIR=$P/d-$n $n/Seek.app/Contents/MacOS/seek http://localhost:8123/biglink.html > pictures/$n.log 2>&1 &
  sleep 25; shot $n-1-start
  osascript -l JavaScript click.js 900 393 left; sleep 1   # the system's question
  osascript -l JavaScript click.js 1020 640 right; sleep 3; shot $n-2-right
  osascript -e 'tell application "System Events" to key code 53'; sleep 1
  osascript -l JavaScript click.js 450 500 right; sleep 2; shot $n-3-column
  osascript -e 'tell application "System Events" to key code 53'; sleep 1
  osascript -l JavaScript click.js 1020 560 right; sleep 3; shot $n-4-again
  osascript -e 'tell application "System Events" to keystroke "check"'; sleep 1; osascript -e 'tell application "System Events" to key code 36'; sleep 6; shot $n-5-picked
  kill %$(jobs | grep -c seek) ; pkill -x seek; sleep 3
done
true
