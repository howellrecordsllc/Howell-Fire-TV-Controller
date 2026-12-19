// Run after cargo test --locked. Optionally set TEST_BINARY to the Rust unit-test executable.
const {chromium,webkit}=require('playwright'),assert=require('node:assert/strict'),path=require('node:path'),{pathToFileURL}=require('node:url'),jsQR=require(process.env.JSQR||'jsqr');
const cp=require('node:child_process');
const binary=process.env.TEST_BINARY||cp.execFileSync('cargo',['test','--manifest-path',path.resolve(__dirname,'../src-tauri/Cargo.toml'),'--no-run','--locked','--message-format=json'],{encoding:'utf8',maxBuffer:16000000}).trim().split('\n').map(line=>JSON.parse(line)).find(x=>x.executable&&x.profile.test&&x.target.name==='howell-fire-tv').executable;
const child=cp.spawn(binary,['--ignored','--exact','controller::browser::tests::fixture','--nocapture','--test-threads=1'],{stdio:['pipe','pipe','inherit']});
const queue=[];
require('node:readline').createInterface({input:child.stdout}).on('line',s=>{
 if(!s.includes('BRJSON'))return;
 const msg=JSON.parse(s.split('BRJSON')[1]),{resolve,reject}=queue.shift();
 if(msg.Err)reject(Error(msg.Err));else resolve(msg.Ok)
});
function rpc(v){return new Promise((resolve,reject)=>{queue.push({resolve,reject});child.stdin.write(JSON.stringify(v)+'\n')})}
const log=()=>rpc({op:'log'});
const errors=[];
async function run(){
 const b=await chromium.launch({executablePath:process.env.CHROME,args:['--no-sandbox','--no-proxy-server']});
 let second;
 try{
 const desktop=await b.newPage({viewport:{width:1220,height:780}});
 const watch=p=>{p.setDefaultTimeout(5100);p.on('pageerror',e=>{errors.push(e);console.error(e)})};watch(desktop);
 await desktop.exposeFunction('bridge',(name,d)=>rpc(name==='browser_admin'?d:{op:'desktop',data:d}));
 await desktop.addInitScript(()=>{
  localStorage.setItem('howell.appearance.v1',JSON.stringify({rooms:[{name:'Bedroom',title:'Howell Family Bedroom'},{name:'Lounge',title:'Living Room'}]}));
  window.__TAURI__={core:{invoke:window.bridge}};
 });
 await desktop.goto(pathToFileURL(process.env.PAGE||path.resolve(__dirname,'../ui/index.html')).href);
 const ready=()=>desktop.waitForFunction(()=>!busy);
 await ready();
 assert.equal((await rpc({op:'status'})).on,false);
 for(const id of ['connect','verified','check','match','approve']){await desktop.click('#'+id);await ready()}
 await desktop.click('#brBtn');await desktop.click('#brStart');await desktop.waitForSelector('#brQR');
 const {pixels,n}=await desktop.locator('#brQR').evaluate(c=>({pixels:Array.from(c.getContext('2d').getImageData(0,0,c.width,c.height).data),n:c.width}));
 const url=jsQR(Uint8ClampedArray.from(pixels),n,n).data;
 const origin=new URL(url).origin;
 assert.match(url,/^http:\/\/127\.0\.0\.1:\d+\/#pair=[0-9a-f]{32}$/);
 const shot=async(p,file)=>{if(process.env.SHOTS)await p.screenshot({path:path.join(process.env.SHOTS,file+'.png')})};
 await shot(desktop,'panel');
 const request=async(route,data,auth='',from=origin)=>fetch(origin+'/'+route,{method:'POST',headers:{Origin:from,'Content-Type':'application/json',Authorization:'Bearer '+auth},body:JSON.stringify(data)});
 assert.equal((await request('state',{})).status,401);
 assert.equal((await request('pair',{token:url.split('=')[1]},'','http://outside.invalid')).status,403);
 const phone=await b.newPage({viewport:{width:390,height:844},isMobile:true,hasTouch:true,userAgent:'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari/604.1'});
 watch(phone);
 const choose=async(p,index)=>{await p.waitForSelector('#room option:nth-child(3)',{state:'attached',timeout:2000}).catch(()=>{});await p.selectOption('#room',{index});await ok(p)};
 const ok=p=>p.waitForFunction(()=>!document.querySelector('#pad').disabled&&!locked&&pass&&document.querySelector('#status').classList.contains('ok'));
 await phone.goto(url);
 await phone.waitForFunction(()=>document.querySelector('#room').options.length===3);
 assert.equal(phone.url(),origin+'/');
 assert.equal((await request('pair',{token:url.split('=')[1]})).status,410);
 await choose(phone,1);
 assert.match(await phone.locator('#room option:checked').textContent(),/Howell Family Bedroom/);
 await phone.waitForSelector('#quick img');
 await shot(phone,'phone');
 const press=async(p,k)=>{const response=p.waitForResponse(r=>r.url()===origin+'/press');const el=p.locator('[data-key="'+k+'"]'),box=await el.boundingBox(),pt={up:[.5,.16],left:[.16,.5],down:[.5,.84],right:[.84,.5]}[k];await el.tap(pt?{position:{x:box.width*pt[0],y:box.height*pt[1]}}:{});assert.equal((await response).status(),200);await ok(p)};
 const check=async(ip,cmd)=>{const a=(await log()).filter(x=>x[3]&&/input keyevent|am start/.test(x[3])).at(-1);assert.equal(a[1],'192.168.50.'+ip+':5555');assert(a[3].includes(cmd),cmd)};
 await press(phone,'right');await check(20,'keyevent 22');
 console.log('PASS Desktop panel QR decoded, cross-origin refused, one-use QR, Bedroom Right');
 for(const [width,height] of [[320,660],[390,844],[720,740],[844,390],[1180,820]]){
  await phone.setViewportSize({width,height});assert(await phone.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  if(width===720)await shot(phone,'wide')
 }
 await phone.setViewportSize({width:390,height:844});
 await phone.selectOption('#room',{index:1});await ok(phone);
 assert.match(await phone.innerText('#status'),/Lounge/);
 for(const [k,code] of Object.entries({left:21,up:19,down:20,select:23,back:4,menu:82,rewind:89,play:85,forward:90})){
  await press(phone,k);await check(21,'keyevent '+code)
 }
 await press(phone,'home');await check(21,'com.amazon.tv.launcher');
 await phone.tap('#all');await phone.fill('#query','you');await phone.tap('#grid .tile');await ok(phone);await check(21,'com.amazon.firetv.youtube/.Launch');
 await desktop.click('#close');await desktop.keyboard.press('ArrowRight');await ready();await check(20,'keyevent 22');
 console.log('PASS room switch, navigation, playback, Home, installed app search, independent desktop Right');
 await desktop.click('#brBtn');await desktop.click('#brNew');await desktop.waitForSelector('#brCode');
 const code=(await desktop.innerText('#brCode')).replace(/ /g,'');
 second=process.env.WEBKIT?await webkit.launch({executablePath:process.env.WEBKIT}):b;
 const other=await second.newPage({viewport:{width:412,height:830},isMobile:true,hasTouch:true});
 watch(other);await other.goto(origin);assert.equal(await other.locator('#room option').count(),0);
 await other.fill('#pin',code);await other.tap('#join');await choose(other,1);
 await press(other,'right');await check(20,'keyevent 22');
 await press(phone,'right');await check(21,'keyevent 22');
 console.log('PASS manual pairing and independent simultaneous browsers',second===b?'Chromium':'WebKit + Chromium');
 await phone.context().setOffline(true);
 await phone.waitForFunction(()=>document.querySelector('#status').textContent.includes('unreachable'));
 assert(await phone.isDisabled('[data-key=right]'));
 await phone.context().setOffline(false);await ok(phone);
 assert.match(await phone.innerText('#status'),/Lounge/);
 await rpc({op:'offline',value:true});await phone.tap('[data-key=back]');
 await phone.waitForFunction(()=>document.querySelector('#status').textContent.includes('offline'));
 const before=(await log()).length;
 await rpc({op:'offline',value:false});await phone.waitForTimeout(2400);assert.equal((await log()).length,before);
 await phone.tap('#retry');await ok(phone);
 const k=await phone.evaluate(()=>key);
 await desktop.locator('.brLine').filter({hasText:'iPhone'}).locator('button').click();
 assert.equal((await request('state',{},k)).status,401);
 await phone.waitForSelector('#pair');await press(other,'select');await check(20,'keyevent 23');
 await desktop.click('#brOff');await desktop.waitForSelector('#brStart');await assert.rejects(fetch(origin));
 await other.waitForFunction(()=>document.querySelector('#status').textContent.includes('unreachable'));
 assert(await other.isDisabled('[data-key=up]'));
 await desktop.click('#close');await desktop.keyboard.press('ArrowLeft');await ready();await check(20,'keyevent 21');
 assert.deepEqual(errors,[]);console.log('PASS TV offline, no replay, reconnect, individual revocation, listener shutdown, PC lost and desktop Left after shutdown')
 }finally{if(second&&second!==b)await second.close();await b.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>child.stdin.end());
