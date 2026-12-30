/* Renderer GPU (WebGL). Geometri dari Rust. Kalau GPU tidak ada, editor memakai canvas 2D. */
window.GPU=function(cv,call,texData,redraw){
 var el=cv.cloneNode(false);el.id='viewport-gpu';el.style.pointerEvents='none';cv.parentNode.insertBefore(el,cv);
 var gl=el.getContext('webgl',{antialias:true,alpha:true});if(!gl){el.remove();return null;}
 var vs='attribute vec3 p,n,f;uniform mat3 M,N,V;uniform vec3 T;uniform float dist,asp,tile;varying vec3 vn,vp;varying vec2 uv;'+
  'void main(){vec3 w=M*p+T,q=V*w;vn=V*(N*n);vp=vec3(q.xy,q.z-dist);'+
  'vec3 a=abs(f);vec2 t=a.x>=a.y&&a.x>=a.z?vec2(p.z,-p.y):(a.y>=a.z?vec2(p.x,p.z):vec2(p.x,-p.y));uv=(t+1.0)*0.5*tile;'+
  'float d=dist-q.z;gl_Position=vec4(q.x*2.6/asp,q.y*2.6,1.005*d-1.0025,d);}';
 var fs='precision mediump float;varying vec3 vn,vp;varying vec2 uv;uniform vec3 color,key;uniform float rough,metal,flatc,hasTex;uniform sampler2D tx;'+
  'void main(){if(flatc>0.5){gl_FragColor=vec4(color,1.0);return;}'+
  'vec3 base=color;if(hasTex>0.5)base*=texture2D(tx,uv).rgb;base=pow(base,vec3(2.2));'+
  'vec3 v=normalize(-vp),n=normalize(vn);if(dot(n,v)<-0.25)n=-n;vec3 l=normalize(key),h=normalize(l+v);'+
  'float nl=max(dot(n,l),0.0),nv=max(dot(n,v),0.001),nh=max(dot(n,h),0.0),vh=max(dot(v,h),0.0);'+
  'float r=clamp(rough,0.06,1.0),a2=r*r*r*r,dd=nh*nh*(a2-1.0)+1.0,D=a2/(dd*dd),k=(r+1.0)*(r+1.0)/8.0,G=1.0/((nl*(1.0-k)+k)*(nv*(1.0-k)+k));'+
  'vec3 F0=mix(vec3(0.04),base,metal),F=F0+(1.0-F0)*pow(1.0-vh,5.0),diff=base*(1.0-metal);'+
  'vec3 c=(diff*(1.0-F)+D*G*F*0.25)*nl*2.4;'+
  /* pantulan lingkungan tiruan: langit di atas, lantai gelap di bawah */
  'vec3 R=reflect(-v,n);float y=mix(R.y,n.y,r);vec3 env=mix(vec3(0.03,0.028,0.026),vec3(0.55,0.62,0.75),smoothstep(-0.35,0.65,y))+vec3(0.9)*pow(max(dot(R,normalize(vec3(0.6,0.5,0.6))),0.0),mix(64.0,2.0,r))*(1.0-r);'+
  'vec3 amb=mix(vec3(0.06,0.055,0.05),vec3(0.28,0.31,0.37),n.y*0.5+0.5);'+
  'c+=diff*amb+env*(F0+(max(vec3(1.0-r),F0)-F0)*pow(1.0-nv,5.0));'+
  'c=c/(c+vec3(0.6))*1.5;gl_FragColor=vec4(pow(c,vec3(1.0/2.2)),1.0);}';
 function shader(t,s){var o=gl.createShader(t);gl.shaderSource(o,s);gl.compileShader(o);return o;}
 var pr,loc,geo,texs,grid,mati=false;
 function init(){
  pr=gl.createProgram();gl.attachShader(pr,shader(gl.VERTEX_SHADER,vs));gl.attachShader(pr,shader(gl.FRAGMENT_SHADER,fs));gl.linkProgram(pr);
  if(!gl.getProgramParameter(pr,gl.LINK_STATUS))return false;
  gl.useProgram(pr);loc={};'p n f'.split(' ').forEach(function(a){loc[a]=gl.getAttribLocation(pr,a);});
  'M N V T dist asp tile color key rough metal flatc hasTex tx'.split(' ').forEach(function(u){loc[u]=gl.getUniformLocation(pr,u);});
  geo={};texs={};var g=[];for(var i=-8;i<=8;i++)g.push({c:i?[.184,.188,.204]:[.259,.41,1],v:[i,0,-8,i,0,8]},{c:i?[.184,.188,.204]:[1,.33,.29],v:[-8,0,i,8,0,i]});
  grid=g.map(function(x){return{c:x.c,b:buffer(x.v)};});return true;}
 function buffer(a){var b=gl.createBuffer();gl.bindBuffer(gl.ARRAY_BUFFER,b);gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(a),gl.STATIC_DRAW);return b;}
 function bentuk(o){var t=o.type===8?'m'+o.mesh:o.type;if(!geo[t]){var k=Object.keys(geo);if(k.length>60)k.forEach(function(x){gl.deleteBuffer(geo[x].t);gl.deleteBuffer(geo[x].e);delete geo[x];});var d=call('geom '+o.type+'\n'+o.mesh).data.split(';').map(function(x){return x?x.split(',').map(Number):[];});geo[t]={t:buffer(d[0]),nt:d[0].length/9,e:buffer(d[1]),ne:d[1].length/3};}return geo[t];}
 function tekstur(id){if(!id)return null;var t=texs[id];if(t===undefined){var src=texData(id);if(!src)return texs[id]=null;t=texs[id]={ok:false,t:gl.createTexture()};var img=new Image();
   img.onload=function(){gl.bindTexture(gl.TEXTURE_2D,t.t);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGB,gl.RGB,gl.UNSIGNED_BYTE,img);gl.generateMipmap(gl.TEXTURE_2D);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR);t.ok=true;redraw();};img.src=src;}
  return t&&t.ok?t.t:null;}
 function garis(b,n,c){gl.uniform1f(loc.flatc,1);gl.uniform3fv(loc.color,c);gl.bindBuffer(gl.ARRAY_BUFFER,b);gl.vertexAttribPointer(loc.p,3,gl.FLOAT,false,0,0);gl.disableVertexAttribArray(loc.n);gl.disableVertexAttribArray(loc.f);gl.drawArrays(gl.LINES,0,n);}
 function model(M,N,T){gl.uniformMatrix3fv(loc.M,false,M);gl.uniformMatrix3fv(loc.N,false,N);gl.uniform3fv(loc.T,T);}
 el.addEventListener('webglcontextlost',function(e){e.preventDefault();mati=true;});
 el.addEventListener('webglcontextrestored',function(){mati=!init();redraw();});
 if(!init()){el.remove();return null;}
 var I=[1,0,0,0,1,0,0,0,1];
 /* s: objs, sel, dist, wire, view(p), world(p,v), key (arah cahaya di ruang kamera) */
 return function(s){
  if(mati)return;var W=cv.clientWidth,H=cv.clientHeight,r=Math.min(2,window.devicePixelRatio||1);if(!W||!H)return;
  if(el.width!==Math.round(W*r)){el.width=Math.round(W*r);}if(el.height!==Math.round(H*r)){el.height=Math.round(H*r);}
  gl.viewport(0,0,el.width,el.height);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT|gl.DEPTH_BUFFER_BIT);gl.enable(gl.DEPTH_TEST);gl.depthFunc(gl.LEQUAL);
  var V=[];[[1,0,0],[0,1,0],[0,0,1]].forEach(function(a){V=V.concat(s.view(a));});
  gl.uniformMatrix3fv(loc.V,false,V);gl.uniform1f(loc.dist,s.dist);gl.uniform1f(loc.asp,W/H);gl.uniform3fv(loc.key,s.key);gl.uniform1i(loc.tx,0);gl.enableVertexAttribArray(loc.p);
  model(I,I,[0,0,0]);gl.uniform1f(loc.hasTex,0);grid.forEach(function(x){garis(x.b,2,x.c);});
  s.objs.forEach(function(o){var n=o.i;if(o.hide||o.type===6||o.type===7)return;var g=bentuk(o),T=s.world([0,0,0],o.v),M=[],N=[];
   [0,1,2].forEach(function(i){var e=[0,0,0];e[i]=1;var c=s.world(e,o.v).map(function(x,k){return x-T[k];}),sk=o.v[6+i]||1e-4;M=M.concat(c);N=N.concat(c.map(function(x){return x/(sk*sk);}));});
   model(M,N,T);var col=o.color>>>0,rgb=[(col>>16&255)/255,(col>>8&255)/255,(col&255)/255];
   if(!s.wire){var t=tekstur(o.tex);gl.uniform1f(loc.flatc,0);gl.uniform3fv(loc.color,rgb);gl.uniform1f(loc.rough,o.rough);gl.uniform1f(loc.metal,o.metal);gl.uniform1f(loc.tile,o.tile);gl.uniform1f(loc.hasTex,t?1:0);if(t)gl.bindTexture(gl.TEXTURE_2D,t);
    gl.bindBuffer(gl.ARRAY_BUFFER,g.t);['p','n','f'].forEach(function(a,i){gl.enableVertexAttribArray(loc[a]);gl.vertexAttribPointer(loc[a],3,gl.FLOAT,false,36,i*12);});
    gl.enable(gl.POLYGON_OFFSET_FILL);gl.polygonOffset(1,1);gl.drawArrays(gl.TRIANGLES,0,g.nt);gl.disable(gl.POLYGON_OFFSET_FILL);}
   if(s.wire||n===s.sel)garis(g.e,g.ne,n===s.sel?[.2,.37,1]:[.67,.67,.69]);});
 };
};
