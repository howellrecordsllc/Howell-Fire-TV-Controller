const { chromium }=require('playwright');
const assert=require('node:assert/strict');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const src=pathToFileURL(path.resolve(__dirname,'../ui/index.html')).href;
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME||undefined,args:process.env.CHROME?['--no-sandbox']:[]});
 try{
 const page=await b.newPage({viewport:{width:1220,height:750}});
 const errors=[];page.on('pageerror',e=>errors.push(e));
 page.setDefaultTimeout(3000);
 await page.addInitScript(()=>{
  window.sent=[];
  window.__TAURI__={core:{invoke:async(name,{room,ip,op,arg})=>{
    if(name!=='remote')throw new Error('Bad command');
    window.sent.push([room,ip,op,arg]);
    await new Promise(r=>setTimeout(r,25));
    if(window.failOnce){const msg=window.failOnce;window.failOnce=null;throw msg}
    switch(op){
     case 'startup':return [{ip:'192.168.50.20',bound:false},{ip:'192.168.50.21',bound:false}];
     case 'inspect':return {kind:'Serial',model:'AFTTEST',id:'DemoID',ticket:'123',known:false};
     case 'approve':case 'link':return {apps:['com.amazon.firetv.youtube','com.netflix.ninja'],homes:[op==='link',true],tiles:Array(6).fill('')};
     case 'capture':return {component:'com.example.home/.Main'};
     default: if(window.rejectAction)throw 'Identity mismatch.';return true
    }
  }}}
 });
 await page.goto(src);
 const click=s=>page.locator(s).click(),press=k=>page.keyboard.press(k);
 const ready=()=>page.waitForFunction(()=>typeof busy==='boolean'&&!busy);
 const last=()=>page.evaluate(()=>window.sent.at(-1));
 const ck=k=>click('[data-key="'+k+'"]');
 async function checkComingSoon(){
  const before=await page.evaluate(()=>sent);
  assert.equal(await page.locator('.upcoming button:disabled').count(),5);
  for(const k of ['type','mic','mute','minus','plus']){
   const b=page.locator('[data-key="'+k+'"]');
   assert(await b.isDisabled());assert.match(await b.getAttribute('title'),/Coming soon/);
   const r=await b.boundingBox();
   await page.mouse.click(r.x+r.width/2,r.y+r.height/2,{clickCount:3});
  }
  await page.evaluate(async()=>{
   for(const name of ['type','mic','mute','minus','plus']){
    key(name);
    const el=document.querySelector('[data-key="'+name+'"]');
    if(el.onclick)throw Error('Listener attached to '+name);
    el.dispatchEvent(new MouseEvent('click',{bubbles:true}));
    if(await call('key',name).then(()=>true,()=>false))throw Error('Unexpected bridge call');
   }
   if(await call('text','example').then(()=>true,()=>false))throw Error('Sent text');
  });
  assert.equal(await page.isVisible('#dialog'),false);
  assert.equal(await page.locator('#words, #sendWords').count(),0);
  assert.deepEqual(await page.evaluate(()=>sent),before);
 }
 await ready();await checkComingSoon();
 if(process.env.SHOT)await page.screenshot({path:'build/disconnected.png'});
 assert.equal(await page.innerText('#modeName'),'ADB remote');
 assert.equal(await page.isDisabled('[data-key=right]'),true);
 await press('ArrowRight');assert.equal((await last())[2],'startup');
 async function connect(){
  await click('#connect');await click('#check');assert.match(await page.innerText('#issue'),/tick/);
  await click('#verified');await click('#check');await ready();await click('#match');await click('#approve');await ready();
  assert.equal(await page.innerText('#statusText'),'Connected')
 }
 await connect();
 await press('ArrowRight');await ready();
 assert.deepEqual(await last(),[0,'192.168.50.20','key','right']);
 assert.equal(await page.isDisabled('[data-index="1"]'),true);
 await click('[data-index="3"]');await ready();assert.deepEqual(await last(),[0,'192.168.50.20','launch','com.amazon.firetv.youtube']);
 await ck('howell');await click('#scan');await ready();await click('#save');await ready();await ck('howell');await ready();assert.equal((await last())[2],'home');
 await ck('power');await click('#cancel');assert.equal((await last())[2],'home');
 await ck('power');await click('#powerOK');await ready();assert.equal((await last())[3],'power');
 await checkComingSoon();
 await click('#channels');await ck('chup');await ready();assert.equal((await last())[3],'chup');
 await click('#media');await checkComingSoon();
 assert.equal(await page.innerText('#statusText'),'Connected');
 for(const k of ['rewind','play','forward']){
  await ck(k);await ready();assert.deepEqual(await last(),[0,'192.168.50.20','key',k]);
 }
 for(const [input,k] of [['ArrowRight','right'],['Enter','select'],['Escape','back']]){
  await press(input);await ready();assert.deepEqual(await last(),[0,'192.168.50.20','key',k]);
 }
 if(process.env.SHOT)await page.screenshot({path:'build/connected.png'});
 assert.equal(await page.evaluate(()=>window.sent.some(x=>x[0]===1)),false);
 await click('#r1');assert.equal(await page.isDisabled('[data-key=right]'),true);
 await connect();await checkComingSoon();await press('ArrowLeft');await ready();
 assert.deepEqual(await last(),[1,'192.168.50.21','key','left']);
 await page.evaluate(()=>window.rejectAction=true);
 await press('ArrowRight');await ready();assert.equal(await page.isDisabled('[data-key=right]'),true);
 const stuck='Disconnected. The ADB server on this PC is not responding. Windows networking may be stuck: restart the PC (choose Restart, not Shut down), then reconnect.';
 const approval='Disconnected. On the TV, allow USB debugging for this PC (tick Always allow), then reconnect.';
 for(const message of [stuck,approval]){
  await click('#connect');await click('#verified');
  await page.evaluate(s=>window.failOnce=s,message);
  await click('#check');await ready();
  assert.equal(await page.innerText('#issue'),message);
  assert.equal(await page.isDisabled('[data-key=right]'),true);
  await click('#cancel');
 }
 await connect();
 await page.evaluate(s=>window.failOnce=s,stuck);
 const count=(await page.evaluate(()=>window.sent.length));
 await press('ArrowRight');await ready();
 assert.equal(await page.innerText('#feedback'),stuck);
 assert.equal(await page.innerText('#statusText'),'Disconnected');
 assert.equal(await page.isDisabled('[data-key=right]'),true);
 assert.equal(await page.evaluate(()=>window.sent.length),count+1);
 assert.deepEqual(errors,[]);
 console.log('PASS  ADB server and approval messages, disconnected controls and no replay');
 console.log('PASS  mocked desktop handshake, scoped actions, zero IPC for deferred controls, links, power, media, channels and mismatch lock');
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
