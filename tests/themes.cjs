// The optional standalone preview is tested as an ordinary offline file.
// Without an argument this exercises the Tauri page with a mock transport.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const standalone=process.argv[2];
const src=pathToFileURL(standalone?path.resolve(standalone):path.resolve(__dirname,'../ui/index.html')).href;
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,args:process.env.CHROME?['--no-sandbox']:[]});
 try {
  const page=await browser.newPage({viewport:{width:1220,height:780}});
  page.setDefaultTimeout(4500);
  const errors=[];
  page.on('pageerror',e=>errors.push(String(e)));
  page.on('request',r=>{if(/^https?:/.test(r.url()))errors.push(r.url())});
  await page.addInitScript(()=>{
   window.logCalls=[];
   window.__TAURI__={core:{invoke:async(name,{op,ip,room,arg})=>{
    logCalls.push([op,room,ip,arg]);
    if(op==='startup')return [{ip:'',bound:false},{ip:'',bound:false}];
    if(op==='inspect')return {kind:'Serial',model:'AFTTEST',id:'DemoID',ticket:'123',known:false};
    if(op==='approve')return {apps:['com.netflix.ninja'],homes:[false,true],tiles:Array(6).fill('')};
    if(op==='key')return true;
    throw Error('Unexpected '+op);
   }}};
  });
  const click=s=>page.locator(s).click(), press=k=>page.keyboard.press(k);
  const ready=()=>page.waitForFunction(()=>typeof busy==='boolean'&&!busy);
  const log=()=>page.evaluate(()=>window.logCalls);
  const stored=()=>page.evaluate(()=>JSON.parse(localStorage.getItem('howell.appearance.v1')));
  const style=()=>page.evaluate(()=>document.body.style.cssText);
  const panel=()=>page.isVisible('#appearance');
  const open=async()=>{await ready();if(!await panel())await click('#appearanceBtn')};
  await page.goto(src);await ready();
  assert.equal(await panel(),!!standalone);
  if(!standalone){
   assert.equal(await page.innerText('#ip'),'Set address');
   await click('#connect');assert.equal(await page.inputValue('#address'),'');
   await page.fill('#address','192.168.50.20');await click('#verified');await click('#check');await ready();
   await click('#match');await click('#approve');await ready();assert.equal(await page.innerText('#statusText'),'Connected');
   await click('#manage');await click('#themeSettings');
  }else assert.deepEqual(await log(),[]);
  const previous=await log();
  assert.equal(await panel(),true);
  await press('ArrowRight');await press('ArrowLeft');await press('MediaPlayPause');
  await page.evaluate(()=>window.dispatchEvent(new Event('focus')));
  assert.deepEqual(await log(),previous);
  const seen=new Set();
  for(const group of ['solid','matte','gradient']){
   await click('[data-library="'+group+'"]');
   const ids=await page.locator('#apGrid button').evaluateAll(list=>list.map(b=>b.dataset.preset));
   assert.equal(ids.length,8);
   for(const id of ids){
    seen.add(id);await click('[data-preset="'+id+'"]');
    assert.equal(await page.getAttribute('body','data-finish'),id==='howell'?null:group);
    assert.equal(await page.locator('[data-preset][aria-pressed=true]').count(),1);
    assert.equal(await page.evaluate(()=>getComputedStyle(document.querySelector('.mist')).background!=='none'),true);
   }
  }
  assert.equal(seen.size,24);assert.equal(await stored(),null);
  await click('[data-preset=aurora]');await click('#apTweak');
  await page.fill('#apHex','#0Z');assert(await page.isDisabled('#apApply'));
  await click('[data-library=solid]');assert(!await page.isDisabled('#apApply'));
  await click('[data-library=custom]');assert.equal(await page.inputValue('#apHex'),'#12294E');
  await click('#apThird');assert.equal(await page.locator('[data-stop]').count(),3);
  await click('#apFlip');assert.equal(await page.inputValue('#apHex'),'#5DE9B0');
  await click('#apThird');assert.equal(await page.locator('[data-stop]').count(),4);
  await page.fill('#apHex','aabbcc');await page.focus('#apAngle');await press('ArrowRight');
  assert.equal(await page.innerText('#apDegrees'),'35°');
  await click('[data-stop=accent]');await page.fill('#apHex','#000000');
  await page.waitForFunction(()=>getComputedStyle(document.querySelector(".dial button.select")).backgroundColor==="rgb(0, 0, 0)");
  assert.deepEqual(await page.locator('.dial button.select').evaluate(el=>[getComputedStyle(el).backgroundColor,getComputedStyle(el).color]),['rgb(0, 0, 0)','rgb(255, 255, 255)']);
  await click('#apApply');assert(!await panel());
  const after=await style(),saved=await stored();
  assert.deepEqual(saved.theme.colors,['#5DE9B0','#AABBCC','#12294E']);
  assert.equal(saved.theme.angle,35);assert.equal(saved.theme.accent,'#000000');
  await open();await click('#apPlane');await page.focus('#apPlane');await press('Shift+ArrowUp');
  await page.focus('#apHue');await press('ArrowRight');assert.notEqual(after,await style());
  await press('Escape');assert(!await panel());assert.equal(after,await style());
  await open();await click('#apReset');assert.equal(await style(),'');await click('#apCancel');assert.equal(after,await style());
  assert.deepEqual(await log(),previous);
  if(!standalone){await press('ArrowRight');await ready();assert.deepEqual((await log()).at(-1),['key',0,'192.168.50.20','right'])}
  else{await press('ArrowRight');assert.equal(await page.innerText('#headline'),'Prime Video');assert.deepEqual(await log(),[])}
  await page.reload();await open();assert.equal(await style(),after);
  assert.equal(await page.inputValue('#apHex'),'#5DE9B0');
  for(const [width,height] of [[360,740],[390,844],[380,570],[820,920],[980,670],[981,700],[1040,670],[1220,780],[1920,1080]]){
    await page.setViewportSize({width,height});
    const dims=await page.evaluate(()=>{const q=s=>document.querySelector(s),b=q('#apApply').getBoundingClientRect();return [q('#apScroll').scrollWidth-q('#apScroll').clientWidth,Math.round(b.bottom)<=innerHeight,b.right<=innerWidth,q('#apScroll').clientHeight>80,document.documentElement.scrollWidth<=innerWidth]});
    assert.deepEqual(dims,[0,true,true,true,true],width+'x'+height+' '+dims);
  }
  await click('#apReset');await click('#apApply');assert.equal((await stored()).theme.id,'howell');
  await open();await click('[data-library=custom]');assert.equal(await page.inputValue('#apHex'),'#5DE9B0');
  for(const f of ['matte','solid']){
   await click('#apFinish [data-finish='+f+']');await page.fill('#apHex','#FFFFFF');
   assert.equal(await page.getAttribute('body','data-bright'),'true');
   await page.fill('#apHex','#000000');assert.equal(await page.getAttribute('body','data-bright'),'false');
   await click('#apApply');await open();assert.equal(await page.inputValue('#apHex'),'#000000');
  }
  await click('#apClose');
  await page.evaluate(()=>localStorage.setItem('howell.appearance.v1','{"theme":{"id":"custom","finish":"solid","accent":"red","colors":["bad"],"angle":0}}'));
  await page.reload();await ready();assert.equal(await style(),'');
  assert.deepEqual(errors,[]);
  console.log('PASS  '+(standalone?'Offline HTML':'Mock desktop')+' • 24 themes, inputs, persistence, contrast, cancellation, keyboard isolation, reset and 9 sizes');
 } finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
