'use strict';
const $=id=>document.getElementById(id);
const secret=new URLSearchParams(location.hash.slice(1)).get('pair');
if(location.hash)history.replaceState(null,'','/');
let key='',chosen='',pass='',rooms=[],locked=false,epoch=0,alive=false,blocked='',lastCheck=0,rendered='',lastSync=0;
let catalog={apps:{},images:{}};
const selection=()=>rooms.find(r=>r.id===chosen);
function save(){
 try{sessionStorage.setItem('howell',JSON.stringify({key,chosen}))}catch{}
}
function message(text,ok=false){
 $('status').textContent=text;$('status').className=ok?'ok':''
}
function freeze(stop){
 $('apps').disabled=$('pad').disabled=stop;
 if(stop)$('drawer').close()
}
function reset(text){
 epoch++;key=pass=chosen=rendered=blocked='';rooms=[];locked=alive=false;save();
 $('room').replaceChildren();$('grid').replaceChildren();$('quick').replaceChildren();
 $('pair').hidden=false;$('remote').hidden=$('leave').hidden=true;
 $('error').textContent=text;$('pin').value='';freeze(true)
}
async function api(path,body={},timeout=3600){
 const abort=new AbortController(),timer=setTimeout(()=>abort.abort(),timeout);
 try{
  const headers={'Content-Type':'application/json'};
  if(key)headers.Authorization='Bearer '+key;
  const response=await fetch('/'+path,{method:'POST',headers,body:JSON.stringify(body),credentials:'omit',redirect:'error',cache:'no-store',signal:abort.signal});
  const data=await response.json();
  if(!response.ok)throw Object.assign(new Error(data.error),{status:response.status});
  return data
 }finally{clearTimeout(timer)}
}
const lost='PC unreachable. Check Wi-Fi and Browser Remote on the PC.';
function fail(error){
 if(error.status===401)return reset(error.message);
 if(!error.status){alive=false;pass='';freeze(true);$('room').disabled=true;$('retry').hidden=false;message(lost);return}
 if(error.status===409||error.status===422){
  blocked=error.message;freeze(true);$('retry').hidden=false
 }
 message(error.message)
}
 const matches=[['com.netflix.ninja','com.netflix.mediaclient'],['com.amazon.avod','com.amazon.avod.thirdpartyclient','com.amazon.amazonvideo.livingroom'],['com.cbs.ott','com.cbs.app','com.cbs.ca'],['com.amazon.firetv.youtube','com.google.android.youtube.tv'],['com.disney.disneyplus'],['com.apple.atve.amazon.appletv','com.apple.atve.androidtv.appletv']];
function app(id){
 return Object.hasOwn(catalog.apps,id)?catalog.apps[id]:{name:id}
}
function tile(id){
 const {name,art}=app(id),btn=document.createElement('button'),label=document.createElement('span');
 btn.className='tile';btn.title=name;label.textContent=name;
 const src=catalog.images[art];
 if(src){const img=new Image();img.src=src;img.alt='';btn.append(img)}
 else{const icon=document.createElement('b');icon.textContent=name.replace(/^com\./,'').slice(0,2).toUpperCase();btn.append(icon)}
 btn.append(label);btn.onclick=()=>{$('drawer').close();act('launch',id)};
 return btn
}
function grid(){
 const filter=$('query').value.trim().toLowerCase();
 const ids=[...(selection()?.info?.apps||[])].filter(id=>(app(id).name+' '+id).toLowerCase().includes(filter)).sort((a,b)=>app(a).name.localeCompare(app(b).name));
 $('grid').replaceChildren(...ids.map(tile));
 if(!ids.length)$('grid').textContent='No apps found.'
}
$('all').onclick=()=>{
 $('drawerTitle').textContent=selection().title+' · All apps';$('query').value='';grid();$('drawer').showModal();$('close').focus()
};
$('query').oninput=grid;$('close').onclick=()=>$('drawer').close();
function display(){
 const r=selection(),info=r?.info;
 const stamp=JSON.stringify([chosen,rooms]);
 if(stamp!==rendered){
  rendered=stamp;
  const options=rooms.map(v=>new Option(rooms.some(x=>x!==v&&x.title===v.title)?v.name:v.title,v.id));
  if(!r)options.unshift(new Option(rooms.length?'Choose a TV':'No saved TVs',''));
  $('room').replaceChildren(...options);$('room').value=chosen;
  $('quick').replaceChildren();
  document.querySelector('[data-key=howell]').hidden=!info?.homes[0];
  if(info){
   const ids=matches.map((list,i)=>info.tiles[i]||list.find(id=>info.apps.includes(id))).filter(Boolean);
   const quick=[...new Set([...ids,...info.apps])].slice(0,6);
   $('quick').replaceChildren(...quick.map(tile));
   if($('drawer').open)grid()
  }
 }
 $('room').disabled=locked||!alive||!rooms.length;
 $('retry').hidden=!(r&&(!info||blocked))||locked;
 freeze(!alive||!info||!!blocked);
 if(!r)message(rooms.length?'Choose a saved TV.':'Verify a TV in the Windows controller first.');
 else if(blocked||!info)message(blocked||'TV offline. Reconnect to verify it.');
 else message('Connected · '+r.name,true)
}
function accept(data){
 alive=true;rooms=data.rooms;pass=data.pass;lastSync=Date.now();
 if(chosen&&!selection()){chosen='';save();blocked=''}
 display()
}
async function refresh(initial=false){
 if(!key||locked||document.hidden)return;
 const seq=++epoch;
 try{
  const data=await api('state');
  if(seq!==epoch)return;
  const previous=chosen;accept(data);
  if(initial&&rooms.length===1&&!chosen&&!previous){chosen=rooms[0].id;save();display()}
  if(initial&&selection())act('connect')
 }catch(e){if(seq===epoch)fail(e)}
}
async function act(action,appId){
 if(!key||locked||!alive||!selection()||document.hidden)return;
 if(action!=='connect'&&$('pad').disabled)return;
 if(!pass||Date.now()-lastSync>4600||Date.now()<lastSync){message('Refreshing connection. Tap again.');refresh();return}
 const seq=++epoch;
 locked=true;$('room').disabled=true;$('retry').hidden=true;
 if(action==='connect'){freeze(true);message('Checking TV identity…')}
 const data={action,room:chosen,pass,app:appId};pass='';
 try{
  const next=await api('press',data,action==='connect'?49000:9500);
  if(epoch!==seq)return;
  locked=false;lastCheck=Date.now();blocked='';accept(next)
 }catch(e){
  if(epoch!==seq)return;
  locked=false;$('room').disabled=false;fail(e);
  if(key&&alive)refresh()
 }
}
$('room').onchange=()=>{
 if(locked||!alive)return;
 chosen=$('room').value;$('room').blur();blocked='';save();display();if(chosen)act('connect')
};
$('retry').onclick=()=>alive&&pass?act('connect'):refresh(true);
document.querySelectorAll('[data-key]').forEach(b=>b.onclick=()=>act(b.dataset.key));
document.addEventListener('keydown',e=>{
 if(e.target.tagName==='SELECT'||$('drawer').open||$('pad').disabled||e.altKey||e.ctrlKey||e.metaKey)return;
 const action={ArrowRight:'right',ArrowLeft:'left',ArrowUp:'up',ArrowDown:'down',Enter:'select',Escape:'back',' ':'play'}[e.key];
 if(action&&!e.repeat&&!(e.target.tagName==='BUTTON'&&['Enter',' '].includes(e.key))){e.preventDefault();act(action)}
});
function openRemote(){
 $('pair').hidden=true;$('remote').hidden=$('leave').hidden=false;
 freeze(true);message('Contacting PC…');
 const session=key;
 api('catalog',{},12000).then(v=>{if(session===key){catalog=v;rendered='';if(alive)display()}}).catch(()=>{});
 refresh(true)
}
async function pair(data){
 if($('join').disabled)return;
 $('join').disabled=true;$('error').textContent='Pairing…';
 try{const reply=await api('pair',data);key=reply.session;chosen='';$('pin').value='';save();openRemote()}
 catch(e){reset(e.status?e.message:lost)}
 finally{$('join').disabled=false}
}
$('pair').onsubmit=e=>{e.preventDefault();pair({code:$('pin').value})};
$('leave').onclick=()=>{api('leave').catch(()=>{});reset('This tab has been disconnected.')};
function suspend(){
 epoch++;locked=false;pass='';alive=false;freeze(true);$('room').disabled=true;
 message('Contacting PC…')
}
document.addEventListener('visibilitychange',()=>{if(key){if(document.hidden)suspend();else refresh(true)}});
window.addEventListener('offline',()=>{if(key){suspend();fail({})}});
window.addEventListener('online',()=>refresh());
setInterval(()=>{
 if(!key||locked||document.hidden)return;
 if(alive&&!blocked&&selection()?.info&&pass&&Date.now()-lastCheck>20000&&Date.now()-lastSync<4000)act('check');
 else refresh()
},2000);
if(secret)pair({token:secret});
else{
 try{({key,chosen}=JSON.parse(sessionStorage.getItem('howell')))}catch{}
 if(key)openRemote()
}
