set -x
mkdir -p pictures d; P=$PWD
for db in "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "/Library/Application Support/com.apple.TCC/TCC.db"; do sudo sqlite3 "$db" "select service,client,auth_value from access where service like '%Access%' or service like '%Post%' or service like '%Screen%' or service like '%Listen%'"; done
echo '{"onboardingDone":"99","claudeControl":false,"askedDefault":true,"askedClaudePlugin":true,"holiday":"off"}' > d/settings.json
(cd tools/smoke/www; python3 -m http.server 8123 --bind 127.0.0.1 >/dev/null 2>&1 &)
sleep 2
SEEK_DATA_DIR=$P/d app/Seek.app/Contents/MacOS/seek http://localhost:8123/biglink.html > pictures/seek.log 2>&1 &
sleep 12
shot() { screencapture -x pictures/$1.png; }
cat > click.js <<'J'
ObjC.import("CoreGraphics");
function run(a){ const at={x:+a[0],y:+a[1]}; const right=a[2]==="right";
 const m=(t,b)=>{const e=$.CGEventCreateMouseEvent($(),t,at,b); $.CGEventPost(0,e); delay(0.2);};
 m(5,0); m(right?3:1,right?1:0); m(right?4:2,right?1:0);
 const p=$.CGEventGetLocation($.CGEventCreate($())); return "cursor "+p.x+" "+p.y; }
J
shot 0-start
osascript -l JavaScript click.js 200 600 right; sleep 1; shot 1-desktop
osascript -l JavaScript click.js 200 700 left; sleep 1
osascript -l JavaScript click.js 1020 540 left; sleep 3; shot 2-left
osascript -e 'tell application "System Events" to key code 53'; sleep 1
osascript -l JavaScript click.js 1020 640 right; sleep 2; shot 3-right
osascript -e 'tell application "System Events" to key code 53'; sleep 1
osascript -e 'tell application "System Events" to tell process "seek" to get {role, description} of UI elements of window 1' 
osascript -l JavaScript -e 'const s=Application("System Events"); const w=s.processes.byName("seek").windows[0]; const all=w.entireContents(); const l=all.filter(e=>{try{return e.role()==="AXLink"||e.role()==="AXWebArea"}catch(x){return false}}); console.log(all.length,l.length,l.map(e=>e.role()+":"+e.name()).join("|")); const link=l.find(e=>e.role()==="AXLink"); if(link){console.log(link.actions().map(a=>a.name()).join()); link.actions.byName("AXShowMenu").perform()}' &
sleep 25; shot 4-ax
osascript -e 'tell application "System Events" to keystroke "check"'; sleep 1; shot 5-typed
osascript -e 'tell application "System Events" to key code 36'; sleep 5; shot 6-picked
true
