/* Editor hidup: scene dipegang Rust (App.core), digambar di canvas desain. */
(function(){
 if(!window.App||!App.core)return;
 var $=function(i){return document.getElementById(i);};
 var call=function(c){var r=String(App.core(c)),n=r.indexOf('\n');return{ok:r.slice(0,n)==='ok',data:r.slice(n+1)};};
 var objs=[],sel=0,tool='select',yaw=.7,pitch=.5,dist=14,shade='solid';
 var old=$('viewport-canvas'),cv=old.cloneNode(false);old.replaceWith(cv);var g=cv.getContext('2d');

 var terakhir='';var key='p:'+(localStorage.getItem('current')||'lama');var saved=localStorage.getItem(key);
 var id=localStorage.getItem('current')||'lama';var op=call('open '+id+'\n'+(saved||''));
 if(!op.ok){UI.yakin('Project rusak: '+op.data,function(){location.href='home_dashboard.html';},'Kembali');return;}
 if(saved===null&&call('save').data.split('\n').filter(Boolean).length<2)call('add 0');
 function read(){
  var t=call('save').data;localStorage.setItem(key,t);
  objs=t.split('\n').slice(1).filter(Boolean).map(function(l){var f=l.split(';');return{type:+f[0],name:f[1],color:+f[2],tex:((f[9]||'').split(',')[0])||'',tile:+((f[9]||'').split(',')[1])||1,rough:+f[3],metal:+f[4],v:f[5].split(',').slice(0,9).map(Number),hide:f[7]==='1',keys:(f[6]||'').split('|').filter(Boolean).map(function(k){var p=k.split(':');return{f:+p[0],v:p[1].split(',').slice(0,9).map(Number)};})};});
  if(sel>=objs.length)sel=objs.length-1;if(sel<0&&objs.length)sel=0;
 }
 function ring(n,r,y){var a=[];for(var i=0;i<n;i++){var t=i/n*2*Math.PI;a.push([Math.cos(t)*r,y,Math.sin(t)*r]);}return a;}
 function strip(a,b){return a.map(function(p,i){var j=(i+1)%a.length;return[p,b[i],b[j],a[j]];});}
 function mesh(t){
  if(t===0){var c=[[-1,-1,-1],[1,-1,-1],[1,1,-1],[-1,1,-1],[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]];
   return[[0,3,2,1],[4,5,6,7],[0,1,5,4],[2,3,7,6],[1,2,6,5],[0,4,7,3]].map(function(f){return f.map(function(i){return c[i];});});}
  if(t===1){var F=[],prev=null;for(var i=0;i<=8;i++){var a=-Math.PI/2+i*Math.PI/8,r=ring(16,Math.cos(a),Math.sin(a));if(prev)F=F.concat(strip(prev,r));prev=r;}return F;}
  if(t===2){var lo=ring(20,1,-1),hi=ring(20,1,1);return strip(lo,hi).concat([hi.slice().reverse(),lo]);}
  if(t===3){var base=ring(20,1,-1);return base.map(function(p,i){return[p,[0,1,0],base[(i+1)%20]];}).concat([base]);}
  if(t===4){var T=[],rs=[];for(var k=0;k<=10;k++){var b=k/10*2*Math.PI;rs.push(ring(20,1+.35*Math.cos(b),.35*Math.sin(b)));if(k)T=T.concat(strip(rs[k-1],rs[k]));}return T;}
  if(t===5)return[[[-1,0,-1],[-1,0,1],[1,0,1],[1,0,-1]]];
  return[];
 }
 function world(p,v){
  var x=p[0]*v[6],y=p[1]*v[7],z=p[2]*v[8],d=Math.PI/180,c,s,a,b;
  c=Math.cos(v[3]*d);s=Math.sin(v[3]*d);a=y*c-z*s;b=y*s+z*c;y=a;z=b;
  c=Math.cos(v[4]*d);s=Math.sin(v[4]*d);a=x*c+z*s;b=-x*s+z*c;x=a;z=b;
  c=Math.cos(v[5]*d);s=Math.sin(v[5]*d);a=x*c-y*s;b=x*s+y*c;x=a;y=b;
  return[x+v[0],y+v[1],z+v[2]];
 }
 function normal(f){var n=[0,0,0];f.forEach(function(a,i){var b=f[(i+1)%f.length];n[0]+=(a[1]-b[1])*(a[2]+b[2]);n[1]+=(a[2]-b[2])*(a[0]+b[0]);n[2]+=(a[0]-b[0])*(a[1]+b[1]);});var l=Math.hypot(n[0],n[1],n[2])||1;return[n[0]/l,n[1]/l,n[2]/l];}
 function view(p){var c=Math.cos(yaw),s=Math.sin(yaw),x=p[0]*c-p[2]*s,z=p[0]*s+p[2]*c;c=Math.cos(pitch);s=Math.sin(pitch);
  return[x,p[1]*c-z*s,p[1]*s+z*c];}
 function screen(q){var f=cv.height*1.3/(dist-q[2]);return[cv.width/2+q[0]*f,cv.height/2-q[1]*f];}
 function line(a,b,col){var p=view(a),q=view(b);if(p[2]>dist-.5||q[2]>dist-.5)return;p=screen(p);q=screen(q);g.strokeStyle=col;g.beginPath();g.moveTo(p[0],p[1]);g.lineTo(q[0],q[1]);g.stroke();}
 var gambarTex={};
 function tex(id){if(!id)return null;var t=gambarTex[id];if(t===undefined){var r=call('texture '+id);if(!r.ok)return gambarTex[id]=null;t=gambarTex[id]=new Image();t.onload=function(){draw();};t.src='data:image/bmp;base64,'+r.data;}return t&&t.complete&&t.width?t:null;}
 /* proyeksi kotak, sama dengan editor native */
 function uvs(f,t){var n=normal(f).map(Math.abs),m=n.indexOf(Math.max.apply(null,n));
  return f.map(function(p){var x=m===0?p[2]:p[0],y=m===1?p[2]:-p[1];return[(x+1)*128*t,(y+1)*128*t];});}
 function tempel(img,s,uv){var pola=g.createPattern(img,'repeat');
  for(var i=1;i<s.length-1;i++){var p0=uv[0],p1=uv[i],p2=uv[i+1],s0=s[0],s1=s[i],s2=s[i+1];
   var du=p1[0]-p0[0],dv=p1[1]-p0[1],eu=p2[0]-p0[0],ev=p2[1]-p0[1],det=du*ev-eu*dv;if(Math.abs(det)<1e-6)continue;
   var a=((s1[0]-s0[0])*ev-(s2[0]-s0[0])*dv)/det,c=((s2[0]-s0[0])*du-(s1[0]-s0[0])*eu)/det,b=((s1[1]-s0[1])*ev-(s2[1]-s0[1])*dv)/det,d=((s2[1]-s0[1])*du-(s1[1]-s0[1])*eu)/det;
   g.save();g.beginPath();g.moveTo(s0[0],s0[1]);g.lineTo(s1[0],s1[1]);g.lineTo(s2[0],s2[1]);g.closePath();g.clip();
   g.transform(a,b,c,d,s0[0]-a*p0[0]-c*p0[1],s0[1]-b*p0[0]-d*p0[1]);g.fillStyle=pola;
   var x=Math.min(p0[0],p1[0],p2[0]),y=Math.min(p0[1],p1[1],p2[1]);g.fillRect(x-1,y-1,Math.max(p0[0],p1[0],p2[0])-x+2,Math.max(p0[1],p1[1],p2[1])-y+2);g.restore();}}
 function draw(){
  var W=cv.clientWidth,H=cv.clientHeight;if(cv.width!==W||cv.height!==H){cv.width=W;cv.height=H;}
  g.clearRect(0,0,W,H);g.lineWidth=1;
  for(var i=-8;i<=8;i++){line([i,0,-8],[i,0,8],i?'#2F3034':'#4269FF');line([-8,0,i],[8,0,i],i?'#2F3034':'#FF5449');}
  var faces=[];
  objs.forEach(function(o,n){if(o.hide)return;var col=o.color>>>0;
   mesh(o.type).forEach(function(f){var q=f.map(function(p){return view(world(p,o.v));});
    if(q.some(function(p){return p[2]>dist-.5;}))return;
    var nz=normal(q)[2];
    faces.push({q:q,n:n,col:col,o:o,uv:o.tex?uvs(f,o.tile):null,h:Math.pow(Math.max(0,Math.abs(nz)),4+60*(1-o.rough))*(1-o.rough)*(.25+.45*o.metal),l:.45+.55*Math.abs(nz),z:q.reduce(function(s,p){return s+p[2];},0)/q.length});});
   if(o.type>5){var p=screen(view(o.v));g.fillStyle=n===sel?'#335FFF':'#ABABB0';g.fillRect(p[0]-5,p[1]-5,10,10);}
  });
  faces.sort(function(a,b){return a.z-b.z;}).forEach(function(f){
   var sc=f.q.map(screen),img=shade!=='wireframe'&&tex(f.o.tex);
   function jalur(){g.beginPath();sc.forEach(function(s,i){i?g.lineTo(s[0],s[1]):g.moveTo(s[0],s[1]);});g.closePath();}
   var rgb=[16,8,0].map(function(b){return(f.col>>b)&255;});
   if(shade!=='wireframe'){
    jalur();g.fillStyle='rgb('+rgb.map(function(c){return Math.round(c*f.l);}).join(',')+')';g.fill();
    if(img){tempel(img,sc,f.uv);jalur();g.globalCompositeOperation='multiply';g.fill();g.globalCompositeOperation='source-over';}
    if(f.h>.01){jalur();var k=f.o.metal;g.fillStyle='rgba('+rgb.map(function(c){return Math.round(255*(1-k)+c*k);}).join(',')+','+f.h.toFixed(3)+')';g.fill();}}
   jalur();g.strokeStyle=f.n===sel?'#335FFF':(shade==='wireframe'?'#ABABB0':'rgba(0,0,0,.12)');g.stroke();});
 }
 /* panel */
 var list=$('outliner-list'),tpl=list.querySelector('div').cloneNode(true);
 var count=Array.prototype.find.call(document.querySelectorAll('span,div'),function(e){return !e.children.length&&/^\d+ Objects$/.test(e.textContent.trim());});
 var grup=document.querySelectorAll('details');Array.prototype.forEach.call(grup,function(d){if(/Rig & Lighting/.test(d.textContent))d.style.display='none';});
 function panel(){
  list.innerHTML='';objs.forEach(function(o,i){var row=tpl.cloneNode(true),b=row.querySelectorAll('button');
   b[0].querySelector('[data-design-text-token]').textContent=o.name;row.dataset.i=i;b[1].dataset.eye=i;
   b[1].querySelector('.material-symbols-outlined').textContent=o.hide?'visibility_off':'visibility';
   row.style.opacity=i===sel?1:.6;list.appendChild(row);});
  var o=objs[sel];$('overlay-obj-name').textContent=o?o.name:'Scene kosong';
  $('overlay-obj-stats').textContent=o?'Pos '+o.v.slice(0,3).map(function(n){return n.toFixed(2);}).join(' · '):'';
  $('overlay-obj-loc').textContent=objs.length+' objek';
  var f=Array.prototype.filter.call($('panel-transform').querySelectorAll('*'),function(e){return e.tagName==='INPUT'||(!e.children.length&&/^-?[\d.]+°?$/.test(e.textContent.trim()));});
  if(f.length>=9)f.slice(0,9).forEach(function(e,i){var t=o?(i>=3&&i<6?o.v[i].toFixed(0)+'°':o.v[i].toFixed(2)):'-';if(e.tagName==='INPUT')e.value=t;else e.textContent=t;});
  if(count)count.textContent=objs.length+' Objects';
 }
 /* tab Material: warna, roughness, metallic */
 var mat=$('panel-material');mat.innerHTML='';
 var warna=document.createElement('input');warna.type='color';warna.style.cssText='width:100%;height:48px;border:0;background:none';
 function geser(nama){var l=document.createElement('label');l.style.cssText='display:block;font-size:12px;margin-top:10px';l.textContent=nama;
  var s=document.createElement('input');s.type='range';s.min=0;s.max=1;s.step=.01;s.style.width='100%';l.appendChild(s);mat.appendChild(l);return s;}
 var rak=document.createElement('div');rak.style.cssText='display:grid;grid-template-columns:repeat(3,1fr);gap:6px;margin-bottom:10px';mat.appendChild(rak);
 function isiRak(){rak.innerHTML='';call('materials').data.split(',').forEach(function(m){var x=m.split(':'),b=document.createElement('button'),k=document.createElement('span');
  b.type='button';b.setAttribute('aria-label','material '+x[0]);b.style.cssText='background:none;border:0;padding:0;color:#ddd;font-size:10px';
  var t=x[1]&&call('texture '+x[1]),hex='#'+('000000'+(+x[2]).toString(16)).slice(-6);
  k.style.cssText='display:block;height:40px;border-radius:8px;background:'+(t&&t.ok?'url(data:image/bmp;base64,'+t.data+') center/96px':'radial-gradient(circle at 35% 30%,#fff 0,'+hex+' 45%,#111 130%)');
  b.appendChild(k);b.appendChild(document.createTextNode(x[0]));b.addEventListener('click',function(e){e.stopPropagation();if(objs[sel])run('preset '+sel+' '+x[0]);});rak.appendChild(b);});}
 isiRak();
 mat.appendChild(warna);var rough=geser('Roughness'),metal=geser('Metallic'),ubin=geser('Tiling');ubin.min=.25;ubin.max=6;ubin.step=.25;
 ubin.addEventListener('change',function(){if(objs[sel])run('tile '+sel+' '+ubin.value);});
 function tombol(teks,aksi){var b=document.createElement('button');b.type='button';b.textContent=teks;b.style.cssText='width:100%;margin-top:10px;padding:10px;border:0;border-radius:10px;background:#34353b;color:#fff;font-size:12px';b.addEventListener('click',function(e){e.stopPropagation();aksi();});mat.appendChild(b);}
 tombol('Simpan material ini',function(){if(objs[sel])UI.tanya('Nama material','',function(n){run('savemat '+sel+' '+n);isiRak();});});
 tombol('Hapus material simpanan',function(){var a=call('saved').data.split(',').filter(Boolean);if(!a.length)return UI.info('Belum ada material simpanan.');UI.pilih('Hapus material',a.map(function(n){return[n,function(){call('delmat '+n);isiRak();},'#8c2f2a'];}));});
 function pakai(){if(objs[sel])run('mat '+sel+' '+((0xff000000|parseInt(warna.value.slice(1),16))|0)+' '+rough.value+' '+metal.value);}
 [warna,rough,metal].forEach(function(e){e.addEventListener('change',pakai);});
 function isiMaterial(){var o=objs[sel];if(!o)return;warna.value='#'+('000000'+((o.color>>>0)&0xffffff).toString(16)).slice(-6);ubin.value=o.tile;rough.value=o.rough;metal.value=o.metal;}
 /* timeline dan keyframe */
 var frame=1,main_=null,scrub=$('timeline-scrubber'),isiBar=$('scrubber-fill'),putar=null;
 var lbl=Array.prototype.find.call(document.querySelectorAll('span'),function(x){return x.textContent.trim()==='Frame';}),angka=lbl&&lbl.nextElementSibling;
 var wadah=scrub.parentNode;Array.prototype.forEach.call(wadah.querySelectorAll('span[aria-hidden]'),function(x){x.remove();});
 function pose(){objs.forEach(function(o){var k=o.keys;if(!k.length)return;var a=k[0],b=k[k.length-1];
  k.forEach(function(q){if(q.f<=frame)a=q;});for(var i=k.length-1;i>=0;i--)if(k[i].f>=frame)b=k[i];
  if(frame<k[0].f)a=b=k[0];if(frame>k[k.length-1].f)a=b=k[k.length-1];
  var t=b.f===a.f?0:(frame-a.f)/(b.f-a.f);o.v=a.v.map(function(n,i){return n+(b.v[i]-n)*t;});});}
 function tanda(){Array.prototype.forEach.call(wadah.querySelectorAll('.kunci'),function(x){x.remove();});var o=objs[sel];if(!o)return;
  o.keys.forEach(function(k){var d=document.createElement('span');d.className='kunci';d.style.cssText='position:absolute;width:8px;height:8px;background:#fff;transform:translate(-50%,-50%) rotate(45deg);top:50%;pointer-events:none;left:'+((k.f-1)/(scrub.max-1)*100)+'%';wadah.appendChild(d);});}
 function ke(f){frame=Math.max(1,Math.min(+scrub.max,f));scrub.value=frame;if(isiBar)isiBar.style.width=((frame-1)/(scrub.max-1)*100)+'%';if(angka)angka.textContent=('00'+frame).slice(-3);read();pose();panel();draw();}
 scrub.addEventListener('input',function(){ke(+scrub.value);});
 function refresh(){read();pose();panel();isiMaterial();tanda();draw();}
 function run(c){var r=call(c);if(!r.ok)UI.info(r.data);refresh();return r;}
 function add(t){var r=call('add '+t);if(r.ok)sel=+r.data;refresh();}
 function addAsset(n){var r=call('asset '+n+' 0 0 0');if(r.ok)sel=+r.data.split(',')[0];else UI.info(r.data);refresh();}
 function library(){UI.pilih('Library 3D',call('library').data.split(', ').map(function(n){return[n,function(){addAsset(n);}];}));}
 function addMenu(){UI.pilih('Tambah objek',[['\u2605 Library 3D',library,'#335FFF']].concat(['Cube','Sphere','Cylinder','Cone','Torus','Plane'].map(function(n,i){return[n,function(){add(i);}];})));}
 /* tombol: fase capture di window, supaya navigasi antar layar tidak ikut jalan */
 window.addEventListener('click',function(e){
  var b=e.target.closest('button');if(!b||b.closest('.ui-dialog')||b.closest('#panel-material'))return;var label=b.getAttribute('aria-label')||b.textContent.trim(),row=b.closest('#outliner-list > div'),done=true;
  if(row){var i=+row.dataset.i;if(b.dataset.eye!==undefined)run('hide '+i);else{sel=i;refresh();}}
  else if(label==='Undo')run('undo');else if(label==='Redo')run('redo');
  else if(b.id==='btn-add-cube')add(0);else if(b.id==='header-add-btn')addMenu();
  else if(label==='Object'){if(objs[sel])UI.pilih(objs[sel].name,[['Duplikat',function(){var r=call('duplicate '+sel);if(r.ok)sel=+r.data;refresh();}],['Hapus',function(){run('delete '+sel);},'#8c2f2a']]);}
  else if(b.id==='btn-insert-key'){if(objs[sel]){call('set '+sel+' '+objs[sel].v.join(' '));run('key '+sel+' '+frame);}}
  else if(b.id==='btn-play'){if(putar){clearInterval(putar);putar=null;}else putar=setInterval(function(){ke(frame>=+scrub.max?1:frame+1);},1000/24);b.setAttribute('aria-pressed',!!putar);}
  else{done=false;if(b.dataset.tool)tool=b.dataset.tool;if(b.dataset.shading){shade=b.dataset.shading;draw();}}
  if(done){e.stopPropagation();e.preventDefault();}
 },true);
 /* sentuhan: 1 jari putar kamera / ubah objek, 2 jari zoom */
 var pts={},drag=null,pinch=0;
 cv.style.touchAction='none';
 cv.addEventListener('pointerdown',function(e){cv.setPointerCapture(e.pointerId);pts[e.pointerId]=[e.clientX,e.clientY];
  drag={x:e.clientX,y:e.clientY,v:objs[sel]&&objs[sel].v.slice(),yaw:yaw,pitch:pitch};pinch=0;});
 cv.addEventListener('pointermove',function(e){
  if(!pts[e.pointerId])return;pts[e.pointerId]=[e.clientX,e.clientY];var k=Object.keys(pts);
  if(k.length>1){var d=Math.hypot(pts[k[0]][0]-pts[k[1]][0],pts[k[0]][1]-pts[k[1]][1]);if(pinch&&d)dist=Math.max(4,Math.min(60,dist*pinch/d));pinch=d;drag=null;draw();return;}
  if(!drag)return;var dx=e.clientX-drag.x,dy=e.clientY-drag.y,o=objs[sel];
  if(o&&drag.v&&(tool==='move'||tool==='rotate'||tool==='scale')){var v=drag.v.slice();
   if(tool==='move'){v[0]+=Math.cos(yaw)*dx*.02;v[2]-=Math.sin(yaw)*dx*.02;v[1]-=dy*.02;}
   if(tool==='rotate'){v[4]+=dx*.5;v[3]+=dy*.5;}
   if(tool==='scale'){var f=Math.max(.05,1+(dx-dy)*.005);v[6]*=f;v[7]*=f;v[8]*=f;}
   o.v=v;drag.moved=true;}
  else{yaw=drag.yaw+dx*.008;pitch=Math.max(-1.4,Math.min(1.4,drag.pitch+dy*.008));}
  draw();});
 ['pointerup','pointercancel'].forEach(function(n){cv.addEventListener(n,function(e){delete pts[e.pointerId];
  if(drag&&drag.moved){var kunci=objs[sel].keys.length,c=call('set '+sel+' '+objs[sel].v.join(' '));
   /* objek beranimasi: perubahan langsung jadi keyframe di frame ini */
   if(c.ok&&kunci)call('key '+sel+' '+frame);refresh();}drag=null;});});
 window.addEventListener('resize',draw);
 var mv=document.querySelector('[data-tool=select]');if(mv)mv.click();
 ke(1);refresh();
 /* perubahan dari MCP muncul otomatis */
 var daftar=call('saved').data;setInterval(function(){var d=call('saved').data;if(d!==daftar){daftar=d;isiRak();}},1000);
 setInterval(function(){var t=call('save').data;if(t!==localStorage.getItem(key)&&!drag&&!putar)refresh();},1000);
})();
