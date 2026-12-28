// Membuat assets/ dari design/: CSS Tailwind v3 dan font disimpan lokal supaya app jalan offline.
const fs=require('fs'), path=require('path'), vm=require('vm');
const tailwind=require('tailwindcss'), postcss=require('postcss');
const out='assets'; fs.rmSync(out,{recursive:true,force:true}); fs.mkdirSync(out+'/fonts',{recursive:true});
const faces=[];
function font(family,file,weight){
  const name=path.basename(file);
  fs.copyFileSync(require.resolve(file),`${out}/fonts/${name}`);
  faces.push(`@font-face{font-family:'${family}';src:url(fonts/${name}) format('woff2');font-weight:${weight};font-display:block}`);
}
for(const w of [600,700]) font('Mulish',`@fontsource/mulish/files/mulish-latin-${w}-normal.woff2`,w);
for(const w of [400,500,600]) font('Instrument Sans',`@fontsource/instrument-sans/files/instrument-sans-latin-${w}-normal.woff2`,w);
font('Spline Sans Mono','@fontsource/spline-sans-mono/files/spline-sans-mono-latin-500-normal.woff2',500);
font('Material Symbols Outlined','material-symbols/material-symbols-outlined.woff2','100 700');
// Aturan dasar ikon yang biasanya datang dari CSS Google Fonts (tanpa ini ikon tampil sebagai tulisan)
faces.push(`.material-symbols-outlined{font-family:'Material Symbols Outlined';font-weight:normal;font-style:normal;font-size:24px;line-height:1;letter-spacing:normal;text-transform:none;white-space:nowrap;direction:ltr;-webkit-font-feature-settings:'liga';font-feature-settings:'liga';-webkit-font-smoothing:antialiased}`);
fs.writeFileSync(out+'/fonts.css',faces.join('\n'));
// Layar desain setinggi 1024px; dilepas supaya pas di HP yang lebar
fs.writeFileSync(out+'/fit.css',`html,body{min-height:0!important;height:100vh!important}
html{overflow:hidden!important}body{overflow-x:hidden!important;overflow-y:auto!important}
.min-h-\\[1024px\\]{min-height:0!important;height:100vh!important}`);
(async()=>{
  for(const f of fs.readdirSync('design')){
    if(!f.endsWith('.html')){fs.copyFileSync('design/'+f,`${out}/${f}`);continue;}
    let html=fs.readFileSync('design/'+f,'utf8');
    const cfgTag=html.match(/<script id="tailwind-config">([\s\S]*?)<\/script>/);
    if(!cfgTag) throw new Error(f+': tailwind-config tidak ditemukan');
    const box={module:{},globalThis:{}}; vm.runInNewContext(cfgTag[1],box);
    const config=Object.assign({},box.module.exports,{content:[{raw:html,extension:'html'}],
      plugins:[require('@tailwindcss/forms'),require('@tailwindcss/container-queries')]});
    const css=(await postcss([tailwind(config)]).process('@tailwind base;@tailwind components;@tailwind utilities;',{from:undefined})).css;
    const name=f.replace('.html','.tw.css'); fs.writeFileSync(`${out}/${name}`,css);
    html=html.replace(cfgTag[0],'')
      .replace(/<script src="https:\/\/cdn\.tailwindcss\.com[^"]*"><\/script>/g,'')
      .replace(/<link[^>]+fonts\.(googleapis|gstatic)\.com[^>]*>/g,'')
      .replace(/<meta name="viewport"[^>]*>/,'<meta name="viewport" id="vp" content="width=1600"><script>(function(){var r=window.App?App.ratio():2.2;document.getElementById("vp").content="width="+Math.round(720*r);})();</script>')
      // CDN menaruh CSS di akhir <head>, urutannya dipertahankan
      .replace('</head>',`<link rel="stylesheet" href="fonts.css"><link rel="stylesheet" href="${name}"><link rel="stylesheet" href="fit.css"></head>`)
      .replace('</body>','<script src="dialog.js"></script>'+(f==='landscape_3d_editor.html'?'<script src="gpu.js"></script><script src="editor.js"></script>':'')+'<script src="ux.js"></script><script src="nav.js"></script></body>');
    if(/cdn\.tailwindcss|fonts\.googleapis\.com\/css/.test(html)) throw new Error(f+': masih ada tautan online');
    fs.writeFileSync(`${out}/${f}`,html);
  }
})().catch(e=>{console.error(e);process.exit(1);});
