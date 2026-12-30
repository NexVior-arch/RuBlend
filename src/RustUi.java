package com.nexsus.mesh3d;
import android.app.NativeActivity;
import android.content.Intent;
import android.os.Bundle;
import java.io.File;
/** Layar utama: UI egui (core/src/ui.rs), di proses terpisah. Proses dimatikan saat ditutup supaya pembukaan berikutnya bersih. */
public class RustUi extends NativeActivity{
 protected void onCreate(Bundle st){
  /* tanda "rust_start" dihapus Rust setelah layar pertama. Masih ada = terakhir kali gagal: pakai editor lama. */
  File tanda=new File(getFilesDir(),"rust_start");boolean gagal=tanda.exists();
  try{if(gagal)tanda.delete();else tanda.createNewFile();}catch(java.io.IOException e){android.util.Log.w("RuBlend",e);}
  super.onCreate(st);
  if(gagal){android.widget.Toast.makeText(this,"Tampilan baru gagal dibuka, pakai editor lama.",1).show();bukaLama(false);finish();}
 }
 private Relay relay;
 private android.content.SharedPreferences pref(){return getSharedPreferences("mcp",MODE_MULTI_PROCESS);}
 private String token(){String t=pref().getString("token",null);
  if(t==null){byte[] r=new byte[18];new java.security.SecureRandom().nextBytes(r);t=android.util.Base64.encodeToString(r,11);pref().edit().putString("token",t).commit();}
  return t;}
 private String domain(){return pref().getString("domain","");}
 private boolean lewatRelay(){return relay!=null&&relay.jalan();}

 /** Satu pintu untuk permintaan dari Rust (core/src/ui.rs). Dipanggil dari thread native. */
 public String minta(String apa,final String a,final String b){try{
  if(apa.equals("lama"))bukaLama(a.equals("1"));
  else if(apa.equals("mcp")){
   if(lewatRelay()||Integer.parseInt(Core.data("mcp port"))>0){Core.data("mcp stop");if(relay!=null)relay.stop();}
   else if(domain().length()>0){relay=new Relay("https://"+domain(),token());relay.start();}
   else Core.data("mcp start 8742 "+token());}
  else if(apa.equals("mcpInfo")){
   boolean lewat=lewatRelay(),on=lewat||Integer.parseInt(Core.data("mcp port"))>0;
   String url=!on?"":(lewat?"https://"+domain():"http://127.0.0.1:8742")+"/mcp/"+token();
   return (on?"on":"off")+"\n"+url+"\n"+(lewat?String.valueOf(relay.status).replace('\n',' '):"")+"\n"+Core.data("mcp log");}
  else if(apa.equals("salin"))salin(a);
  else if(apa.equals("token"))salin(token());
  else if(apa.equals("domain"))runOnUiThread(new Runnable(){public void run(){ketik("Domain relay (kosong = lokal)",domain(),new Terima(){public void teks(String t){
     pref().edit().putString("domain",t.trim().replaceFirst("^https?://","").replaceAll("/+$","")).commit();}});}});
  else if(apa.equals("tanya"))runOnUiThread(new Runnable(){public void run(){ketik(a.equals("move")?"Geser X Y Z":a.startsWith("obj:")?"Nama objek":"Nama project",b,new Terima(){public void teks(String t){hasil("nama\n"+a+"\n"+t.replace('\n',' '));}});}});
  else if(apa.equals("import"))runOnUiThread(new Runnable(){public void run(){
   startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),1);}});
  else if(apa.equals("ekspor"))runOnUiThread(new Runnable(){public void run(){
   startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE,a),2);}});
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
 protected void onActivityResult(int kode,int ok,Intent data){
  if(ok!=RESULT_OK||data==null||data.getData()==null)return;
  try{
   if(kode==1){
    String nama="model";android.database.Cursor c=getContentResolver().query(data.getData(),null,null,null,null);
    if(c!=null){try{int i=c.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME);if(i>=0&&c.moveToFirst())nama=c.getString(i);}finally{c.close();}}
    tulis(new File(getFilesDir(),"import.data"),baca(getContentResolver().openInputStream(data.getData())));
    hasil("import\n"+nama.replace('\n',' '));
   }else if(kode==2){
    java.io.OutputStream o=getContentResolver().openOutputStream(data.getData());
    try{o.write(baca(new java.io.FileInputStream(new File(getFilesDir(),"export.tmp"))));}finally{o.close();}
    hasil("pesan\nFile tersimpan");
   }
  }catch(Exception e){hasil("pesan\nGagal: "+String.valueOf(e.getMessage()).replace('\n',' '));}
 }
 /** Dipanggil juga kalau layar Rust gagal dibuka. */
 public void bukaLama(final boolean pindah){runOnUiThread(new Runnable(){public void run(){
  startActivity(new Intent(RustUi.this,Ui.class).putExtra("pindah",pindah));}});}
 protected void onDestroy(){super.onDestroy();System.exit(0);}
}
