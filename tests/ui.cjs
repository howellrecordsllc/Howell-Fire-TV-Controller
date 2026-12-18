const { chromium }=require('playwright');
const assert=require('node:assert/strict');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const src=pathToFileURL(path.resolve(__dirname,'../ui/index.html')).href;
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME||undefined,args:process.env.CHROME?['--no-sandbox']:[]});
 try {
 const page=await b.newPage({viewport:{width:1366,height:768}});
 page.setDefaultTimeout(3500);
 const pending=[],req=[];
 page.on('pageerror',e=>pending.push(e));page.on('request',r=>{if(r.url().startsWith('http'))req.push(r.url())});
 const title=()=>page.locator('#headline').innerText(),press=k=>page.keyboard.press(k);
 const click=id=>page.locator(id).click();
 await page.goto(src);await page.evaluate(()=>document.fonts.ready);
 assert.equal(await title(),'Netflix');
 await click('#r0');await press('ArrowRight');assert.equal(await title(),'Prime Video');assert.match(await page.innerText('#other'),/Living Room.*Netflix/s);
 console.log('PASS  Bedroom Right = Prime Video, Living Room = Netflix');
 await click('#r1');assert.equal(await title(),'Netflix');
 await click('[data-key=right]');await click('[data-key=right]');assert.equal(await title(),'Paramount+');
 await click('#r0');assert.equal(await title(),'Prime Video');
 await press('Enter');assert.match(await page.innerText('#caption'),/Back/);await press('Escape');assert.match(await page.innerText('#caption'),/Select/);
 await press('ArrowDown');await press('Enter');assert.equal(await page.locator('#packages button[data-grid]').count(),12);
 await click('#packages button[data-pkg="com.amazon.firetv.youtube"]');assert.equal(await title(),'YouTube');
 await click('[data-key=back]');await press('ArrowDown');await press('ArrowRight');assert.equal(await title(),'Settings');
 await press('ArrowUp');await click('#fire');assert.equal(await title(),'Fire TV Home');await click('[data-key=howell]');assert.equal(await title(),'YouTube');
 await click('#edit');await page.fill('#address','8.8.8.8');await click('#check');assert.match(await page.innerText('#issue'),/private/);
 await page.fill('#address','192.168.50.21');await click('#check');assert.match(await page.innerText('#issue'),/other room/);
 await page.fill('#address','192.168.1.111');await press('ArrowLeft');await click('#check');assert.equal(await page.innerText('#ip'),'192.168.1.111');assert.equal(await title(),'YouTube');
 await click('#mode');await click('#reset');assert.equal(await title(),'Netflix');
 const ck=k=>click('[data-key="'+k+'"]');
 assert.equal(await page.locator('.upcoming button:disabled').count(),5);
 assert.equal(await page.locator('.upcoming span').count(),2);
 for(const k of ['type','mic','mute','minus','plus']){
  const target=page.locator('[data-key="'+k+'"]');
  assert(await target.isDisabled());
  assert.match(await target.getAttribute('aria-label'),/Coming soon/);
  await target.evaluate(el=>el.click());
 }
 await click('#keyboard');assert.match(await page.innerText('#body'),/Coming soon/);await press('Escape');
 await ck('play');await ck('forward');await ck('rewind');
 await ck('menu');await click('#openApps');assert.equal(await page.locator('#packages button[data-grid]').count(),12);await press('Escape');
 await ck('quick');await click('#openSet');assert.equal(await title(),'Settings');await press('Escape');await press('ArrowUp');
 await click('#channels');await ck('chup');await ck('chdown');await ck('guide');await click('#g2');await ck('pad');await click('#n3');await click('#n8');await click('#nEnter');assert.match(await page.innerText('#toast'),/38/);
 await click('#shortcuts');await click('#goFire');assert.equal(await title(),'Fire TV Home');await click('#goHowell');assert.equal(await title(),'Netflix');
 await click('#media');await ck('power');assert.equal(await title(),'TV asleep');assert(await page.isDisabled('[data-key=right]'));
 await click('#r1');assert.equal(await title(),'Netflix');
 assert.deepEqual(await page.evaluate(()=>[current().channel,current().playing]),[1,false]);
 await click('#r0');await ck('power');
 assert.deepEqual(await page.evaluate(()=>[current().channel,current().playing]),[38,true]);
 console.log('PASS  deferred controls, keypad, media, power, channels and room isolation');
 for (const [width,height] of [[360,760],[390,844],[768,1024],[875,720],[880,700],[945,690],[1071,800],[1220,760],[1366,768],[1920,1080]]){
  await page.setViewportSize({width,height});
  const dims=await page.evaluate(()=>[document.documentElement.scrollWidth,document.querySelector('.dial').offsetHeight,document.querySelector('.panel').offsetHeight]);
  assert.equal(await page.evaluate(()=>[...document.querySelectorAll('.upcoming')].every(group=>{
   const r=group.getBoundingClientRect(),tag=group.querySelector('span').getBoundingClientRect();
   return tag.width<=r.width && tag.bottom<=r.bottom && [...group.querySelectorAll('svg')].every(icon=>icon.getBoundingClientRect().bottom<=tag.top+1)
  })),true,'Coming soon layout at '+width);
  assert.equal(dims[0],width);assert(dims[1]<dims[2]);
 }
 assert.equal(await page.evaluate(()=>Array.from(document.images).every(i=>i.complete&&i.naturalWidth>0)),true);
 assert.deepEqual(req,[]);assert.deepEqual(pending,[]);
 console.log('PASS  keyboard, mouse, home screens, IP validation, offline assets, 10 window sizes');
 } finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
