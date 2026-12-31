package com.nexsus.mesh3d;
import android.app.Activity;
import android.os.Bundle;
import android.webkit.JavascriptInterface;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.File;
/** Sekali jalan, tanpa tampilan: pindahkan project versi lama ke file yang dibaca dashboard. */
public class Pindah extends Activity{
 private WebView web;
 private int jumlah,gagal;
 protected void onCreate(Bundle st){
  super.onCreate(st);
  /* scene editor native lama disimpan di preferensi activity "Main" */
  String scene=getSharedPreferences("Main",0).getString("scene","");
  if(scene.indexOf('\n')>0&&scene.trim().split("\n").length>1)simpan("editor-lama","Scene editor lama",scene);
  web=new WebView(this);
  web.getSettings().setJavaScriptEnabled(true);web.getSettings().setDomStorageEnabled(true);
  web.addJavascriptInterface(this,"App");
  web.setWebViewClient(new WebViewClient(){public void onPageFinished(WebView v,String url){
   v.evaluateJavascript("(function(){var d=localStorage,a=JSON.parse(d.getItem('projects')||'[]');a.forEach(function(p){var x=d.getItem('p:'+p.id);if(x)App.simpan(String(p.id),String(p.name),x);});var s=d.getItem('scene');if(s)App.simpan('lama','Project lama',s);App.selesai();})()",null);}});
  web.loadUrl("file:///android_asset/pindah.html");
 }
 /** Tidak menimpa: kalau file sudah ada tapi isinya beda, disimpan sebagai salinan. */
 @JavascriptInterface public synchronized void simpan(String id,String nama,String data){
  File dir=new File(getFilesDir(),"projects");dir.mkdirs();String bersih=id.replaceAll("[^A-Za-z0-9_-]","");
  if(bersih.length()==0)return;
  try{
   File f=new File(dir,bersih+".m3d");
   if(f.exists()){
    if(isi(f).equals(data))return;
    f=new File(dir,bersih+"-lama.m3d");bersih+="-lama";nama+=" (versi editor lama)";
    if(f.exists())return;
   }
   tulis(f,data);tulis(new File(dir,bersih+".name"),nama);jumlah++;
  }catch(java.io.IOException e){gagal++;android.util.Log.w("RuBlend",e);}
 }
 @JavascriptInterface public void selesai(){runOnUiThread(new Runnable(){public void run(){
  /* tanda hanya ditulis kalau semua berhasil; kalau tidak, dicoba lagi saat app dibuka */
  if(gagal==0)try{new File(getFilesDir(),"pindah_selesai").createNewFile();}catch(java.io.IOException e){android.util.Log.w("RuBlend",e);}
  if(jumlah>0||gagal>0)android.widget.Toast.makeText(Pindah.this,jumlah+" project lama dipindahkan"+(gagal>0?", "+gagal+" gagal":""),1).show();
  finish();}});}
 private static String isi(File f)throws java.io.IOException{java.io.RandomAccessFile r=new java.io.RandomAccessFile(f,"r");
  try{byte[] b=new byte[(int)r.length()];r.readFully(b);return new String(b,"UTF-8");}finally{r.close();}}
 private static void tulis(File f,String s)throws java.io.IOException{java.io.FileOutputStream o=new java.io.FileOutputStream(f);try{o.write(s.getBytes("UTF-8"));}finally{o.close();}}
 protected void onDestroy(){if(web!=null)web.destroy();super.onDestroy();}
}
