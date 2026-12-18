const {chromium} = require('playwright');
const assert = require('node:assert/strict');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const src=pathToFileURL(path.resolve(__dirname,'../ui/index.html')).href;
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||undefined,args:process.env.CHROME?['--no-sandbox']:[]});
 try{
 const p=await browser.newPage({viewport:{width:1220,height:720}}); p.setDefaultTimeout(3500);
 const errors=[];p.on('pageerror',err=>errors.push(String(err)));
 await p.addInitScript(()=>{
  window.calls=[];
  window.__TAURI__={core:{invoke:async(_,v)=>{
    window.calls.push(v.op);
    if(v.op==='startup')return [{ip:'192.168.50.20',bound:false},{ip:'192.168.50.21',bound:false}];
    if(v.op==='adb_list')return {candidates:window.empty?[]:['C:\\Users\\User\\platform-tools\\adb.exe'],chosen:null};
    if(v.op==='inspect')throw 'ADB setup needed. Select an existing adb.exe or import Google’s Windows Platform Tools ZIP.';
    if(v.op==='adb_pick')return {index:1,path:'C:\\Users\\User\\Downloads\\platform-tools-latest-windows.zip'};
    if(v.op==='adb_use')return {version:'Version 37.0',path:'C:\\Users\\User\\platform-tools\\adb.exe'};
    throw 'Unexpected operation';
  }}}
 });
 await p.goto(src);
 const click=id=>p.locator('#'+id).click();
 await click('connect');await click('verified');await click('check');
 await p.waitForSelector('#candidate0');
 if(process.env.SHOT)await p.screenshot({path:'build/setup-preview.png'});
 await click('candidate0');await click('useAdb');await click('connectNow');
 assert.equal(await p.locator('#verified').isChecked(),false);
 assert.deepEqual(await p.evaluate(()=>window.calls),['startup','inspect','adb_list','adb_use']);
 await p.evaluate(()=>window.empty=true);
 await click('adbSetup');await click('browseAdb');await click('useAdb');
 assert.equal(await p.innerText('#dlgTitle'),'ADB is ready');await click('connectNow');await click('cancel');
 assert.equal(await p.locator('[data-key=right]').isDisabled(),true);
 assert.deepEqual(errors,[]);console.log('PASS  missing ADB recovery, EXE selection, ZIP selection, fresh IP confirmation and idle remote');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
