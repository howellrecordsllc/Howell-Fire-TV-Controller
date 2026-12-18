// Room labels are presentation only. This test runs on the ordinary UI, or on
// the packaged Tauri page with a fake bridge. No physical TV is contacted.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const path=require('node:path');
const {pathToFileURL}=require('node:url');
const src=pathToFileURL(path.resolve(__dirname,'../ui/index.html')).href;
const store='howell.appearance.v1';
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,args:process.env.CHROME?['--no-sandbox']:[]});
 try{
 const p=await browser.newPage({viewport:{width:1220,height:780}});
 const errors=[];
 p.on('pageerror',e=>errors.push(String(e)));
 p.on('request',r=>{if(/^https?:/.test(r.url()))errors.push(r.url())});
 p.setDefaultTimeout(5000);
 await p.addInitScript(()=>{
  window.calls=[];
  window.__TAURI__={core:{invoke:async(name,{op,room,ip,arg})=>{
   if(name!=='remote')throw Error('Unexpected IPC');
   window.calls.push([op,room,ip,arg]);
   if(op==='startup')return [{ip:'192.168.50.20',bound:true},{ip:'192.168.50.21',bound:true}];
   if(op==='inspect')return {kind:'Serial',model:'AFTTEST',id:'DemoID',ticket:'ok',known:true};
   if(op==='approve')return {apps:['com.amazon.firetv.youtube'],homes:[true,true],tiles:Array(6).fill('')};
   if(['ping','home','key','launch'].includes(op))return true;
   throw Error('Unexpected operation '+op)
  }}}
 });
 const click=s=>p.locator(s).click(),text=s=>p.textContent(s),press=k=>p.keyboard.press(k);
 const fill=(s,v)=>p.fill(s,v),ready=()=>p.waitForFunction(()=>typeof busy==='boolean'&&!busy);
 const open=async()=>{await click('#appearanceBtn');await click('#apShowRooms')};
 const calls=()=>p.evaluate(()=>window.calls);
 const saved=()=>p.evaluate(k=>JSON.parse(localStorage.getItem(k)),store);
 const link=async()=>{await click('#connect');await click('#verified');await click('#check');await ready();await click('#match');await click('#approve');await ready()};
 const read=async()=>Promise.all(['#r0','#r1','#tvTitle','#ip'].map(text));
 await p.goto(src);await ready();
 // Seed an old profile once after navigation. Never write fixtures in the
 // document creation hook, which would interfere with the reload being tested.
 await p.evaluate(key=>localStorage.setItem(key,JSON.stringify({theme:{id:'aurora'},custom:{}})),store);
 await p.reload();await ready();
 const original=['Bedroom','Living Room','Howell Family Bedroom','192.168.50.20'];
 assert.deepEqual(await read(),original);
 assert.equal(await p.getAttribute('body','data-finish'),'gradient');
 await link();
 await open();
 assert.equal(await p.isVisible('#apSelected0'),true);
 assert.equal(await p.isVisible('#apSelected1'),false);
 assert.equal(await text('#apAddress1'),'192.168.50.21');
 const log=await calls();
 await fill('#tabName0','  Studio  ');await fill('#displayName0','Howell Records Studio');
 await fill('#tabName1','Lounge');await fill('#displayName1','Movie Night');
 await press('ArrowLeft');await press('ArrowUp');await press('Enter');
 assert.deepEqual(await read(),['Studio','Lounge','Howell Records Studio',original[3]]);
 assert.deepEqual(await calls(),log);
 await press('Escape');assert.deepEqual(await read(),original);assert.equal((await saved()).rooms,undefined);
 await open();
 for(const input of ['','#','   ','\u200B',' lIving    ROOM ']){
  await fill('#tabName0',input);assert.equal(await p.isDisabled('#apApply'),input!=='#')
 }
 await click('#apShowColors');await click('[data-library=solid]');await click('[data-preset=austin]');
 assert.equal(await p.isDisabled('#apApply'),true);
 await click('#apShowRooms');await fill('#tabName0','Studio');await fill('#displayName0','  ');assert(await p.isDisabled('#apApply'));
 await fill('#displayName0','Howell Records Studio');await fill('#tabName1','D&A <TV>');await fill('#displayName1','映画 & Chill');
 assert.equal(await p.isDisabled('#apApply'),false);
 await click('#apApply');await ready();assert.deepEqual(await calls(),log);
 assert.deepEqual((await saved()).rooms,[{name:'Studio',title:'Howell Records Studio'},{name:'D&A <TV>',title:'映画 & Chill'}]);
 assert.equal((await saved()).theme.id,'austin');
 assert.equal(await text('#statusText'),'Connected');assert.equal(await text('#otherLabel'),'D&A <TV>');
 await press('ArrowRight');await ready();assert.deepEqual((await calls()).at(-1),['key',0,original[3],'right']);
 await click('#all');assert.equal(await text('.catalog .caption b'),'Studio');await press('Escape');
 await click('#r1');assert.deepEqual(await read(),['Studio','D&A <TV>','映画 & Chill','192.168.50.21']);
 await click('#connect');assert.equal(await text('#dlgTitle'),'D&A <TV> address');assert.match(await text('#body'),/D&A <TV>/);assert.equal(await p.locator('tv').count(),0);
 await click('#cancel');await link();
 await open();assert(await p.isVisible('#apSelected1'));await click('#apReset');
 assert.equal(await text('#r1'),'Living Room');await click('#apCancel');
 assert.equal(await text('#r1'),'D&A <TV>');assert.equal(await text('#tvTitle'),'映画 & Chill');
 await click('[data-index="3"]');await ready();assert.deepEqual((await calls()).at(-1),['launch',1,'192.168.50.21','com.amazon.firetv.youtube']);
 await p.reload();await ready();
 assert.deepEqual(await read(),['Studio','D&A <TV>','Howell Records Studio',original[3]]);
 assert.equal((await saved()).rooms[1].title,'映画 & Chill');
 assert.equal(await text('#statusText'),'Disconnected');
 await click('#appearanceBtn');await click('#apReset');await click('#apApply');assert.equal(await text('#r0'),'Studio');
 assert.equal((await saved()).theme.id,'howell');
 await open();
 await fill('#tabName0','W'.repeat(20));await fill('#tabName1','M'.repeat(20));await fill('#displayName0','W'.repeat(48));
 for(const [width,height] of [[380,570],[390,844],[688,710],[875,720],[981,670],[1040,740],[1220,780],[1280,800],[1920,1080]]){
  await p.setViewportSize({width,height});
  const valid=await p.evaluate(()=>{
   const box=id=>document.querySelector(id).getBoundingClientRect();
   const a=box('#apApply'),s=document.querySelector('#apScroll');
   return [a.right<=innerWidth,a.bottom<=innerHeight,s.scrollWidth<=s.clientWidth+1,
    document.documentElement.scrollWidth<=innerWidth,box('#tvTitle').right<=box('#clock').left||box('#clock').width===0,
    box('#r1').right<=box('#appearance').left||box('#r1').width===0];
  });
  assert(valid.every(Boolean),width+'px layout '+valid)
 }
 await click('#apReset');await click('#apShowColors');await click('[data-preset=ember]');await click('#apApply');
 assert.deepEqual(await read(),original);assert.equal((await saved()).theme.id,'ember');
 assert.deepEqual((await calls()).map(x=>x[0]),['startup']);
 await p.evaluate(k=>{const data=JSON.parse(localStorage.getItem(k));data.rooms=[{id:1,ip:'192.168.50.21',name:'Studio',title:'My TV',ready:true},{name:'Den',title:'The den'}];localStorage.setItem(k,JSON.stringify(data))},store);
 await p.reload();await ready();assert.deepEqual(await read(),['Studio','Den','My TV',original[3]]);
 assert.equal(await text('#statusText'),'Disconnected');
 await p.evaluate(k=>{const data=JSON.parse(localStorage.getItem(k));data.rooms[0].title=null;localStorage.setItem(k,JSON.stringify(data))},store);
 await p.reload();await ready();assert.deepEqual(await read(),original);assert.equal((await saved()).theme.id,'ember');
 assert.deepEqual(errors,[]);
 console.log('PASS  names, preview and undo, existing settings, independent resets, validation, nine sizes, reload and stable room routing');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
