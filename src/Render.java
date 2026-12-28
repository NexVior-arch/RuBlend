package com.nexsus.mesh3d;
import java.io.*; import java.util.*; import java.util.zip.*;

/** Renderer software tanpa Android: teks .m3d -> PNG atau OBJ. Geometri sama dengan editor. */
final class Render {
 private static float[][] ring(int n,float r,float y){float[][] a=new float[n][];for(int i=0;i<n;i++){double t=i*2*Math.PI/n;a[i]=new float[]{(float)Math.cos(t)*r,y,(float)Math.sin(t)*r};}return a;}
 private static void strip(List<float[][]> f,float[][] a,float[][] b){for(int i=0;i<a.length;i++){int j=(i+1)%a.length;f.add(new float[][]{a[i],b[i],b[j],a[j]});}}
 static List<float[][]> mesh(int type){
  List<float[][]> f=new ArrayList<float[][]>();
  if(type==0){float[][] c={{-1,-1,-1},{1,-1,-1},{1,1,-1},{-1,1,-1},{-1,-1,1},{1,-1,1},{1,1,1},{-1,1,1}};
   for(int[] q:new int[][]{{0,3,2,1},{4,5,6,7},{0,1,5,4},{2,3,7,6},{1,2,6,5},{0,4,7,3}})f.add(new float[][]{c[q[0]],c[q[1]],c[q[2]],c[q[3]]});}
  else if(type==1){float[][] prev=null;for(int i=0;i<=8;i++){double a=-Math.PI/2+i*Math.PI/8;float[][] r=ring(16,(float)Math.cos(a),(float)Math.sin(a));if(prev!=null)strip(f,prev,r);prev=r;}}
  else if(type==2){float[][] lo=ring(20,1,-1),hi=ring(20,1,1);strip(f,lo,hi);f.add(lo);float[][] top=new float[20][];for(int i=0;i<20;i++)top[i]=hi[19-i];f.add(top);}
  else if(type==3){float[][] b=ring(20,1,-1);for(int i=0;i<20;i++)f.add(new float[][]{b[i],{0,1,0},b[(i+1)%20]});f.add(b);}
  else if(type==4){float[][] prev=null;for(int k=0;k<=10;k++){double b=k*2*Math.PI/10;float[][] r=ring(20,1+.35f*(float)Math.cos(b),.35f*(float)Math.sin(b));if(prev!=null)strip(f,prev,r);prev=r;}}
  else if(type==5)f.add(new float[][]{{-1,0,-1},{-1,0,1},{1,0,1},{1,0,-1}});
  return f;
 }
 static final class Item{int type,color;String name;float[] v;}
 private static float[] floats(String s){String[] a=s.split(",");float[] v=new float[9];for(int i=0;i<9;i++)v[i]=Float.parseFloat(a[i]);return v;}
 /** frame <= 0 berarti transform dasar; selain itu keyframe diinterpolasi. */
 static List<Item> scene(String data,int frame){
  List<Item> out=new ArrayList<Item>();String[] lines=data.split("\n");
  for(int n=1;n<lines.length;n++){
   String[] f=lines[n].split(";",-1);if(f.length<7||(f.length>7&&f[7].equals("1")))continue;
   Item it=new Item();it.type=Integer.parseInt(f[0]);it.name=f[1];it.color=Integer.parseInt(f[2]);it.v=floats(f[5]);
   if(frame>0&&f[6].length()>0){
    TreeMap<Integer,float[]> keys=new TreeMap<Integer,float[]>();
    for(String k:f[6].split("\\|")){int c=k.indexOf(':');if(c>0)keys.put(Integer.parseInt(k.substring(0,c)),floats(k.substring(c+1)));}
    if(!keys.isEmpty()){
     Map.Entry<Integer,float[]> a=keys.floorEntry(frame),b=keys.ceilingEntry(frame);if(a==null)a=b;if(b==null)b=a;
     float t=b.getKey().equals(a.getKey())?0:(frame-a.getKey())/(float)(b.getKey()-a.getKey());
     for(int i=0;i<9;i++)it.v[i]=a.getValue()[i]+(b.getValue()[i]-a.getValue()[i])*t;}
   }
   out.add(it);
  }
  return out;
 }
 static float[] world(float[] p,float[] v){
  double x=p[0]*v[6],y=p[1]*v[7],z=p[2]*v[8],d=Math.PI/180,c,s,a,b;
  c=Math.cos(v[3]*d);s=Math.sin(v[3]*d);a=y*c-z*s;b=y*s+z*c;y=a;z=b;
  c=Math.cos(v[4]*d);s=Math.sin(v[4]*d);a=x*c+z*s;b=-x*s+z*c;x=a;z=b;
  c=Math.cos(v[5]*d);s=Math.sin(v[5]*d);a=x*c-y*s;b=x*s+y*c;x=a;y=b;
  return new float[]{(float)x+v[0],(float)y+v[1],(float)z+v[2]};
 }
 static String obj(String data){
  StringBuilder s=new StringBuilder("# RuBlend\n");int base=1;
  for(Item it:scene(data,0)){List<float[][]> m=mesh(it.type);if(m.isEmpty())continue;s.append("o ").append(it.name.replace(' ','_')).append('\n');
   for(float[][] face:m){for(float[] p:face){float[] w=world(p,it.v);s.append(String.format(Locale.US,"v %.5f %.5f %.5f\n",w[0],w[1],w[2]));}
    s.append('f');for(int i=0;i<face.length;i++)s.append(' ').append(base++);s.append('\n');}}
  return s.toString();
 }

 private final int W,H; private final int[] pix; private final float[] depth;
 private Render(int w,int h){W=w;H=h;pix=new int[w*h];depth=new float[w*h];Arrays.fill(pix,0x111216);}
 private void tri(float[] a,float[] b,float[] c,int col){
  float area=(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);if(Math.abs(area)<1e-6f)return;
  int x0=Math.max(0,(int)Math.floor(Math.min(a[0],Math.min(b[0],c[0])))),x1=Math.min(W-1,(int)Math.ceil(Math.max(a[0],Math.max(b[0],c[0]))));
  int y0=Math.max(0,(int)Math.floor(Math.min(a[1],Math.min(b[1],c[1])))),y1=Math.min(H-1,(int)Math.ceil(Math.max(a[1],Math.max(b[1],c[1]))));
  for(int y=y0;y<=y1;y++)for(int x=x0;x<=x1;x++){
   float px=x+.5f,py=y+.5f;
   float u=((b[0]-px)*(c[1]-py)-(b[1]-py)*(c[0]-px))/area,v=((c[0]-px)*(a[1]-py)-(c[1]-py)*(a[0]-px))/area,w=1-u-v;
   if(u<0||v<0||w<0)continue;
   float z=u*a[2]+v*b[2]+w*c[2];int i=y*W+x;if(z>depth[i]){depth[i]=z;pix[i]=col;}
  }
 }
 /** yaw/pitch dalam derajat; dist <= 0 berarti diatur otomatis supaya semua objek terlihat. */
 static byte[] png(String data,int frame,float yaw,float pitch,float dist,int width,int height){
  List<Item> items=scene(data,frame);
  float[] lo={-2,0,-2},hi={2,2,2};boolean first=true;
  for(Item it:items)for(float[][] f:mesh(it.type))for(float[] p:f){float[] w=world(p,it.v);for(int k=0;k<3;k++){if(first){lo[k]=w[k];hi[k]=w[k];}lo[k]=Math.min(lo[k],w[k]);hi[k]=Math.max(hi[k],w[k]);}first=false;}
  float[] mid=new float[3];double radius=0;for(int k=0;k<3;k++){mid[k]=(lo[k]+hi[k])/2;radius+=(hi[k]-lo[k])*(hi[k]-lo[k]);}
  radius=Math.sqrt(radius)/2;if(dist<=0)dist=(float)Math.max(6,radius*2.6);
  Render r=new Render(width*2,height*2);
  double cy=Math.cos(Math.toRadians(yaw)),sy=Math.sin(Math.toRadians(yaw)),cp=Math.cos(Math.toRadians(pitch)),sp=Math.sin(Math.toRadians(pitch));
  float focal=r.H*1.3f;
  /* grid lantai */
  for(int g=-10;g<=10;g++)for(int axis=0;axis<2;axis++)for(int s=0;s<200;s++){
   float t=-10+s*.1f;float[] p=axis==0?new float[]{g,0,t}:new float[]{t,0,g};
   float[] q=r.project(p,mid,cy,sy,cp,sp,dist,focal);if(q==null)continue;
   int x=(int)q[0],y=(int)q[1];for(int ox=0;ox<2;ox++)for(int oy=0;oy<2;oy++){int X=x+ox,Y=y+oy;if(X>=0&&Y>=0&&X<r.W&&Y<r.H&&q[2]>r.depth[Y*r.W+X]){r.depth[Y*r.W+X]=q[2];r.pix[Y*r.W+X]=g==0?(axis==0?0x4269ff:0xff5449):0x34353a;}}
  }
  for(Item it:items)for(float[][] face:mesh(it.type)){
   float[][] view=new float[face.length][],scr=new float[face.length][];boolean ok=true;
   for(int i=0;i<face.length;i++){float[] w=world(face[i],it.v);view[i]=r.view(w,mid,cy,sy,cp,sp);scr[i]=r.project(w,mid,cy,sy,cp,sp,dist,focal);if(scr[i]==null)ok=false;}
   if(!ok)continue;
   float[] a=view[0],b=view[1],c=view[2];
   double nx=(b[1]-a[1])*(c[2]-a[2])-(b[2]-a[2])*(c[1]-a[1]),ny=(b[2]-a[2])*(c[0]-a[0])-(b[0]-a[0])*(c[2]-a[2]),nz=(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]),len=Math.sqrt(nx*nx+ny*ny+nz*nz);
   if(len==0)continue;if(nz<0){nx=-nx;ny=-ny;nz=-nz;}
   double light=.35+.65*Math.max(0,(-.4*nx+.65*ny+.65*nz)/len);
   int col=((int)Math.min(255,((it.color>>16)&255)*light)<<16)|((int)Math.min(255,((it.color>>8)&255)*light)<<8)|(int)Math.min(255,(it.color&255)*light);
   for(int i=1;i+1<face.length;i++)r.tri(scr[0],scr[i],scr[i+1],col);
  }
  return r.encode(width,height);
 }
 private float[] view(float[] p,float[] mid,double cy,double sy,double cp,double sp){
  double x=p[0]-mid[0],y=p[1]-mid[1],z=p[2]-mid[2];double a=x*cy-z*sy,b=x*sy+z*cy;return new float[]{(float)a,(float)(y*cp-b*sp),(float)(y*sp+b*cp)};
 }
 /* z hasil = 1/jarak: makin besar makin dekat */
 private float[] project(float[] p,float[] mid,double cy,double sy,double cp,double sp,float dist,float focal){
  float[] q=view(p,mid,cy,sy,cp,sp);float d=dist-q[2];if(d<.5f)return null;return new float[]{W/2f+q[0]*focal/d,H/2f-q[1]*focal/d,1/d};
 }
 private byte[] encode(int w,int h){
  try{
   byte[] raw=new byte[h*(w*3+1)];int n=0;
   for(int y=0;y<h;y++){raw[n++]=0;for(int x=0;x<w;x++){int r=0,g=0,b=0;for(int k=0;k<4;k++){int c=pix[(y*2+k/2)*W+x*2+k%2];r+=(c>>16)&255;g+=(c>>8)&255;b+=c&255;}raw[n++]=(byte)(r/4);raw[n++]=(byte)(g/4);raw[n++]=(byte)(b/4);}}
   Deflater d=new Deflater(9);d.setInput(raw);d.finish();ByteArrayOutputStream z=new ByteArrayOutputStream();byte[] buf=new byte[8192];while(!d.finished())z.write(buf,0,d.deflate(buf));d.end();
   ByteArrayOutputStream out=new ByteArrayOutputStream();out.write(new byte[]{(byte)137,80,78,71,13,10,26,10});
   ByteArrayOutputStream hd=new ByteArrayOutputStream();DataOutputStream dh=new DataOutputStream(hd);dh.writeInt(w);dh.writeInt(h);dh.write(new byte[]{8,2,0,0,0});
   chunk(out,"IHDR",hd.toByteArray());chunk(out,"IDAT",z.toByteArray());chunk(out,"IEND",new byte[0]);return out.toByteArray();
  }catch(IOException e){throw new IllegalStateException("gagal membuat gambar");}
 }
 private static void chunk(OutputStream out,String type,byte[] data)throws IOException{
  DataOutputStream o=new DataOutputStream(out);byte[] t=type.getBytes("US-ASCII");CRC32 c=new CRC32();c.update(t);c.update(data);
  o.writeInt(data.length);o.write(t);o.write(data);o.writeInt((int)c.getValue());
 }
 private static final char[] B64="ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".toCharArray();
 /* java.util.Base64 tidak ada di Android lama */
 static String base64(byte[] d){StringBuilder s=new StringBuilder((d.length+2)/3*4);
  for(int i=0;i<d.length;i+=3){int n=(d[i]&255)<<16|(i+1<d.length?(d[i+1]&255)<<8:0)|(i+2<d.length?d[i+2]&255:0);
   s.append(B64[n>>18]).append(B64[(n>>12)&63]).append(i+1<d.length?B64[(n>>6)&63]:'=').append(i+2<d.length?B64[n&63]:'=');}
  return s.toString();}
}
