package com.nexsus.mesh3d;
import android.app.NativeActivity;
import android.content.Intent;
import android.os.Bundle;
import java.io.File;
/** Layar utama: UI egui (core/src/ui.rs), di proses terpisah. Proses dimatikan saat ditutup supaya pembukaan berikutnya bersih. */
public class RustUi extends NativeActivity{
 protected void onCreate(Bundle st){
  super.onCreate(st);
  /* project versi lama dipindahkan sekali, tanpa tampilan */
  if(!new File(getFilesDir(),"pindah_selesai").exists())startActivity(new Intent(this,Pindah.class));
 }
 private Relay relay;
 private android.content.SharedPreferences pref(){return getSharedPreferences("mcp",MODE_MULTI_PROCESS);}
 private String token(){String t=pref().getString("token",null);
  if(t==null){byte[] r=new byte[18];new java.security.SecureRandom().nextBytes(r);t=android.util.Base64.encodeToString(r,11);pref().edit().putString("token",t).commit();}
  return t;}
 private String domain(){return pref().getString("domain","mcp.rublend.my.id");}
 private boolean lewatRelay(){return relay!=null&&relay.jalan();}

 /** Satu pintu untuk permintaan dari Rust (core/src/ui.rs). Dipanggil dari thread native. */
 public String minta(String apa,final String a,final String b){try{
  if(apa.equals("mcp")){
   if(lewatRelay()||Integer.parseInt(Core.data("mcp port"))>0){Core.data("mcp stop");if(relay!=null)relay.stop();}
   else if(domain().length()>0){relay=new Relay("https://"+domain(),token());relay.start();}
   else Core.data("mcp start 8742 "+token());}
  else if(apa.equals("mcpInfo")){
   boolean lewat=lewatRelay(),on=lewat||Integer.parseInt(Core.data("mcp port"))>0;
   String url=!on?"":(lewat?"https://"+domain():"http://127.0.0.1:8742")+"/mcp/"+token();
   return (on?"on":"off")+"\n"+url+"\n"+(lewat?String.valueOf(relay.status).replace('\n',' '):"")+"\n"+Core.data("mcp log");}
  else if(apa.equals("audio")){klip=new File(getFilesDir(),"audio/"+b+"/"+a+"_"+System.currentTimeMillis());
   runOnUiThread(new Runnable(){public void run(){startActivityForResult(new Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("audio/*"),4);}});}
  else if(apa.equals("audio_hapus")){File[] l=new File(getFilesDir(),"audio/"+b).listFiles();if(l!=null)for(File f:l)f.delete();}
  else if(apa.equals("salin"))salin(a);
  else if(apa.equals("token"))salin(token());
  else if(apa.equals("domain"))runOnUiThread(new Runnable(){public void run(){ketik("Domain relay (kosong = lokal)",domain(),new Terima(){public void teks(String t){
     pref().edit().putString("domain",t.trim().replaceFirst("^https?://","").replaceAll("/+$","")).commit();}});}});
  else if(apa.equals("tanya"))runOnUiThread(new Runnable(){public void run(){ketik(a.equals("move")?"Geser X Y Z":a.startsWith("obj:")?"Nama objek":a.startsWith("mat:")?"Nama material":a.startsWith("grp:")?"Nama grup":"Nama project",b,new Terima(){public void teks(String t){hasil("nama\n"+a+"\n"+t.replace('\n',' '));}});}});
  else if(apa.equals("import"))runOnUiThread(new Runnable(){public void run(){
   startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),1);}});
  else if(apa.equals("ekspor")&&(proyek=b)!=null)runOnUiThread(new Runnable(){public void run(){
   startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE,a),a.endsWith(".mp4")?3:2);}});
  return "";
 }catch(Exception e){return "Gagal: "+e.getMessage();}}

 private void salin(final String s){runOnUiThread(new Runnable(){public void run(){
  ((android.content.ClipboardManager)getSystemService(CLIPBOARD_SERVICE)).setPrimaryClip(android.content.ClipData.newPlainText("RuBlend",s));
  android.widget.Toast.makeText(RustUi.this,"Disalin",0).show();}});}
 private interface Terima{void teks(String t);}
 private void ketik(String judul,String awal,final Terima t){
  final android.widget.EditText e=new android.widget.EditText(this);e.setSingleLine(true);e.setText(awal);
  new android.app.AlertDialog.Builder(this).setTitle(judul).setView(e).setNegativeButton("Batal",null)
   .setPositiveButton("Simpan",new android.content.DialogInterface.OnClickListener(){public void onClick(android.content.DialogInterface d,int w){t.teks(e.getText().toString());}}).show();}
 /** Ditulis ke file sementara dulu supaya Rust tidak membaca setengah jadi. */
 private void hasil(String s){try{File tmp=new File(getFilesDir(),"hasil.tmp");tulis(tmp,s.getBytes("UTF-8"));tmp.renameTo(new File(getFilesDir(),"hasil"));}
  catch(java.io.IOException e){android.util.Log.w("RuBlend",e);}}
 private static void tulis(File f,byte[] data)throws java.io.IOException{java.io.FileOutputStream o=new java.io.FileOutputStream(f);try{o.write(data);}finally{o.close();}}
 private static byte[] baca(java.io.InputStream in)throws java.io.IOException{
  java.io.ByteArrayOutputStream o=new java.io.ByteArrayOutputStream();byte[] b=new byte[8192];int n;
  try{while((n=in.read(b))>0){o.write(b,0,n);if(o.size()>4000000)throw new java.io.IOException("file terlalu besar");}}finally{in.close();}return o.toByteArray();}
 private File klip;private String proyek="";
 protected void onActivityResult(int kode,int ok,Intent data){
  if(ok!=RESULT_OK||data==null||data.getData()==null)return;
  try{
   if(kode==1){
    String nama="model";android.database.Cursor c=getContentResolver().query(data.getData(),null,null,null,null);
    if(c!=null){try{int i=c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME);if(i>=0&&c.moveToFirst())nama=c.getString(i);}finally{c.close();}}
    tulis(new File(getFilesDir(),"import.data"),baca(getContentResolver().openInputStream(data.getData())));
    hasil("import\n"+nama.replace('\n',' '));
   }else if(kode==4){
    klip.getParentFile().mkdirs();
    java.io.InputStream in=getContentResolver().openInputStream(data.getData());java.io.OutputStream o=new java.io.FileOutputStream(klip);
    try{byte[] buf=new byte[65536];int n;while((n=in.read(buf))>0)o.write(buf,0,n);}finally{in.close();o.close();}
    hasil("pesan\nAudio ditambahkan");
   }else if(kode==3){
    final android.net.Uri tujuan=data.getData();final android.app.ProgressDialog tunggu=android.app.ProgressDialog.show(this,"Export video","Menyusun MP4 dan audio...",true,false);
    new Thread(){public void run(){
     String pesan="Video tersimpan";
     try{
      File tmp=new File(getFilesDir(),"export.mp4");Video.buat(new File(getFilesDir(),"frames"),new File(getFilesDir(),"audio/"+proyek),tmp);
      java.io.InputStream in=new java.io.FileInputStream(tmp);java.io.OutputStream o=getContentResolver().openOutputStream(tujuan);
      try{byte[] b=new byte[65536];int n;while((n=in.read(b))>0)o.write(b,0,n);}finally{in.close();o.close();tmp.delete();}
     }catch(Exception e){pesan="Gagal: "+String.valueOf(e.getMessage()).replace('\n',' ');}
     final String p=pesan;runOnUiThread(new Runnable(){public void run(){tunggu.dismiss();hasil("pesan\n"+p);}});
    }}.start();
   }else if(kode==2){
    java.io.OutputStream o=getContentResolver().openOutputStream(data.getData());
    try{o.write(baca(new java.io.FileInputStream(new File(getFilesDir(),"export.tmp"))));}finally{o.close();}
    hasil("pesan\nFile tersimpan");
   }
  }catch(Exception e){hasil("pesan\nGagal: "+String.valueOf(e.getMessage()).replace('\n',' '));}
 }
 protected void onDestroy(){super.onDestroy();System.exit(0);}
}
