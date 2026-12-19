// Appearance is a local transaction. No Tauri or ADB calls belong in this module.
const appearance=(()=>{
 const panel=$('appearance');
 const storageKey='howell.appearance.v1';
 const finishes=['solid','matte','gradient'];
 const items=[];
 function collection(finish,rows){
  rows.forEach(([id,name,accent,base,angle=135])=>{
   items.push({id,name,finish,accent:'#'+accent,colors:base.split(' ').map(x=>'#'+x),angle});
  })
 }
 collection('gradient',[
  ['howell','Howell Violet','C2B5FF','191D43 473677 4766CB',58],
  ['aurora','Aurora','7CF3D8','12294E 0D777B 5DE9B0',34],
  ['ember','Ember Sky','FFBD91','250D36 AD354A FF9650',122],
  ['lagoon','Blue Lagoon','85DEFF','092650 1164BA 38CBE0',47],
  ['sakura','Cherry Blossom','FFBDD8','532951 CA5477 FBB8CA',137],
  ['dune','Desert Gold','FFCF91','361A23 9A5130 EAB766',58],
  ['cosmos','Ultraviolet','E5BAFF','151152 7437CC FC6ABA',113],
  ['glacier','Glacier','A1DEFF','BACBEB A5E7E4 F5FAFF',127]
 ]);
 collection('matte',[
  ['graphite','Graphite','D8DADD','393B42'],['olive','Eucalyptus','B4E3CA','48645C'],
  ['clay','Fired Clay','FFC3A8','95574C'],['storm','Storm Blue','A6CCF8','435D7C'],
  ['suede','Espresso','F3CFAD','513833'],['lilac','Lavender','DFC6FF','9287A7'],
  ['sand','Sandstone','F3C894','D7C8AF'],['wine','Mulberry','F7BFD9','673850']
 ]);
 collection('solid',[
  ['black','Onyx','F1F2F5','111319'],['blue','Cobalt','8EC7FF','1741AB'],
  ['pine','Pine','85E2B5','094D41'],['red','Oxblood','FFACAF','7B162E'],
  ['austin','Austin Yellow','FFDD4B','D8B632'],['purple','Royal Plum','DAABFA','50236E'],
  ['lake','Deep Teal','87F1F0','006675'],['ivory','Porcelain','F4E4C7','F5F0E8']
 ]);
 const classic=items[0],copy=o=>JSON.parse(JSON.stringify(o));
 const hexOK=x=>typeof x==='string'&&/^#[\da-f]{6}$/i.test(x);
 const rgb=x=>x.slice(1).match(/../g).map(v=>parseInt(v,16));
 const hex=values=>'#'+values.map(v=>Math.round(Math.max(0,Math.min(255,v))).toString(16).padStart(2,'0')).join('').toUpperCase();
 const mix=(x,y,t)=>{let b=rgb(y);return hex(rgb(x).map((v,i)=>v*(1-t)+b[i]*t))};
 const luminance=x=>rgb(x).map(v=>v/255).reduce((s,v,i)=>s+[.2126,.7152,.0722][i]*(v<=.04045?v/12.92:Math.pow((v+.055)/1.055,2.4)),0);
 const light=x=>luminance(x)>.18;
 const customName=f=>'Custom '+f;
 function asCustom(theme,finish=theme.finish){
  const {colors,accent,angle}=theme;
  const trio=colors.length>1?colors.slice():[mix(colors[0],'#030515',.42),colors[0],mix(colors[0],accent,.72)];
  return {id:'custom',name:customName(finish),finish,accent,angle,colors:finish==='gradient'?trio:[colors[Math.floor(colors.length/2)]]}
 }
 function decode(x){
  if(!x||typeof x!=='object')return null;
  if(x.id!=='custom')return items.find(t=>t.id===x.id)||null;
  if(!finishes.includes(x.finish)||!hexOK(x.accent)||!Number.isInteger(x.angle)||x.angle<0||x.angle>360||!Array.isArray(x.colors)||!x.colors.every(hexOK))return null;
  if(x.finish==='gradient'?![2,3].includes(x.colors.length):x.colors.length!==1)return null;
  return asCustom(x)
 }
 // Names belong to the two fixed controller slots. Never copy device or connection
 // properties from browser storage onto rooms, even if the stored data changes.
 const defaultLabels=rooms.map(({name,title})=>({name,title}));
 const input=(i,field)=>$(field==='name'?'tabName'+i:'displayName'+i);
 const normalizeLabel=x=>typeof x==='string'
  ?x.normalize('NFC').replace(/[\p{Cc}\p{Bidi_Control}\u200B\uFEFF]/gu,'').replace(/\s+/gu,' ').trim():'';
 const sameTab=(a,b)=>a.normalize('NFKC').toLowerCase()===b.normalize('NFKC').toLowerCase();
 const readLabels=source=>rooms.map((_,i)=>({
  name:normalizeLabel(source?.[i]?.name),title:normalizeLabel(source?.[i]?.title)
 }));
 function labelProblem(entries){
  for(const [i,row] of entries.entries()){
   for(const field of ['name','title']){
    const value=row[field],max=field==='name'?20:48;
    const key=field==='name'?'tab name':'display name';
    if(!/[^\p{Cf}\p{M}\s]/u.test(value))return {i,field,message:'Enter a '+key+' for TV '+(i+1)+'.'};
    if(value.length>max)return {i,field,message:'Shorten the '+key+' for TV '+(i+1)+' to '+max+' characters.'};
   }
  }
  if(sameTab(entries[0].name,entries[1].name))return {i:1,field:'name',message:'Give each TV a different tab name.'};
  return null
 }
 function useLabels(entries){
  entries.forEach(({name,title},i)=>{rooms[i].name=name;rooms[i].title=title})
 }
 let editingRooms=false,labelsDraft=[],labelError=null,colorError='';
 function checkDraft(){
  const problem=editingRooms?labelError?.message||colorError:colorError||labelError?.message;
  $('apWarning').hidden=!problem;
  $('apWarning').textContent=problem||'';
  $('apApply').disabled=!!problem
 }
 function previewLabels(){
  labelsDraft=readLabels(rooms.map((_,i)=>({name:input(i,'name').value,title:input(i,'title').value})));
  labelError=labelProblem(labelsDraft);
  rooms.forEach((room,i)=>{
   for(const field of ['name','title']){
    const el=input(i,field);
    el.setAttribute('aria-invalid',String(i===labelError?.i&&field===labelError?.field));
    $(el.id+'Count').textContent=el.value.length+' / '+el.maxLength
   }
  });
  displayLabels(labelsDraft.map(({name,title},i)=>({name:name||rooms[i].name,title:title||rooms[i].title})));
  checkDraft()
 }
 function fillLabels(entries){
  entries.forEach(({name,title},i)=>{
   input(i,'name').value=name;input(i,'title').value=title;
   $('apAddress'+i).textContent=rooms[i].ip||'No address';
   $('apSelected'+i).hidden=i!==current().id
  });
  previewLabels()
 }
 function pageRooms(show){
  editingRooms=show;
  $('apNames').hidden=!show;$('apColors').hidden=show;$('apTabs').hidden=show;
  $('apShowColors').setAttribute('aria-pressed',String(!show));
  $('apShowRooms').setAttribute('aria-pressed',String(show));
  $('apResetLabel').textContent=show?'Reset names':'Reset';
  $('apReset').title=show?'Restore the original names for both rooms':'Preview the original Howell Violet theme';
  $('apScroll').scrollTop=0;
  checkDraft()
 }
 $('apShowColors').onclick=()=>pageRooms(false);
 $('apShowRooms').onclick=()=>pageRooms(true);
 $('apNames').addEventListener('input',previewLabels);
 $('apNames').addEventListener('keydown',e=>{
  if(e.key!=='Enter'||e.isComposing||e.target.tagName!=='INPUT')return;
  e.preventDefault();
  const fields=Array.from($('apNames').querySelectorAll('input'));
  (fields[fields.indexOf(e.target)+1]||$('apApply')).focus()
 });
 let saved=classic,remembered={};
 try{
  const data=JSON.parse(localStorage.getItem(storageKey));
  const names=readLabels(data?.rooms);
  if(!labelProblem(names))useLabels(names);
  saved=decode(data?.theme)||classic;
  for(const f of finishes){
   const t=decode(data?.custom?.[f]);
   if(t?.id==='custom'&&t.finish===f)remembered[f]=t
  }
 }catch{}
 function fill(theme,adjust=c=>c){
  const c=theme.colors.map(adjust);
  if(theme.finish==='solid')return c[0];
  if(theme.finish==='matte')return 'linear-gradient(155deg,'+mix(c[0],'#ffffff',.08)+','+c[0]+' 53%,'+mix(c[0],'#030405',.14)+')';
  return 'linear-gradient('+theme.angle+'deg,'+c.join(',')+')'
 }
 function swatch(t){
  return t.id==='howell'?'radial-gradient(ellipse at 84% 28%,#526bdd,transparent 60%),radial-gradient(ellipse at 62% 68%,#824c9e,transparent 65%),linear-gradient(45deg,#162853,#2e2156)':fill(t)
 }
 function paint(t){
  const body=document.body;
  if(t.id===classic.id){
   delete body.dataset.finish;delete body.dataset.bright;
   for(const p of [...body.style])if(p.startsWith('--ap-'))body.style.removeProperty(p);
   return
  }
  body.dataset.finish=t.finish;
  const colors=t.colors,mid=colors[Math.floor(colors.length/2)],base=mix(mix(colors[0],colors.at(-1),.5),mid,.48);
  // Tint controls separately so high-luminance artwork and low-luminance accents stay usable.
  const ink='#08090D',accent=t.accent;
  const darken=(amount)=>c=>mix(c,ink,amount);
  const anchor=mix(base,ink,.79);
  const contrastBase=light(accent)?'#040405':'#FFFFFF';
  const soft=luminance(accent)<.47?mix(accent,'#FFFFFF',.65):accent;
  // Check in-between colors too, including gradients crossing complementary hues.
  const sample=colors.flatMap((c,i)=>Array.from({length:13},(_,j)=>mix(c,colors[i+1]||c,j/12)));
  if(t.finish==='matte')sample.push(mix(mid,ink,.14),mix(mid,'#FFFFFF',.08));
  const bright=sample.every(c=>luminance(c)>.218);
  body.dataset.bright=String(bright);
  let veil=0;
  if(!bright)while(veil<.62&&sample.some(c=>luminance(mix(c,ink,veil))>.171))veil+=.025;
  const set=(k,v)=>body.style.setProperty('--ap-'+k,v);
  set('page',fill(t,darken(.76)));set('header',mix(base,ink,.84));
  set('surface',fill(t,darken(.68)));set('deck',fill(t,darken(.755)));
  set('dial',mix(mix(base,ink,.68),'#FFFFFF',.088));set('well',anchor);
  set('back',fill(t));set('veil','rgba(8,9,13,'+veil.toFixed(3)+')');
  set('dialog',mix(mix(base,ink,.82),'#FFFFFF',.043));
  set('active',mix(anchor,soft,.17));set('button',accent);set('on',contrastBase);
  set('accent',soft);set('text',bright?'#0F1018':'#FFFFFF');
 }
 const toHSV=(color,previous=250)=>{
  const [r,g,b]=rgb(color).map(x=>x/255),v=Math.max(r,g,b),d=v-Math.min(r,g,b);
  const h=d?((v===r?(g-b)/d:v===g?(b-r)/d+2:(r-g)/d+4)*60+360)%360:previous;
  return {h,s:v?d/v:0,v}
 };
 function fromHSV({h,s,v}){
  const channel=n=>{const k=(n+h/60)%6;return 255*v*(1-s*Math.max(0,Math.min(k,4-k,1)))};
  return hex([channel(5),channel(3),channel(1)])
 }
 let draft,currentTab,editing,drafts,originals,stop,hsv;
 const warn=msg=>{colorError=msg;checkDraft()};
 const selected=(group,attr,key)=>panel.querySelectorAll(group).forEach(el=>el.setAttribute('aria-pressed',String(el.dataset[attr]===String(key))));
 function presetGallery(){
  const grid=$('apGrid');grid.replaceChildren();
  items.filter(t=>t.finish===currentTab).forEach(t=>{
   const b=document.createElement('button');b.dataset.preset=t.id;
   b.innerHTML='<span class="apChip" data-texture="'+t.finish+'"><span class="apMark">'+icon('tick')+'</span></span><span class="apCaption">'+t.name+'<i></i></span>';
   b.querySelector('.apChip').style.background=swatch(t);b.querySelector('i').style.background=t.accent;
   b.onclick=()=>{draft=t;showPreset()};grid.append(b)
  });
  showPreset()
 }
 function showPreset(){
  selected('[data-preset]','preset',draft.id);
  $('apCurrentName').textContent=draft.name;$('apDot').style.background=draft.accent;
  paint(draft)
 }
 function showTab(tab){
  currentTab=tab;warn('');const custom=tab==='custom';
  $('apPresets').hidden=custom;$('apEditor').hidden=!custom;
  selected('[data-library]','library',tab);
  if(custom)editFinish(editing);else presetGallery();
  $('apScroll').scrollTop=0
 }
 function customize(fresh){
  editing=draft.finish;
  if(fresh||!drafts[editing])drafts[editing]=asCustom(draft);
  if(!fresh&&draft.id!=='custom'&&lastCustom&&drafts[lastCustom])editing=lastCustom;
  originals[editing]=copy(drafts[editing]);showTab('custom')
 }
 let lastCustom,savedCustom=remembered[saved.finish]?saved.finish:finishes.find(f=>remembered[f]);
 function editFinish(f){
  if(!drafts[f])drafts[f]=asCustom(draft,f);
  if(!originals[f])originals[f]=copy(drafts[f]);
  editing=f;draft=drafts[f];stop=0;selected('[data-finish]','finish',f);
  const gradient=f==='gradient';
  $('apAngleRow').hidden=$('apGradientTools').hidden=!gradient;
  $('apColorsTitle').textContent=gradient?'Gradient colors':'Colors';
  $('apBlend').dataset.texture=f;
  buildStops();sync()
 }
 const colorAt=()=>stop==='accent'?draft.accent:draft.colors[stop];
 function names(){return draft.colors.length===1?['Base']:draft.colors.length===2?['Start','End']:['Start','Middle','End']}
 function buildStops(){
  const wrap=$('apStops');wrap.replaceChildren();
  [...names(),'Accent'].forEach((label,i)=>{
   const key=label==='Accent'?'accent':i,b=document.createElement('button');
   b.dataset.stop=key;b.innerHTML='<i></i>'+label;
   b.onclick=()=>{stop=key;sync()};wrap.append(b)
  });
  $('apThird').textContent=draft.colors.length===3?'− Middle':'+ Middle'
 }
 function sync(fromHSVInput=false,keepHex=false){
  warn('');$('apHex').removeAttribute('aria-invalid');
  const c=colorAt();if(!fromHSVInput)hsv=toHSV(c,hsv?.h);
  const {h,s,v}=hsv;
  $('apBlend').style.background=fill(draft);
  selected('[data-stop]','stop',stop);
  $('apStops').querySelectorAll('button').forEach((b,i)=>{
    const color=draft.colors[i]||draft.accent;b.querySelector('i').style.background=color;
    b.title=b.textContent+' '+color
  });
  $('apAngle').value=draft.angle;$('apDegrees').textContent=draft.angle+'°';
  $('apEditing').textContent=(stop==='accent'?'Accent':names()[stop])+' color';
  $('apNative').value=c;if(!keepHex)$('apHex').value=c;
  $('apPlane').style.backgroundColor='hsl('+h+' 100% 50%)';
  $('apCursor').style.left=s*100+'%';$('apCursor').style.top=(1-v)*100+'%';
  $('apHue').value=Math.min(359,Math.round(h));
  $('apValues').textContent='H '+Math.round(h)+'°    S '+Math.round(100*s)+'%    B '+Math.round(100*v)+'%';
  paint(draft)
 }
 function setColor(c,fromHSVInput=false,keepHex=false){
  if(stop==='accent')draft.accent=c;else draft.colors[stop]=c;
  sync(fromHSVInput,keepHex)
 }
 function begin(){
  if(busy||panel.open)return;
  if(dialog.open)closeDialog();
  drafts=copy(remembered);originals={};lastCustom=savedCustom;draft=copy(saved);
  if(saved.id==='custom'){editing=saved.finish;drafts[editing]=draft}
  document.body.classList.add('apOpen');fillLabels(rooms);pageRooms(false);showTab(saved.id==='custom'?'custom':saved.finish);
  panel.showModal();panel.querySelector('[data-library][aria-pressed=true]').focus({preventScroll:true});
 }
 function end(commit){
  if(!panel.open)return;
  if(commit){
   if($('apApply').disabled)return;
   const renamed=labelsDraft.some((entry,i)=>entry.name!==rooms[i].name||entry.title!==rooms[i].title);
   useLabels(labelsDraft);
   if(renamed&&brEnabled)brAdmin('names').catch(()=>note('Reopen Browser Remote to refresh room names.',true));
   if(renamed)note('Room names saved on this PC.');
   saved=copy(draft);
   if(saved.id==='custom'){savedCustom=saved.finish;remembered[saved.finish]=copy(saved)}
   try{localStorage.setItem(storageKey,JSON.stringify({theme:saved,custom:remembered,rooms:labelsDraft}))}
   catch{note('Changes apply only to this session. Local storage is unavailable.',true)}
  }
  paint(saved);document.body.classList.remove('apOpen');panel.close();tabbing=false;render();
  $('appearanceBtn').focus({preventScroll:true})
 }
 panel.querySelectorAll('[data-library]').forEach(b=>b.onclick=()=>{
  const tab=b.dataset.library;
  if(tab===currentTab)return;
  if(tab==='custom')return customize(false);
  if(draft.id==='custom')lastCustom=draft.finish;
  draft=items.find(t=>t.finish===tab&&t.id===saved.id)||items.find(t=>t.finish===tab);
  showTab(tab)
 });
 panel.querySelectorAll('[data-finish]').forEach(b=>b.onclick=()=>editFinish(b.dataset.finish));
 $('apTweak').onclick=()=>customize(true);
 $('apThird').onclick=()=>{
  const a=draft.colors;
  if(a.length===2){a.splice(1,0,mix(a[0],a[1],.5));stop=1}
  else{a.splice(1,1);if(stop!=='accent')stop=Math.min(stop,1)}
  buildStops();sync()
 };
 $('apFlip').onclick=()=>{draft.colors.reverse();sync()};
 $('apAngle').oninput=e=>{draft.angle=Number(e.target.value);sync()};
 $('apUndo').onclick=()=>{drafts[editing]=copy(originals[editing]);editFinish(editing)};
 $('apHex').oninput=e=>{
   let x=e.target.value.trim();if(!x.startsWith('#'))x='#'+x;
   if(hexOK(x))setColor(x.toUpperCase(),false,true);
   else{e.target.setAttribute('aria-invalid','true');warn('Enter a six-digit hex color, such as #45CDB5.')}
 };
 $('apHex').onblur=()=>{if(!colorError)$('apHex').value=colorAt()};
 $('apHex').onkeydown=e=>{if(e.key==='Enter')e.target.blur()};
 $('apNative').oninput=e=>setColor(e.target.value.toUpperCase());
 $('apHue').oninput=e=>{hsv.h=Number(e.target.value);setColor(fromHSV(hsv),true)};
 const limit=x=>Math.max(0,Math.min(1,x)),plane=$('apPlane');
 function drag(e){
  const r=plane.getBoundingClientRect();
  hsv.s=limit((e.clientX-r.left)/r.width);hsv.v=limit(1-(e.clientY-r.top)/r.height);setColor(fromHSV(hsv),true)
 }
 plane.onpointerdown=e=>{if(e.button!==0)return;plane.setPointerCapture(e.pointerId);drag(e)};
 plane.onpointermove=e=>{if(plane.hasPointerCapture(e.pointerId))drag(e)};
 plane.onkeydown=e=>{
   const step=e.shiftKey ? .1 : .01;
   if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key))return;
   e.preventDefault();
   hsv.s=limit(hsv.s+step*((e.key==='ArrowRight')-(e.key==='ArrowLeft')));
   hsv.v=limit(hsv.v+step*((e.key==='ArrowUp')-(e.key==='ArrowDown')));
   setColor(fromHSV(hsv),true)
 };
 $('appearanceBtn').onclick=begin;
 $('apReset').onclick=()=>{
  if(editingRooms){fillLabels(defaultLabels);return}
  draft=classic;showTab('gradient')
 };
 $('apCancel').onclick=$('apClose').onclick=()=>end(false);
 $('apApply').onclick=()=>end(true);
 panel.oncancel=e=>{e.preventDefault();end(false)};
 panel.addEventListener('click',e=>{
  if(e.target!==panel)return;
  const r=panel.getBoundingClientRect();
  if(e.clientX<r.left||e.clientY<r.top)end(false)
 });
 paint(saved);
 return {open:begin}
})();
