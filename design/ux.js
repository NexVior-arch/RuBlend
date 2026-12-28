/* Scroll per bagian, dashboard jujur (tanpa data contoh), MCP tetap di dashboard, tombol keluar mode. */
(function(){
 var page=location.pathname.split('/').pop(), embed=location.hash==='#embed';
 var $=function(i){return document.getElementById(i);};
 var css=document.createElement('style');
 css.textContent='::-webkit-scrollbar{width:6px;height:6px}::-webkit-scrollbar-thumb{background:#55565c;border-radius:3px}'
  +'html,body{overflow:hidden!important}.gulir{overflow-y:auto!important;overscroll-behavior:contain;min-height:0!important}';
 document.head.appendChild(css);
 /* hanya bagian yang isinya melewati layar yang digulir */
 function gulir(){
  document.querySelectorAll('main,aside,[data-gulir]').forEach(function(el){
   var r=el.getBoundingClientRect(),sisa=innerHeight-Math.max(r.top,0)-8;
   if(el.scrollHeight>sisa+2||r.bottom>innerHeight){el.style.maxHeight=sisa+'px';el.classList.add('gulir');}
  });
 }
 function chip(teks,warna,aksi){
  var b=document.createElement(aksi?'button':'div');b.textContent=teks;
  b.style.cssText='padding:12px 18px;border-radius:12px;border:0;font:600 13px Mulish,sans-serif;color:#fff;background:'+warna;
  if(aksi)b.addEventListener('click',function(e){e.stopPropagation();aksi();});return b;
 }
 function bar(isi){var d=document.createElement('div');d.style.cssText='position:fixed;z-index:999;left:50%;bottom:12px;transform:translateX(-50%);display:flex;gap:8px;white-space:nowrap';isi.forEach(function(x){d.appendChild(x);});document.body.appendChild(d);}

 if(page==='home_dashboard.html'){
  ['recovery-banner','dashboard-populated'].forEach(function(i){var e=$(i);if(e)e.style.display='none';});
  var t=$('btn-toggle-empty');if(t)t.style.display='none';
  var main=document.querySelector('main'),kosong=$('empty-state');
  var teks=kosong.querySelector('p');if(teks){teks.textContent='Tekan New Project untuk mulai.';teks.style.maxWidth='420px';}
  var judul=kosong.querySelector('h2,h3');if(judul)judul.style.whiteSpace='nowrap';
  var panel=document.createElement('div');panel.style.cssText='flex:1;display:flex;flex-direction:column;gap:10px;min-height:0';main.appendChild(panel);
  var menuAktif='Home';
  setInterval(function(){if(!App.core)return;var r=String(App.core('id'));if(r.indexOf('ok\n')!==0)return;var id=r.slice(3),s2=String(App.core('save'));
   if(id&&s2.indexOf('ok\n')===0&&localStorage.getItem('p:'+id)!==null)localStorage.setItem('p:'+id,s2.slice(3));},1000);
  var semua=function(){return JSON.parse(localStorage.getItem('projects')||'[]');};
  var simpan=function(a){localStorage.setItem('projects',JSON.stringify(a));};
  var lama=localStorage.getItem('scene');
  if(lama){simpan(semua().concat([{id:'lama',name:'Project lama'}]));localStorage.setItem('p:lama',lama);localStorage.removeItem('scene');}
  var buka=function(id){localStorage.setItem('current',id);location.href='landscape_3d_editor.html';};
  var buat=function(nama,data){var id=String(Date.now());simpan([{id:id,name:nama}].concat(semua()));if(data)localStorage.setItem('p:'+id,data);return id;};
  var baru=function(){var n=prompt('Nama project','Project '+(semua().length+1));if(n&&n.trim())buka(buat(n.trim()));};
  var pilih=document.createElement('input');pilih.type='file';pilih.style.display='none';document.body.appendChild(pilih);
  pilih.addEventListener('change',function(){
   var f=pilih.files[0];if(!f)return;pilih.value='';
   if(f.size>4000000){alert('File terlalu besar untuk project .m3d');return;}
   var r=new FileReader();r.onload=function(){
    var h=String(App.core('load\n'+r.result));
    if(h.indexOf('ok')!==0){alert('Gagal import: '+h.slice(4));return;}
    buat(f.name.replace(/\.m3d$/i,''),r.result);gambar();};r.readAsText(f);
  });
  var gambar=function(){
   var a=semua(),daftar=menuAktif==='Home'||menuAktif==='Projects';
   panel.innerHTML='';kosong.hidden=false;kosong.style.display=daftar&&!a.length?'':'none';panel.style.display=daftar&&!a.length?'none':'flex';
   if(menuAktif==='MCP Server'){var f=document.createElement('iframe');f.src='mcp_server_settings.html#embed';f.style.cssText='border:0;width:100%;height:'+(innerHeight-main.getBoundingClientRect().top-48)+'px';panel.appendChild(f);return;}
   if(!daftar){var p=document.createElement('p');p.textContent=menuAktif+' belum tersedia.';panel.appendChild(p);return;}
   a.forEach(function(pr){
    var k=document.createElement('div');k.className='kartu';k.style.cssText='background:#1E1F23;border:1px solid #333;border-radius:14px;padding:12px 16px;display:flex;gap:8px;align-items:center';
    var n=document.createElement('b');n.textContent=pr.name;n.style.flex='1';k.appendChild(n);
    k.appendChild(chip('Buka','#335FFF',function(){buka(pr.id);}));
    k.appendChild(chip('Nama','#34353b',function(){var x=prompt('Nama baru',pr.name);if(x&&x.trim()){simpan(semua().map(function(q){if(q.id===pr.id)q.name=x.trim();return q;}));gambar();}}));
    k.appendChild(chip('Export','#34353b',function(){var d=localStorage.getItem('p:'+pr.id);if(!d)alert('Buka project ini dulu sebelum export.');else App.exportFile(pr.name+'.m3d',d);}));
    k.appendChild(chip('Hapus','#8c2f2a',function(){if(confirm('Hapus "'+pr.name+'"?')){simpan(semua().filter(function(q){return q.id!==pr.id;}));localStorage.removeItem('p:'+pr.id);gambar();}}));
    panel.appendChild(k);
   });
  };
  window.addEventListener('click',function(e){
   var b=e.target.closest('button,a');if(!b)return;
   if(b.closest('#btn-open-new, #btn-empty-new')){baru();}
   else if(b.closest('#btn-open-import, #btn-empty-import')){pilih.click();}
   else if(b.closest('aside')){
    var menu=['MCP Server','Projects','Settings','Help','Home'].filter(function(m){return b.textContent.indexOf(m)>=0;})[0];if(!menu)return;
    var item=Array.prototype.slice.call(document.querySelectorAll('aside nav button, aside nav a'));
    var on=item.filter(function(x){return x.dataset.on;})[0]||item[0];
    if(on&&on!==b&&item.indexOf(b)>=0){var k=on.className;on.className=b.className;b.className=k;delete on.dataset.on;b.dataset.on='1';}
    menuAktif=menu;gambar();
   } else return;
   e.stopPropagation();e.preventDefault();
  },true);
  gambar();
 } else if(page==='mcp_server_settings.html'){
  if(embed){var h=document.querySelector('header');if(h)h.style.display='none';}
  /* panel MCP asli menggantikan isi contoh */
  var m=document.querySelector('main');m.innerHTML='';
  var kotak=document.createElement('div');kotak.style.cssText='background:#1E1F23;border:1px solid #333;border-radius:16px;padding:20px;display:flex;flex-direction:column;gap:12px;max-width:900px;margin:0 auto;width:100%';
  var judul=document.createElement('b');var url=document.createElement('code');url.style.cssText='background:#111216;padding:12px;border-radius:10px;word-break:break-all';
  var ket=document.createElement('p');ket.style.cssText='font-size:12px;color:#ABABB0';
  ket.textContent='1) Pasang Worker relay di Cloudflare. 2) Salin token ke secret TOKEN. 3) Isi domain, buka sebuah project, lalu Nyalakan. Aplikasi harus tetap terbuka saat AI bekerja. Jangan bagikan token atau URL.';
  var log=document.createElement('pre');log.style.cssText='font-size:12px;max-height:200px;overflow:auto';
  var tombol=chip('', '#335FFF',function(){var e=App.mcpToggle();if(e)alert(e);isi();});
  var domain=document.createElement('input');domain.placeholder='Domain relay, contoh: mcp.rublend.my.id (kosong = lokal saja)';
  domain.style.cssText='background:#111216;color:#fff;border:1px solid #333;padding:12px;border-radius:10px';
  if(window.App&&App.mcpInfo)domain.value=JSON.parse(App.mcpInfo()).domain;
  domain.addEventListener('change',function(){App.mcpDomain(domain.value);});
  var token=chip('Salin token (untuk secret Worker)','#34353b',function(){App.copy(App.mcpToken());});
  var salin=chip('Salin URL','#34353b',function(){var d=JSON.parse(App.mcpInfo());if(d.url)App.copy(d.url);});
  [judul,tombol,domain,token,url,salin,ket,log].forEach(function(x){kotak.appendChild(x);});m.appendChild(kotak);
  var isi=function(){if(!window.App||!App.mcpInfo){judul.textContent='MCP hanya berjalan di aplikasi.';return;}
   var d=JSON.parse(App.mcpInfo());judul.textContent=d.on?'Server MCP menyala'+(d.relay?' · relay: '+d.relay:''):'Server MCP mati';tombol.textContent=d.on?'Matikan':'Nyalakan';
   url.textContent=d.url||'-';log.textContent=d.log.join('\n')||'Belum ada aktivitas.';};
  isi();setInterval(isi,1500);
 } else if(page!=='landscape_3d_editor.html'){
  bar([chip('Belum berfungsi','#5a4300'),chip('✕ Keluar mode','#335FFF',function(){location.href='landscape_3d_editor.html';})]);
 }
 addEventListener('load',gulir);addEventListener('resize',gulir);setTimeout(gulir,300);
})();
