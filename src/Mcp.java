package com.nexsus.mesh3d;
import java.io.*; import java.net.*; import java.util.*;

/** Server MCP (JSON-RPC lewat HTTP) di 127.0.0.1. Java murni supaya bisa dites di komputer. */
final class Mcp {
 interface Scene{String command(String input);}
 private final Scene scene; private final String token; private ServerSocket server;
 final LinkedList<String> log=new LinkedList<String>();
 Mcp(Scene s,String token){scene=s;this.token=token;}

 synchronized void start(int port)throws IOException{
  if(server!=null)return;
  final ServerSocket s=new ServerSocket(port,8,InetAddress.getByName("127.0.0.1"));server=s;
  Thread t=new Thread(){public void run(){while(!s.isClosed()){try{final Socket c=s.accept();new Thread(){public void run(){serve(c);}}.start();}catch(IOException e){break;}}}};
  t.setDaemon(true);t.start();
 }
 synchronized void stop(){if(server!=null){try{server.close();}catch(IOException e){}server=null;}}
 synchronized int port(){return server==null?0:server.getLocalPort();}

 private static String line(InputStream in)throws IOException{
  StringBuilder b=new StringBuilder();int c;
  while((c=in.read())>=0&&c!='\n'){if(c!='\r')b.append((char)c);if(b.length()>8000)throw new IOException("header");}
  return c<0&&b.length()==0?null:b.toString();
 }
 private void serve(Socket c){
  try{
   c.setSoTimeout(15000);InputStream in=new BufferedInputStream(c.getInputStream());
   String first=line(in);if(first==null)return;String[] req=first.split(" ");int len=0;String h;
   while((h=line(in))!=null&&h.length()>0)if(h.toLowerCase(Locale.US).startsWith("content-length:"))len=Integer.parseInt(h.substring(15).trim());
   if(req.length<2||!req[1].equals("/mcp/"+token)){reply(c,"404 Not Found","");return;}
   if(!req[0].equals("POST")){reply(c,"405 Method Not Allowed","");return;}
   if(len<=0||len>200000){reply(c,"413 Too Large","");return;}
   byte[] body=new byte[len];new DataInputStream(in).readFully(body);
   String out=handle(new String(body,"UTF-8"));
   reply(c,out==null?"202 Accepted":"200 OK",out==null?"":out);
  }catch(Exception e){}finally{try{c.close();}catch(IOException e){}}
 }
 private void reply(Socket c,String status,String body)throws IOException{
  byte[] b=body.getBytes("UTF-8");OutputStream o=c.getOutputStream();
  o.write(("HTTP/1.1 "+status+"\r\nContent-Type: application/json\r\nContent-Length: "+b.length+"\r\nConnection: close\r\n\r\n").getBytes("UTF-8"));o.write(b);o.flush();
 }

 @SuppressWarnings("unchecked")
 String handle(String text){
  Object id=null;
  try{
   Map<String,Object> m=(Map<String,Object>)Json.parse(text);id=m.get("id");String method=String.valueOf(m.get("method"));
   if(id==null)return null;
   Map<String,Object> p=m.get("params") instanceof Map?(Map<String,Object>)m.get("params"):new HashMap<String,Object>();
   Object result;
   if(method.equals("initialize"))result=map("protocolVersion",p.containsKey("protocolVersion")?p.get("protocolVersion"):"2025-03-26","capabilities",map("tools",map()),"serverInfo",map("name","rublend","version","0.19"));
   else if(method.equals("ping"))result=map();
   else if(method.equals("tools/list"))result=map("tools",tools());
   else if(method.equals("tools/call")){
    String name=String.valueOf(p.get("name"));String out;boolean err=false;
    try{out=call(name,p.get("arguments") instanceof Map?(Map<String,Object>)p.get("arguments"):new HashMap<String,Object>());}
    catch(RuntimeException e){out=e.getMessage();err=true;}
    synchronized(log){log.addFirst((err?"gagal ":"")+name);while(log.size()>20)log.removeLast();}
    result=map("content",Arrays.asList(map("type","text","text",out)),"isError",err);
   } else return Json.write(map("jsonrpc","2.0","id",id,"error",map("code",-32601,"message","method tidak dikenal")));
   return Json.write(map("jsonrpc","2.0","id",id,"result",result));
  }catch(RuntimeException e){return Json.write(map("jsonrpc","2.0","id",id,"error",map("code",-32700,"message","permintaan tidak valid")));}
 }
 static Map<String,Object> map(Object... kv){Map<String,Object> m=new LinkedHashMap<String,Object>();for(int i=0;i<kv.length;i+=2)m.put((String)kv[i],kv[i+1]);return m;}

 private static Object tool(String name,String desc,String... params){
  Map<String,Object> props=map();List<String> need=new ArrayList<String>();
  for(String s:params){String[] a=s.split(":");props.put(a[0],a[1].equals("vec")?map("type","array","items",map("type","number")):map("type",a[1]));if(a.length>2)need.add(a[0]);}
  return map("name",name,"description",desc,"inputSchema",map("type","object","properties",props,"required",need));
 }
 private List<Object> tools(){return Arrays.asList(
  tool("list_scene","Daftar objek: indeks, nama, transform, warna, keyframe. Panggil dulu sebelum mengubah."),
  tool("add_object","Tambah bentuk dasar: cube, sphere, cylinder, cone, torus, plane.","type:string:!"),
  tool("list_library","Daftar aset siap pakai."),
  tool("add_asset","Tambah aset dari library di posisi x,y,z (y ke atas).","name:string:!","location:vec"),
  tool("set_transform","Ubah posisi, rotasi (derajat), skala. Yang tidak diisi tetap.","index:integer:!","location:vec","rotation:vec","scale:vec"),
  tool("set_material","Warna #RRGGBB, roughness dan metallic 0..1.","index:integer:!","color:string:!","roughness:number","metallic:number"),
  tool("set_keyframe","Simpan keyframe di frame tertentu (24 fps). Transform yang diisi dipakai untuk frame itu.","index:integer:!","frame:integer:!","location:vec","rotation:vec","scale:vec"),
  tool("delete_keyframe","Hapus keyframe.","index:integer:!","frame:integer:!"),
  tool("duplicate_object","Duplikat objek.","index:integer:!"),
  tool("delete_object","Hapus objek. Indeks setelahnya bergeser.","index:integer:!"),
  tool("undo","Batalkan satu perubahan."));}

 private String run(String cmd){
  String r=scene.command(cmd);int n=r.indexOf('\n');String data=r.substring(n+1);
  if(!r.startsWith("ok"))throw new IllegalStateException(data);return data;
 }
 private static int num(Map<String,Object> a,String k){Object v=a.get(k);if(!(v instanceof Number))throw new IllegalArgumentException(k+" wajib angka");return ((Number)v).intValue();}
 private static void vec(Map<String,Object> a,String k,float[] v,int at){
  Object o=a.get(k);if(o==null)return;
  if(!(o instanceof List)||((List<?>)o).size()!=3)throw new IllegalArgumentException(k+" harus 3 angka");
  for(int i=0;i<3;i++){Object x=((List<?>)o).get(i);if(!(x instanceof Number))throw new IllegalArgumentException(k+" harus 3 angka");v[at+i]=((Number)x).floatValue();}
 }
 private String[] object(int i){
  String[] l=run("save").split("\n");if(i<0||i+1>=l.length)throw new IllegalArgumentException("objek tidak ada");return l[i+1].split(";",-1);
 }
 private void transform(int i,Map<String,Object> a){
  String[] s=object(i)[5].split(",");float[] v=new float[9];for(int k=0;k<9;k++)v[k]=Float.parseFloat(s[k]);
  float[] old=v.clone();vec(a,"location",v,0);vec(a,"rotation",v,3);vec(a,"scale",v,6);
  if(Arrays.equals(old,v))return;
  StringBuilder c=new StringBuilder("set "+i);for(float f:v)c.append(' ').append(f);run(c.toString());
 }
 static final String[] TYPES={"cube","sphere","cylinder","cone","torus","plane"};
 /* aset: {tipe, x,y,z, sx,sy,sz, warna} */
 static final Map<String,float[][]> ASSETS=new LinkedHashMap<String,float[][]>();
 static{
  ASSETS.put("tree",new float[][]{{2,0,1,0,.25f,1,.25f,0x6e4a2d},{1,0,2.8f,0,1.3f,1.2f,1.3f,0x3f8a3a},{1,.7f,2.4f,.3f,.8f,.8f,.8f,0x4f9c45}});
  ASSETS.put("house",new float[][]{{0,0,1.5f,0,2,1.5f,1.6f,0xd9b98a},{3,0,3.9f,0,2.6f,.9f,2.6f,0x9c4a35},{0,0,.9f,1.62f,.45f,.9f,.05f,0x6e4a2d},{0,-1.1f,1.8f,1.62f,.4f,.4f,.05f,0x8fc6e8},{0,1.1f,1.8f,1.62f,.4f,.4f,.05f,0x8fc6e8}});
  ASSETS.put("sword",new float[][]{{0,0,2.6f,0,.14f,1.6f,.05f,0xcfd4da},{3,0,4.5f,0,.14f,.3f,.05f,0xcfd4da},{0,0,1,0,.7f,.1f,.14f,0xd9a520},{2,0,.45f,0,.11f,.45f,.11f,0x4a2f1d},{1,0,0,0,.18f,.18f,.18f,0xd9a520}});
  ASSETS.put("character",new float[][]{{0,-.3f,.6f,0,.25f,.6f,.25f,0x2a50aa},{0,.3f,.6f,0,.25f,.6f,.25f,0x2a50aa},{0,0,1.8f,0,.6f,.6f,.3f,0xc8382f},{0,-.85f,1.8f,0,.22f,.6f,.25f,0xf0c29a},{0,.85f,1.8f,0,.22f,.6f,.25f,0xf0c29a},{0,0,2.8f,0,.38f,.38f,.38f,0xf0c29a},{0,0,3.22f,0,.42f,.1f,.42f,0x5a3820}});
  ASSETS.put("table",new float[][]{{0,0,1.5f,0,1.6f,.08f,.9f,0x8a5a37},{0,-1.4f,.72f,-.7f,.08f,.72f,.08f,0x5a3820},{0,1.4f,.72f,-.7f,.08f,.72f,.08f,0x5a3820},{0,-1.4f,.72f,.7f,.08f,.72f,.08f,0x5a3820},{0,1.4f,.72f,.7f,.08f,.72f,.08f,0x5a3820}});
  ASSETS.put("lamp",new float[][]{{2,0,.1f,0,.4f,.1f,.4f,0x333338},{2,0,2,0,.08f,2,.08f,0x333338},{1,0,4.2f,0,.35f,.35f,.35f,0xffd996}});
 }

 String call(String name,Map<String,Object> a){
  if(run("id").length()==0)throw new IllegalStateException("Buka project dulu di aplikasi.");
  if(name.equals("list_scene")){
   String[] l=run("save").split("\n");StringBuilder b=new StringBuilder("indeks | nama | pos,rot,skala | warna | keyframe\n");
   for(int i=1;i<l.length;i++){String[] f=l[i].split(";",-1);b.append(i-1).append(" | ").append(f[1]).append(" | ").append(f[5]).append(" | ").append(String.format("#%06x",Integer.parseInt(f[2])&0xffffff)).append(" | ").append(f[6]).append('\n');}
   return b.toString();
  }
  if(name.equals("add_object")){
   int t=Arrays.asList(TYPES).indexOf(String.valueOf(a.get("type")).toLowerCase(Locale.US));
   if(t<0)throw new IllegalArgumentException("type: "+Arrays.toString(TYPES));return "Objek dibuat, indeks "+run("add "+t);
  }
  if(name.equals("list_library"))return ASSETS.keySet().toString();
  if(name.equals("add_asset")){
   String key=String.valueOf(a.get("name"));float[][] parts=ASSETS.get(key);if(parts==null)throw new IllegalArgumentException("aset: "+ASSETS.keySet());
   float[] at={0,0,0};vec(a,"location",at,0);List<String> ids=new ArrayList<String>();
   for(float[] p:parts){String i=run("add "+(int)p[0]);run("set "+i+" "+(at[0]+p[1])+" "+(at[1]+p[2])+" "+(at[2]+p[3])+" 0 0 0 "+p[4]+" "+p[5]+" "+p[6]);
    run("mat "+i+" "+(0xff000000|(int)p[7])+" 0.6 0");run("name "+i+" "+key+"_"+i);ids.add(i);}
   return key+" dibuat, indeks "+ids;
  }
  if(name.equals("undo"))return "undo: "+run("undo");
  int i=num(a,"index");
  if(name.equals("set_transform")){transform(i,a);return "OK";}
  if(name.equals("set_material")){
   String hex=String.valueOf(a.get("color")).replace("#","");if(!hex.matches("[0-9a-fA-F]{6}"))throw new IllegalArgumentException("color harus #RRGGBB");
   object(i);double r=a.get("roughness") instanceof Number?((Number)a.get("roughness")).doubleValue():.5,m=a.get("metallic") instanceof Number?((Number)a.get("metallic")).doubleValue():0;
   run("mat "+i+" "+(0xff000000|Integer.parseInt(hex,16))+" "+r+" "+m);return "OK";
  }
  if(name.equals("set_keyframe")){int f=num(a,"frame");transform(i,a);run("key "+i+" "+f);return "Keyframe frame "+f;}
  if(name.equals("delete_keyframe")){run("unkey "+i+" "+num(a,"frame"));return "OK";}
  if(name.equals("duplicate_object"))return "indeks "+run("duplicate "+i);
  if(name.equals("delete_object")){run("delete "+i);return "OK";}
  throw new IllegalArgumentException("tool tidak dikenal");
 }
}
