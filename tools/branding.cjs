// Rebuild the Windows icon, offline UI images and NSIS artwork from mark.png.
// Requires Node, sharp and Inter. All generated assets ship in the source tree.
const fs = require('node:fs');
const path = require('node:path');
const sharp = require('sharp');
const root = path.resolve(__dirname,'..');
const input = path.join(root,'src-tauri/icons/mark.png');
const file = name => path.join(root,name);
const render = n => sharp(input).ensureAlpha().resize(n,n,{fit:'contain',kernel:'lanczos3'});
const png = n => render(n).png({compressionLevel:9}).toBuffer();
const data = buf => 'data:image/png;base64,' + buf.toString('base64');

// Use 32-bit bottom-up DIBs plus AND masks for the small sizes.
async function layer(n){
  if(n===256) return png(n);
  const px=await render(n).raw().toBuffer(), stride=4*Math.ceil(n/32);
  const size=4*n*n, bmp=Buffer.alloc(40+size+stride*n);
  bmp.writeUInt32LE(40,0); bmp.writeUInt32LE(n,4); bmp.writeUInt32LE(2*n,8);
  bmp.writeUInt16LE(1,12); bmp.writeUInt16LE(32,14); bmp.writeUInt32LE(size,20);
  for(let y=0;y<n;y++) for(let x=0;x<n;x++){
    const s=4*((n-y-1)*n+x),t=40+4*(n*y+x);
    bmp[t]=px[s+2]; bmp[t+1]=px[s+1]; bmp[t+2]=px[s]; bmp[t+3]=px[s+3];
    if(px[s+3]===0) bmp[40+size+y*stride+(x>>3)]|=0x80>>(x%8);
  }
  return bmp;
}
async function ico(){
  const sizes=[256,128,96,64,48,40,32,24,20,16];
  const header=Buffer.alloc(6+sizes.length*16), frames=[];
  header.writeUInt16LE(1,2); header.writeUInt16LE(sizes.length,4);
  let offset=header.length;
  for(const [i,n] of sizes.entries()){
    const frame=await layer(n),h=6+i*16;
    header[h]=header[h+1]=n & 255;
    header.writeUInt16LE(1,h+4); header.writeUInt16LE(32,h+6);
    header.writeUInt32LE(frame.length,h+8); header.writeUInt32LE(offset,h+12);
    offset+=frame.length; frames.push(frame);
  }
  fs.writeFileSync(file('src-tauri/icons/icon.ico'),Buffer.concat([header,...frames]));
}
// NSIS loads 24-bit Windows BMP files. Render typography at 4x first.
async function artwork(name,w,h,svg,mark,x,y){
  const s=4;
  const backdrop=Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${w*s}" height="${h*s}" viewBox="0 0 ${w} ${h}">${svg}</svg>`);
  const combined=await sharp(backdrop).composite([{input:mark,left:x*s,top:y*s}]).png().toBuffer();
  const rgb=await sharp(combined).resize(w,h,{kernel:'lanczos3'}).removeAlpha().raw().toBuffer();
  const row=(w*3+3)&~3,buf=Buffer.alloc(54+row*h);
  buf.write('BM',0);buf.writeUInt32LE(buf.length,2);buf.writeUInt32LE(54,10);
  buf.writeUInt32LE(40,14);buf.writeUInt32LE(w,18);buf.writeUInt32LE(h,22);
  buf.writeUInt16LE(1,26);buf.writeUInt16LE(24,28);buf.writeUInt32LE(row*h,34);
  for(let j=0;j<h;j++)for(let i=0;i<w;i++){
    const a=3*(j*w+i),b=54+row*(h-j-1)+3*i;
    buf[b]=rgb[a+2];buf[b+1]=rgb[a+1];buf[b+2]=rgb[a];
  }
  fs.writeFileSync(file('installer/'+name+'.bmp'),buf);
}
const rings=(cx,cy,r,step,count,color,opacity)=>Array.from({length:count},(_,i)=>
  `<circle cx="${cx}" cy="${cy}" r="${r+step*i}" stroke="${color}" stroke-width="${i%5===0?0.85:0.48}" opacity="${opacity}" fill="none"/>`).join('');
const label=(x,y,size,weight,space,fill,word)=>`<text x="${x+space/2}" y="${y}" text-anchor="middle" font-family="Inter, sans-serif" font-weight="${weight}" font-size="${size}" letter-spacing="${space}" fill="${fill}">${word}</text>`;
async function main(){
  await ico();
  const labelBg=`<defs>
    <linearGradient id="ink" x1="0" x2="0.45" y1="0" y2="1">
      <stop stop-color="#611226"/><stop offset=".41" stop-color="#15131d"/><stop offset=".65" stop-color="#0c121c"/><stop offset="1" stop-color="#063446"/>
    </linearGradient>
    <radialGradient id="record">
      <stop stop-color="#343d49"/><stop offset=".9" stop-color="#161922"/><stop offset="1" stop-color="#060911"/>
    </radialGradient>
    </defs>
    <rect width="164" height="314" fill="url(#ink)"/>
    ${rings(6,-100,110,4,18,'#ff7285',0.20)}
    ${rings(158,419,108,4,18,'#32cee2',0.31)}
    <circle cx="82" cy="121" r="74" fill="url(#record)" stroke="#70616a" stroke-width=".7"/>
    ${rings(82,121,54,3.5,6,'#ababbc',0.27)}
    ${label(82,225,22,850,0.95,'#fffaf3','HOWELL')}
    ${label(82,242,10.2,650,4.0,'#a2dde3','RECORDS')}`;
  const header=`<rect width="150" height="57" fill="#ffffff"/>
    ${label(94,27,16,850,0.6,'#17151c','HOWELL')}
    ${label(94,40,8.5,750,2.7,'#8c1428','RECORDS')}`;
  await artwork('welcome',164,314,labelBg,await png(4*122),21,60);
  await artwork('header',150,57,header,await png(4*46),4,5);
  const page=file('ui/index.html'), original=fs.readFileSync(page,'utf8');
  const a=data(await png(64)),b=data(await png(128));
  const next=original.replace(/(<link rel="icon" href=")[^"]+/,()=>'<link rel="icon" href="'+a)
    .replace(/(<div class="brand flex"><img src=")[^"]+/,()=>'<div class="brand flex"><img src="'+b)
    .replace(/("howell":\{"src":")[^"]+/,()=>'"howell":{"src":"'+b);
  if(next.split(b).length!==3||!next.includes(a))throw Error('Missing embedded brand image');
  if(next!==original)fs.writeFileSync(page,next);
}
main().catch(e=>{console.error(e);process.exitCode=1});
