// Ubah aset CC0 jadi format RuBlend. Sumber: lihat ASSETS.md
import fs from 'fs';import zlib from 'zlib';import sharp from 'sharp';
import {NodeIO} from '@gltf-transform/core';import {ALL_EXTENSIONS} from '@gltf-transform/extensions';import {MeshoptDecoder,MeshoptSimplifier} from 'meshoptimizer';
await MeshoptDecoder.ready;await MeshoptSimplifier.ready;
const out=process.argv[2];
const io=new NodeIO().registerExtensions(ALL_EXTENSIONS).registerDependencies({'meshopt.decoder':MeshoptDecoder});
const srgb=c=>Math.round(255*(c<=0.0031308?c*12.92:1.055*Math.pow(c,1/2.4)-0.055));
const mul=(a,b)=>{const r=new Array(16).fill(0);for(let c=0;c<4;c++)for(let w=0;w<4;w++)for(let k=0;k<4;k++)r[c*4+w]+=a[k*4+w]*b[c*4+k];return r;};
const app=(m,v)=>[0,1,2].map(r=>m[r]*v[0]+m[4+r]*v[1]+m[8+r]*v[2]+m[12+r]);
async function convert(file){
  const doc=await io.read(file),colors=new Map(),imgs=new Map();
  for(const node of doc.getRoot().listNodes()){
    const mesh=node.getMesh();if(!mesh)continue;const skin=node.getSkin(),world=node.getWorldMatrix();
    let joints=null;if(skin){const ibm=skin.getInverseBindMatrices();joints=skin.listJoints().map((j,i)=>mul(j.getWorldMatrix(),ibm?ibm.getElement(i,[]):[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]));}
    for(const p of mesh.listPrimitives()){
      if(p.getMode()!==4)continue;const pos=p.getAttribute('POSITION'),uv=p.getAttribute('TEXCOORD_0'),vc=p.getAttribute('COLOR_0'),J=p.getAttribute('JOINTS_0'),W=p.getAttribute('WEIGHTS_0');
      const pts=[];for(let i=0;i<pos.getCount();i++){const v=pos.getElement(i,[]);
        if(joints&&J&&W){const j=J.getElement(i,[]),w=W.getElement(i,[]);let s=[0,0,0],t=0;for(let k=0;k<4;k++)if(w[k]>0){const q=app(joints[j[k]],v);s=s.map((x,n)=>x+q[n]*w[k]);t+=w[k];}pts.push(s.map(x=>x/(t||1)));}
        else pts.push(app(world,v));}
      const mat=p.getMaterial(),factor=mat?mat.getBaseColorFactor():[0.6,0.6,0.6,1],tex=mat&&mat.getBaseColorTexture();
      let img=null;if(tex){img=imgs.get(tex);if(!img){const {data,info}=await sharp(Buffer.from(tex.getImage())).removeAlpha().toColourspace('srgb').raw().toBuffer({resolveWithObject:true});img={data,w:info.width,h:info.height,n:info.channels};imgs.set(tex,img);}}
      const ix=p.getIndices(),n=ix?ix.getCount():pos.getCount(),flip=(()=>{const m=world;return !joints&&m[0]*(m[5]*m[10]-m[6]*m[9])-m[4]*(m[1]*m[10]-m[2]*m[9])+m[8]*(m[1]*m[6]-m[2]*m[5])<0;})();
      for(let t=0;t+2<n;t+=3){const ids=[0,1,2].map(k=>ix?ix.getScalar(t+k):t+k);if(flip)ids.reverse();
        let rgb;
        if(img&&uv){const c=[0,0];for(const i of ids){const u=uv.getElement(i,[]);c[0]+=u[0]/3;c[1]+=u[1]/3;}const x=Math.min(img.w-1,Math.floor(((c[0]%1)+1)%1*img.w)),y=Math.min(img.h-1,Math.floor(((c[1]%1)+1)%1*img.h)),o=(y*img.w+x)*img.n;rgb=[0,1,2].map(k=>Math.min(255,Math.round(img.data[o+k]*Math.pow(factor[k],1/2.2))));}
        else{let f=factor.slice(0,3);if(vc){const c=vc.getElement(ids[0],[]);f=f.map((x,k)=>x*c[k]);}rgb=f.map(srgb);}
        const key=rgb.map(x=>Math.min(255,Math.round(x/24)*24)).join(',');
        if(!colors.has(key))colors.set(key,[]);colors.get(key).push(ids.map(i=>pts[i]));}
    }
  }
  let parts=[...colors].map(([k,tris])=>({rgb:k.split(',').map(Number),tris}));
  // paling banyak 10 warna: warna kecil digabung ke warna terdekat
  parts.sort((a,b)=>b.tris.length-a.tris.length);
  while(parts.length>10){const s=parts.pop();let best=parts[0],d=1e9;for(const p of parts){const e=p.rgb.reduce((a,x,i)=>a+(x-s.rgb[i])**2,0);if(e<d){d=e;best=p;}}best.tris.push(...s.tris);}
  let lo=[1e9,1e9,1e9],hi=[-1e9,-1e9,-1e9];for(const p of parts)for(const t of p.tris)for(const v of t)v.forEach((x,i)=>{lo[i]=Math.min(lo[i],x);hi[i]=Math.max(hi[i],x);});
  const size=Math.max(...hi.map((x,i)=>x-lo[i]));if(!(size>0))return null;
  const total=parts.reduce((a,p)=>a+p.tris.length,0),budget=3000;
  const chunks=[];
  for(const p of parts){
    const map=new Map(),verts=[],ind=[];
    for(const t of p.tris){const f=t.map(v=>{const q=[(v[0]-(lo[0]+hi[0])/2)*3/size,(v[1]-lo[1])*3/size,(v[2]-(lo[2]+hi[2])/2)*3/size].map(x=>Math.round(x*1000));const k=q.join();if(!map.has(k)){map.set(k,verts.length);verts.push(q);}return map.get(k);});
      if(f[0]!==f[1]&&f[1]!==f[2]&&f[0]!==f[2])ind.push(...f);}
    let I=Uint32Array.from(ind);
    if(total>budget&&I.length>60){const P=Float32Array.from(verts.flat());const target=Math.max(30,Math.floor(I.length*budget/total/3)*3);[I]=MeshoptSimplifier.simplify(I,P,3,target,0.05);}
    if(!I.length)continue;
    const used=new Map(),V=[],F=[];for(const i of I){if(!used.has(i)){used.set(i,V.length);V.push(verts[i]);}F.push(used.get(i));}
    const b=Buffer.alloc(7+V.length*6+F.length*2);b.set(p.rgb,0);b.writeUInt16LE(V.length,3);b.writeUInt16LE(F.length/3,5);let o=7;for(const v of V)for(const x of v){b.writeInt16LE(x,o);o+=2;}for(const i of F){b.writeUInt16LE(i,o);o+=2;}
    chunks.push(b);
  }
  return chunks.length?Buffer.concat([Buffer.from([chunks.length]),...chunks]):null;
}
const cat=n=>{const has=r=>new RegExp('^('+r+')(_|$)').test(n)||new RegExp('(_|^)('+r+')$').test(n);
 if(/^(bathroom|bed|bookcase|books|cabinet|chair|computer|desk|hood|kitchen|lamp|lounge|radio|rug|shower|speaker|table|television|toilet|plant|potted|bear)/i.test(n))return'Furnitur';
 if(has('tree|bush|flower|rock|log|stump|mushroom|cactus|crystal|campfire|pumpkin'))return'Alam';
 if(/car|van|truck|sedan|suv|taxi|police|ambulance|kart|hatchback|tractor|digger|delivery|firetruck|garbage|tank|rover|speeder|ship|racer|rocket|meteor/.test(n))return'Kendaraan';
 if(/building|skyscraper|hangar|tent|column|obelisk|fence|turret|satellite|generator|target/.test(n))return'Bangunan';
 if(/apple|banana|burger|cake|carrot|cheese|cookie|cupcake|donut|fries|hot_dog|ice_cream|pizza|sushi|taco|watermelon/.test(n))return'Makanan';
 if(/sword|axe|blaster|grenade|greatsword|chest|coin|crate|barrel|gem/.test(n))return'Senjata & benda';
 return'Karakter & hewan';};
const snake=s=>s.replace(/([a-z0-9])([A-Z])/g,'$1_$2').toLowerCase();
const models=[];const seen=new Set();
for(const [dir] of [['nf/package/library/lowpoly'],['kf/package/web/models']])for(const f of fs.readdirSync(dir).filter(f=>f.endsWith('.glb')).sort()){
  const name=snake(f.slice(0,-4));if(seen.has(name))continue;
  try{const data=await convert(dir+'/'+f);if(data){seen.add(name);models.push({name,cat:cat(name),data:zlib.deflateSync(data,{level:9})});}}catch(e){console.log('lewati',name,e.message.slice(0,80));}
}
models.sort((a,b)=>a.name<b.name?-1:1);
const index=models.map(m=>`${m.name};${m.cat};${m.data.length}`).join('\n');
const head=Buffer.alloc(4);head.writeUInt32LE(Buffer.byteLength(index));
fs.writeFileSync(out+'/models.bin',Buffer.concat([head,Buffer.from(index),...models.map(m=>m.data)]));
const c={};models.forEach(m=>c[m.cat]=(c[m.cat]||0)+1);console.log(models.length,'model',c,fs.statSync(out+'/models.bin').size);
// tekstur: 2 per jenis, 256 px
const kinds=[['bricks','Bata',0.9,0],['wood','Kayu',0.6,0],['planks','Papan',0.65,0],['metal','Logam',0.35,1],['marble','Marmer',0.15,0],['concrete','Beton',0.8,0],['fabric','Kain',0.95,0],['leather','Kulit',0.6,0],['grass','Rumput',1,0],['ground','Tanah',1,0],['rock','Batu',0.85,0],['paving-stones','Paving',0.85,0],['tiles','Ubin',0.2,0],['rust','Karat',0.75,0.5],['snow','Salju',0.6,0],['bark','Kulit pohon',0.95,0],['carpet','Karpet',1,0],['granite','Granit',0.3,0],['terrazzo','Teraso',0.25,0],['painted-plaster','Plester cat',0.85,0],['asphalt','Aspal',0.9,0],['gravel','Kerikil',0.95,0],['roofing-tiles','Genteng',0.7,0],['painted-metal','Logam cat',0.45,0.4]];
fs.mkdirSync(out+'/tex',{recursive:true});const rows=[];
for(const [repo,label,rough,metal] of kinds){
  const base=`https://raw.githubusercontent.com/zuujis-cc0/ambientcg-materials-${repo}/HEAD/`;
  const man=await (await fetch(base+'MANIFEST.tsv')).text();
  const files=(man.match(/[A-Za-z0-9]+\/1K-JPG\/[^\t\n]+_Color\.jpg/g)||[]).slice(0,2);
  let i=0;for(const f of files){const r=await fetch(base+f);if(!r.ok)continue;const id=f.split('/')[0].toLowerCase();i++;
    await sharp(Buffer.from(await r.arrayBuffer())).resize(256,256).jpeg({quality:80,chromaSubsampling:'4:2:0',progressive:false}).toFile(`${out}/tex/${id}.jpg`);
    rows.push([`${label} ${i}`,id,rough,metal]);}
}
let rs='// Dibuat oleh tools/pack-assets.mjs. Tekstur foto CC0 dari ambientCG.\npub const PHOTOS: &[(&str, &str, f32, f32, &[u8])] = &[\n';
for(const [n,id,r,m] of rows)rs+=`    ("${n}", "acg-${id}", ${r.toFixed(2)}, ${m.toFixed(2)}, include_bytes!("../assets/tex/${id}.jpg")),\n`;
fs.writeFileSync(out+'/photos.rs',rs+'];\n');console.log(rows.length,'tekstur');
