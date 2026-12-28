package com.nexsus.mesh3d;
import java.io.*; import java.net.*;

/** Mengambil permintaan MCP dari Worker, menjalankannya di HP, lalu mengirim balasannya. */
final class Relay {
 private final Mcp mcp; private final String base;
 private volatile boolean jalan; private volatile HttpURLConnection aktif;
 volatile String status="mati";
 Relay(Mcp mcp,String alamat,String token){this.mcp=mcp;this.base=alamat+"/app/"+token;}
 boolean jalan(){return jalan;}
 void start(){
  jalan=true;status="menyambung";
  Thread t=new Thread(){public void run(){
   while(jalan){
    try{ambil();}
    catch(Exception e){if(jalan){status="gagal: "+e.getMessage();try{Thread.sleep(3000);}catch(InterruptedException x){break;}}}
   }
   status="mati";
  }};t.setDaemon(true);t.start();
 }
 void stop(){jalan=false;HttpURLConnection c=aktif;if(c!=null)c.disconnect();status="mati";}
 private static String baca(InputStream in)throws IOException{
  ByteArrayOutputStream b=new ByteArrayOutputStream();byte[] buf=new byte[4096];int n;
  while((n=in.read(buf))>0){b.write(buf,0,n);if(b.size()>200000)throw new IOException("terlalu besar");}
  in.close();return b.toString("UTF-8");
 }
 private void ambil()throws IOException{
  HttpURLConnection c=(HttpURLConnection)new URL(base+"/next").openConnection();aktif=c;
  c.setConnectTimeout(15000);c.setReadTimeout(40000);
  int kode=c.getResponseCode();
  if(kode==204){status="tersambung";return;}
  if(kode!=200)throw new IOException(kode==404?"Worker masih versi lama, pasang worker.js baru":"HTTP "+kode);
  status="tersambung";String id=c.getHeaderField("x-id"),balas=mcp.handle(baca(c.getInputStream()));
  if(balas==null||id==null)return;
  HttpURLConnection r=(HttpURLConnection)new URL(base+"/reply/"+id).openConnection();
  r.setConnectTimeout(15000);r.setReadTimeout(20000);r.setRequestMethod("POST");r.setDoOutput(true);
  OutputStream o=r.getOutputStream();o.write(balas.getBytes("UTF-8"));o.close();r.getResponseCode();
 }
}
