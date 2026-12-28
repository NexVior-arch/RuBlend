/* Dialog bergaya RuBlend (pengganti alert/confirm/prompt bawaan), dan matikan seleksi teks. */
var UI=(function(){
 var s=document.createElement('style');
 s.textContent='*{-webkit-user-select:none;user-select:none;-webkit-tap-highlight-color:transparent;-webkit-touch-callout:none}input,textarea{-webkit-user-select:text;user-select:text}';
 document.head.appendChild(s);
 function el(tag,css,teks){var e=document.createElement(tag);e.style.cssText=css;if(teks!==undefined)e.textContent=teks;return e;}
 function buka(judul,isi,tombol){
  var latar=el('div','position:fixed;inset:0;z-index:2000;background:rgba(0,0,0,.6);display:flex;align-items:center;justify-content:center');latar.className='ui-dialog';
  var kotak=el('div','background:#1E1F23;border:1px solid #3a3b40;border-radius:16px;padding:20px;width:420px;max-width:90vw;max-height:90vh;overflow:auto;display:flex;flex-direction:column;gap:14px;font-family:Mulish,sans-serif;color:#fff');
  kotak.appendChild(el('div','font-weight:700;font-size:16px',judul));if(isi)kotak.appendChild(isi);
  var baris=el('div','display:flex;gap:8px;justify-content:flex-end;flex-wrap:wrap');
  tombol.forEach(function(t){
   var b=el('button','border:0;border-radius:10px;padding:12px 18px;font:600 13px Mulish,sans-serif;color:#fff;background:'+(t[1]||'#34353b'),t[0]);
   b.addEventListener('click',function(e){e.stopPropagation();latar.remove();if(t[2])t[2]();});baris.appendChild(b);});
  kotak.appendChild(baris);latar.appendChild(kotak);
  /* klik di dialog tidak diteruskan ke navigasi layar */
  latar.addEventListener('click',function(e){e.stopPropagation();});
  document.body.appendChild(latar);
 }
 return{
  info:function(pesan){buka(pesan,null,[['Oke','#335FFF']]);},
  yakin:function(pesan,ya,label){buka(pesan,null,[['Batal'],[label||'Lanjut','#335FFF',ya]]);},
  tanya:function(judul,awal,ya){
   var i=el('input','background:#111216;color:#fff;border:1px solid #335FFF;border-radius:10px;padding:12px;font-size:15px');i.value=awal||'';
   var ok=function(){var v=i.value.trim();if(v)ya(v);};
   buka(judul,i,[['Batal'],['Simpan','#335FFF',ok]]);i.focus();i.select();},
  pilih:function(judul,daftar){buka(judul,null,daftar.map(function(d){return[d[0],d[2],d[1]];}).concat([['Batal']]));}
 };
})();
