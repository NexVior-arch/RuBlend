package com.nexsus.mesh3d;
import android.app.Activity; import android.content.Intent; import android.graphics.Color;
import android.net.Uri; import android.widget.Toast; import android.os.Bundle; import android.view.Gravity; import android.view.View;
import android.webkit.*; import android.widget.FrameLayout;

/** Menampilkan layar desain Stitch apa adanya dari assets (offline). */
public class Ui extends Activity {
 WebView web; FrameLayout root; ValueCallback<Uri[]> picker; String pending; boolean exact=false; volatile float ratio=2.2f;
 protected void onCreate(Bundle st){
  super.onCreate(st);
  Core.command("store "+getFilesDir()+"/materials.txt");
  root=new FrameLayout(this);root.setBackgroundColor(Color.parseColor("#111216"));
  web=new WebView(this);web.setBackgroundColor(Color.parseColor("#111216"));
  WebSettings s=web.getSettings();s.setJavaScriptEnabled(true);s.setDomStorageEnabled(true);
  s.setUseWideViewPort(true);s.setLoadWithOverviewMode(true);s.setTextZoom(100);
  web.setWebChromeClient(new WebChromeClient(){
   public boolean onShowFileChooser(WebView v,ValueCallback<Uri[]> cb,FileChooserParams p){
    if(picker!=null)picker.onReceiveValue(null);picker=cb;
    try{startActivityForResult(p.createIntent(),1);}catch(Exception e){picker=null;return false;}
    return true;}});
  web.setWebViewClient(new WebViewClient(){public boolean shouldOverrideUrlLoading(WebView v,String url){return !url.startsWith("file:///android_asset/");}});
  web.addJavascriptInterface(this,"App");
  root.addView(web);setContentView(root);
  final Bundle saved=st;
  root.post(new Runnable(){public void run(){fit();if(saved==null||web.restoreState(saved)==null)web.loadUrl("file:///android_asset/home_dashboard.html");}});
 }
 /** exact: rasio 5:4 persis desain (ada bidang kosong di sisi). Jika tidak: penuh selayar. */
 void fit(){
  int w=root.getWidth(),h=root.getHeight();
  int vw=exact?Math.min(w,h*5/4):w;if(h>0)ratio=(float)vw/h;
  web.setLayoutParams(new FrameLayout.LayoutParams(vw,h,Gravity.CENTER));
 }
 @JavascriptInterface public String core(String cmd){return Core.command(cmd);}
 @JavascriptInterface public void exportFile(final String name,String data){pending=data;runOnUiThread(new Runnable(){public void run(){
  Intent i=new Intent(Intent.ACTION_CREATE_DOCUMENT);i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("application/octet-stream");i.putExtra(Intent.EXTRA_TITLE,name);
  startActivityForResult(i,2);}});}
 protected void onActivityResult(int q,int r,Intent d){
  if(q==1&&picker!=null){picker.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(r,d));picker=null;}
  if(q==2&&r==RESULT_OK&&d!=null&&pending!=null){
   try{java.io.OutputStream o=getContentResolver().openOutputStream(d.getData());try{o.write(pending.getBytes("UTF-8"));}finally{o.close();}
    Toast.makeText(this,"Tersimpan",Toast.LENGTH_SHORT).show();}
   catch(Exception e){Toast.makeText(this,"Gagal menyimpan",Toast.LENGTH_SHORT).show();}}}
 static Mcp mcp; static Relay relay;
 private String domain(){return getSharedPreferences("mcp",0).getString("domain","mcp.rublend.my.id");}
 private String token(){server();return getSharedPreferences("mcp",0).getString("token","");}
 @JavascriptInterface public void mcpDomain(String d){getSharedPreferences("mcp",0).edit().putString("domain",d.trim().replaceFirst("^https?://","").replaceFirst("/.*$","")).apply();}
 @JavascriptInterface public void exportObj(String name,String data){exportFile(name,Render.obj(data));}
 @JavascriptInterface public String mcpToken(){return token();}
 private Mcp server(){
  if(mcp==null){android.content.SharedPreferences p=getSharedPreferences("mcp",0);String t=p.getString("token",null);
   if(t==null){byte[] r=new byte[18];new java.security.SecureRandom().nextBytes(r);t=android.util.Base64.encodeToString(r,11);p.edit().putString("token",t).apply();}
   mcp=new Mcp(new Mcp.Scene(){public String command(String c){return Core.command(c);}},t);}
  return mcp;}
 /* dengan domain: sambung ke relay. Tanpa domain: server lokal. */
 @JavascriptInterface public String mcpToggle(){try{
  if(server().port()>0||(relay!=null&&relay.jalan())){server().stop();if(relay!=null)relay.stop();}
  else if(domain().length()>0){relay=new Relay(server(),"https://"+domain(),token());relay.start();}
  else server().start(8742);
  return "";}catch(Exception e){return "Gagal: "+e.getMessage();}}
 @JavascriptInterface public String mcpInfo(){
  boolean lewatRelay=relay!=null&&relay.jalan(),on=lewatRelay||server().port()>0;
  String url=!on?"":(lewatRelay?"https://"+domain():"http://127.0.0.1:8742")+"/mcp/"+token();
  java.util.List<String> l;synchronized(server().log){l=new java.util.ArrayList<String>(server().log);}
  return Json.write(Mcp.map("on",on,"url",url,"domain",domain(),"relay",lewatRelay?relay.status:"","log",l));}
 @JavascriptInterface public void copy(final String text){runOnUiThread(new Runnable(){public void run(){
  ((android.content.ClipboardManager)getSystemService(CLIPBOARD_SERVICE)).setPrimaryClip(android.content.ClipData.newPlainText("mcp",text));
  Toast.makeText(Ui.this,"Disalin",Toast.LENGTH_SHORT).show();}});}
 @JavascriptInterface public float ratio(){return ratio;}
 public void onWindowFocusChanged(boolean f){super.onWindowFocusChanged(f);
  if(f){getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY|View.SYSTEM_UI_FLAG_FULLSCREEN|View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
   root.post(new Runnable(){public void run(){float old=ratio;fit();if(Math.abs(old-ratio)>.05f&&web.getUrl()!=null)web.reload();}});}}
 @JavascriptInterface public void toggleFit(){runOnUiThread(new Runnable(){public void run(){exact=!exact;fit();web.reload();}});}
 @JavascriptInterface public void openEditor(){startActivity(new Intent(this,Main.class));}
 protected void onSaveInstanceState(Bundle b){super.onSaveInstanceState(b);web.saveState(b);}
 public void onBackPressed(){if(web.canGoBack())web.goBack();else super.onBackPressed();}
}
