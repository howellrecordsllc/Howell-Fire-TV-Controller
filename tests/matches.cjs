// Verify only the desktop IPC contract. These tests never use ADB or contact a TV.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const path=require('node:path');
const {pathToFileURL}=require('node:url');
const fixture=require('../App-matches.json');
const ids=Object.keys(fixture),pending=ids.filter(id=>fixture[id].check);
const src=pathToFileURL(path.resolve(__dirname,'../ui/index.html')).href;
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,args:process.env.CHROME?['--no-sandbox']:[]});
 try{
  const p=await browser.newPage({viewport:{width:1220,height:780}});p.setDefaultTimeout(6000);
  const failures=[];
  p.on('pageerror',e=>failures.push(String(e)));p.on('request',r=>{if(/^https?:/.test(r.url()))failures.push(r.url())});
  const home='com.tvhome.launcher';
  await p.addInitScript(({ids,home})=>{
   window.calls=[];
   window.__TAURI__={core:{invoke:async(name,{room,ip,op,arg})=>{
    if(name!=='remote')throw Error('Unexpected IPC');
    window.calls.push([room,ip,op,arg]);
    if(op==='startup')return [{ip:'192.168.50.20',bound:false},{ip:'192.168.50.21',bound:false}];
    if(op==='inspect')return {kind:'Serial',model:'AFTTEST',id:'Demo'+room,ticket:'123',known:false};
    if(op==='approve')return {apps:room?[home,'com.amazon.avod']:ids,tiles:Array(6).fill(''),homes:[true,true]};
    if(['launch','ping','home'].includes(op))return true;
    throw Error('Unexpected operation '+op);
   }}};
  },{ids,home});
  const click=s=>p.locator(s).click(),tile=id=>'#packages button[data-pkg="'+id+'"]';
  const log=()=>p.evaluate(()=>window.calls),ready=()=>p.waitForFunction(()=>typeof busy==='boolean'&&!busy);
  const connect=async()=>{await ready();await click('#connect');await click('#verified');await click('#check');await ready();await click('#match');await click('#approve');await ready();await click('#all')};
  await p.goto(src);await connect();
  assert.equal(ids.length,51);assert.equal(pending.length,8);
  assert.equal(await p.innerText('#appCount'),'51 apps');
  assert.equal(await p.locator('#packages .maybe').count(),8);
  assert.equal(await p.locator('#missing').count(),0);
  const before=await log();
  const titles=await p.evaluate(async()=>{
   const buttons=[...document.querySelectorAll('#packages button')];
   await Promise.all(buttons.map(b=>b.querySelector('img').decode()));
   return Object.fromEntries(buttons.map(b=>[b.dataset.pkg,b.querySelector('.libname').textContent]));
  });
  assert.deepEqual(titles,Object.fromEntries(ids.map(id=>[id,fixture[id].name])));
  for(const [term,pkg] of [['EPIX','com.epixnow.firetvapp'],['Bally Sports','com.foxsports.videogo'],['58f7b',ids[3]],['HappyKids','com.future.HappyKids'],['BWeather','com.bweather.forecast']]){
   await p.fill('#filter',term);assert.equal(await p.locator('#packages button').count(),1);assert.equal(await p.locator('#packages button').getAttribute('data-pkg'),pkg);
  }
  await p.fill('#filter',''); await click('#reviewApps');
  assert.equal(await p.locator('#packages button').count(),8);
  await click(tile(home));await click('#noChange');assert.equal(await p.locator('#packages button').count(),8);
  for (const pkg of pending){
   await click(tile(pkg));assert.equal(await p.innerText('#editInfo'),fixture[pkg].check);
   if(pkg===home){await p.fill('#artSearch','Howell Home');await click('#artOptions [data-grid=howell]')}
   await click('#saveIcon');
  }
  assert.match(await p.innerText('#packages'),/All suggestions reviewed/);
  await click('#editApps');
  assert.equal(await p.locator('#reviewApps').count(),0);assert.equal(await p.innerText(tile(home)),'Howell Home');
  assert.deepEqual(await log(),before);
  // Dispatch each button to the stub. Names, aliases and user artwork must not replace IDs.
  await p.evaluate(async ids=>{
   for(const id of ids){
    const button=[...document.querySelectorAll('#packages button')].find(x=>x.dataset.pkg===id);
    if(!button||!document.querySelector('dialog').open)throw Error('No button '+id);
    button.click();while(busy)await new Promise(resolve=>setTimeout(resolve,5));
    document.getElementById('all').click()
   }
  },ids);
  assert.deepEqual((await log()).slice(before.length),ids.map(id=>[0,'192.168.50.20','launch',id]));
  await p.keyboard.press('Escape');await click('#r1');await connect();
  assert.equal(await p.locator('#packages button').count(),2);
  assert.equal(await p.innerText(tile(home)),'Howell Home');assert.equal(await p.locator('#reviewApps').count(),0);
  await click(tile(home));await ready();assert.deepEqual((await log()).at(-1),[1,'192.168.50.21','launch',home]);
  await click('[data-key=howell]');await ready();assert.deepEqual((await log()).at(-1),[1,'192.168.50.21','home','0']);
  await click('#all');await click('#editApps');await click(tile(home));await click('#defaults');await click('#saveIcon');await click('#editApps');
  assert.equal(await p.innerText('#reviewApps'),'Review (1)');
  assert.equal(await p.innerText(tile(home)+' .libname'),'TV Home');
  assert.equal(await p.innerText(tile(home)+' .maybe'),'?');
  await p.reload();await ready();await p.evaluate(()=>{
    localStorage.setItem(overrideKey('com.peacock.peacockfiretv'),JSON.stringify({name:'Family Peacock',art:'',own:''}));
  });
  await connect();assert.equal(await p.innerText('#reviewApps'),'Review (1)');
  assert.equal(await p.innerText(tile('com.peacock.peacockfiretv')),'Family Peacock');
  assert.equal(await p.locator(tile('com.peacock.peacockfiretv')+' img').count(),1);
  for(const [width,height] of [[380,570],[390,844],[680,680],[1220,780],[1920,1080]]){
    await p.setViewportSize({width,height});
    assert(await p.evaluate(()=>['dialog','.catalog','#packages','.libbar'].every(sel=>{const el=document.querySelector(sel);return el.scrollWidth<=el.clientWidth+1})));
  }
  assert.deepEqual(failures,[]);
  console.log('PASS  51 names and decoded icons, each launch ID and room, 8 reviews, legacy search, prior preferences, reset, independent Home control, five window sizes');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
