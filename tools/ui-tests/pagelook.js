// Seek's right-click menu, link preview and find box on a page (src-tauri/scripts), on a page that is as
// strict and unfriendly as it can be. Pictures go to the temp folder.
const S = require("os").tmpdir();
const { chromium } = require("playwright"); const fs=require("fs"); const R=require("path").join(__dirname,"../../src-tauri/scripts/");
const items=[{id:1,name:"back",label:"Back",on:true,key:"Alt+Left arrow"},{id:2,name:"forward",label:"Forward",on:false,key:"Alt+Right arrow"},{id:3,name:"reload",label:"Refresh",on:true,key:"Ctrl+R"},{line:true},
{id:10,name:"openLinkInNewWindow",label:"Open link in new tab",on:true,key:""},{id:11,name:"saveLinkAs",label:"Save link as",on:true,key:""},{id:12,name:"copyLinkLocation",label:"Copy link",on:true,key:""},{line:true},
{id:20,name:"copy",label:"Copy",on:true,key:"Ctrl+C"},{id:22,name:"custom",icon:"sparkle",label:"Ask AI about selected text",on:true,key:""},{id:21,name:"print",label:"Print",on:true,key:"Ctrl+P"},{line:true},{id:30,name:"other",label:"Writing direction",on:true,key:"",items:[{id:31,name:"other",label:"Left to right",on:true,checked:true,key:""}]},{line:true},{line:true},{id:40,name:"inspectElement",label:"Inspect",on:true,key:"Ctrl+Shift+I"},{line:true}];
let bad=0; const ok=(c,w,x)=>{ if(!c)bad++; console.log(c?"ok  ":"FAIL",w,x??""); };
(async()=>{ const b=await chromium.launch(); 
const srv=require("http").createServer((q,r)=>{r.setHeader("content-type","text/html");r.setHeader("content-security-policy","default-src 'self'; style-src 'self' 'nonce-a'; script-src 'self' 'nonce-a'; require-trusted-types-for 'script'");r.end(`<!doctype html><style nonce=a>html.f{filter:invert(.9)}body{font:18px Georgia;margin:40px;max-width:700px}*{opacity:.99 }div{display:none!important}</style><h1>Walking the Mullerthal</h1><p>The <a href=/x>Mullerthal trail</a> runs for 112 km through sandstone rocks. <b>Sand</b>stone is soft.</p><input value=hello><p>${"More text about sandstone and forests. ".repeat(60)}</p>`)}).listen(8123);
for (const dark of [0,1]) { const p=await b.newPage({viewport:{width:900,height:640},deviceScaleFactor:2,colorScheme:dark?"dark":"light"}); await p.goto("http://localhost:8123/");
 if(dark) await p.addStyleTag({content:""}).catch(()=>{});
 if(dark) await p.evaluate(()=>{document.body.style.background="#18181a";document.body.style.color="#ddd"});
 const s=await p.context().newCDPSession(p);
 const open=async(x,y,zoom=1)=>{ const f=(await s.send("Page.getFrameTree")).frameTree.frame.id; const w=(await s.send("Page.createIsolatedWorld",{frameId:f,worldName:"seek-menu"})).executionContextId;
  const r=await s.send("Runtime.evaluate",{contextId:w,returnByValue:true,expression:`(${fs.readFileSync(R+"pagemenu.js","utf8").trim()})(${JSON.stringify({items,x:x*2,y:y*2,zoom,accent:"#5b6cff"})})`});
  if(r.result.value!=="ok") console.log(JSON.stringify(r).slice(0,500));
  const wait=s.send("Runtime.evaluate",{contextId:w,returnByValue:true,awaitPromise:true,expression:"globalThis.__seekMenu"}).then(r=>r.result.value,e=>"gone"); return {r:r.result.value,wait}; };
 await p.focus("input"); await p.evaluate(()=>document.querySelector("input").select());
 let t0=Date.now(); let m=await open(120,150); ok(m.r==="ok","shows",Date.now()-t0+" ms");
 await p.waitForTimeout(150); await p.mouse.move(200,235); await p.screenshot({path:`${S}/menu${dark}.png`});
 ok(await p.evaluate(()=>typeof __seekMenu)==="undefined","page can't see it");
 ok(await p.evaluate(()=>document.activeElement.tagName)==="INPUT","focus stays");
 await p.mouse.click(200,240); const picked=await m.wait; ok([10,11,12].includes(picked),"click picks",picked);
 ok(await p.evaluate(()=>document.activeElement.tagName+getSelection().toString())==="INPUThello","focus and selection stay after");
 m=await open(120,150); await p.keyboard.press("ArrowDown");await p.keyboard.press("ArrowDown");await p.keyboard.press("ArrowDown");await p.keyboard.press("Enter"); ok(await m.wait===10,"keys pick",await m.wait);
 m=await open(120,150); await p.keyboard.press("Escape"); ok(await m.wait===-1,"Esc");
 m=await open(120,150); await p.mouse.click(800,600); ok(await m.wait===-1,"outside"); ok(p.url().endsWith("8123/"),"no click through");
 // The link's address goes away once the menu covers the link: the menu stays.
 const pill=x=>s.send("Runtime.evaluate",{expression:`(${fs.readFileSync(R+"linkpill.js","utf8").trim()})("${x}")`}); await pill("https://a.lu/"); await p.waitForTimeout(200); m=await open(120,150); await pill("");
 ok(await Promise.race([m.wait,p.waitForTimeout(400).then(()=>"open")])==="open","menu stays when the link address goes"); await p.keyboard.press("Escape");
 m=await open(120,150); await p.evaluate(()=>{const h=document.documentElement.lastElementChild;h.setAttribute("style","opacity:0")}); ok(await m.wait===-1,"page tampering closes");
 m=await open(120,150); await p.evaluate(()=>{document.documentElement.lastElementChild.dispatchEvent(new KeyboardEvent("keydown",{key:"Enter",bubbles:true}));dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowDown"}));dispatchEvent(new KeyboardEvent("keydown",{key:"Enter"}))}); 
 ok(await Promise.race([m.wait,p.waitForTimeout(300).then(()=>"open")])==="open","fake keys ignored"); 
 await p.goto("http://localhost:8123/?2"); ok((await Promise.race([m.wait,p.waitForTimeout(2000).then(()=>"HANG")]))!=="HANG","leaving the page ends it");
 m=await open(890,630); await p.waitForTimeout(150); await p.screenshot({path:`${S}/corner${dark}.png`}); await p.keyboard.press("Escape");
 await p.evaluate(()=>document.documentElement.classList.add("f")); m=await open(120,150,1.5); await p.waitForTimeout(150); await p.screenshot({path:`${S}/filter${dark}.png`}); await p.keyboard.press("Escape"); await p.evaluate(()=>document.documentElement.className="");
 // pill + find: main world
 const run=x=>s.send("Runtime.evaluate",{expression:x}).then(r=>r.exceptionDetails&&console.log("ERR",JSON.stringify(r.exceptionDetails).slice(0,400)));
 await run(`(${fs.readFileSync(R+"linkpill.js","utf8").trim()})("https://www.mullerthal-trail.lu/en/route/2")`); await p.waitForTimeout(200);
 await run(`(${fs.readFileSync(R+"find.js","utf8").trim()})("");`); await p.keyboard.type("sandstone"); await p.waitForTimeout(300); await p.keyboard.press("Enter"); await p.waitForTimeout(100); await p.screenshot({path:`${S}/find${dark}.png`});
}
// Ctrl+F key
const p=await b.newPage(); await p.addInitScript({content:"window.chrome={webview:{postMessage:m=>(window.got=window.got||[]).push(m)}}"}); await p.addInitScript({path:R+"findkey.js"}); await p.goto("data:text/html,<input>hi");
await p.keyboard.press("Control+f"); ok(await p.evaluate(()=>(window.got||[]).length)===1,"Ctrl+F asks Seek"); await p.keyboard.press("F3"); ok((await p.evaluate(()=>got.at(-1))).includes("next"),"F3");
await p.evaluate(()=>{got=[];addEventListener("keydown",e=>e.preventDefault())}); await p.keyboard.press("Control+f"); ok(await p.evaluate(()=>got.length)===0,"page's own Ctrl+F wins");
await b.close(); srv.close(); console.log(bad?"FAILED "+bad:"all good"); process.exit(bad?1:0); })();
