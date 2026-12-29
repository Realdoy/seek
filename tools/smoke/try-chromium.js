const {chromium}=require("playwright");const http=require("http");const fake=process.argv[2]==="fake",port=fake?8133:8134,dir="/tmp/q"+process.argv[2]+Date.now();
http.createServer((q,r)=>{r.setHeader("content-type","text/html");r.end("<title>Pay</title><button id=go>go</button><pre id=o></pre><script>go.onclick=async()=>{o.textContent='asking';try{await navigator.credentials.get({publicKey:{challenge:new Uint8Array(32),timeout:20000,allowCredentials:[]}});o.textContent='got'}catch(e){o.textContent=String(e)}}</script>")}).listen(port);
const L=(...a)=>console.log(process.argv[2],...a);const nap=ms=>new Promise(r=>setTimeout(r,ms));const cap=(p,n)=>Promise.race([p,nap(6000).then(()=>"(no answer: "+n+")")]).catch(e=>"x "+e.message.slice(0,150));
const start=()=>chromium.launchPersistentContext(dir,{headless:false,args:["--headless=new","--disable-extensions-except=/tmp/bw/full","--load-extension=/tmp/bw/full"]});
setTimeout(()=>{L("time");process.exit(1)},75000);
(async()=>{let c=await start();let sw=c.serviceWorkers()[0]||await c.waitForEvent("serviceworker",{timeout:15000});await nap(3000);const id=sw.url().split("/")[2];L("id",id);
if(fake){const ID="11111111-1111-4111-8111-111111111111";const b=o=>Buffer.from(JSON.stringify(o)).toString("base64url");
const tok=b({alg:"RS256"})+"."+b({sub:ID,email:"me@test.example",exp:4102444800,name:"Me",premium:false,iss:"x"})+".AAAA";
const e=await c.newPage();await e.goto(`chrome-extension://${id}/popup/index.html`);
L("put",await cap(e.evaluate(p=>chrome.storage.local.set(p).then(()=>"ok"),{global_account_accounts:{[ID]:{email:"me@test.example",name:"Me",emailVerified:true}},global_account_activeAccountId:ID,[`user_${ID}_token_accessToken`]:tok,[`user_${ID}_token_refreshToken`]:"x"}),"put"));
await c.close();c=await start();await nap(5000);}
const p=await c.newPage();await p.goto(`http://localhost:${port}/`);await p.waitForTimeout(2000);await p.click("#go");await p.waitForTimeout(3000);
L("page:",await p.textContent("#o"));
for(const q of c.pages())L(" ",q.url().slice(0,150),"|",String(await cap(q.evaluate(()=>document.body.innerText.slice(0,200)),"text")).replace(/\n/g," / "));
const d=await c.newPage();const errs=[];d.on("console",m=>errs.push(m.text().slice(0,300)));d.on("pageerror",e=>errs.push("ERR "+e.message.slice(0,300)));
await d.goto(`chrome-extension://${id}/popup/index.html?uilocation=popout`);await d.waitForTimeout(25000);await d.screenshot({path:"/tmp/d-"+process.argv[2]+".png"}).catch(()=>{});L("direct:",d.url().slice(50),String(await cap(d.evaluate(()=>document.body.innerText.slice(0,200)),"t")).replace(/\n/g," / "),errs.slice(0,8));process.exit(0)})().catch(e=>{L(e.message);process.exit(1)})
