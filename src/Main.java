package com.nexsus.mesh3d;
import android.app.*; import android.content.*; import android.graphics.*; import android.graphics.drawable.*;
import android.opengl.*; import android.opengl.Matrix; import android.os.*; import android.view.*; import android.widget.*;
import java.nio.*; import java.util.*; import java.util.concurrent.CopyOnWriteArrayList;
import javax.microedition.khronos.egl.EGLConfig; import javax.microedition.khronos.opengles.GL10;

public class Main extends Activity implements GLSurfaceView.Renderer {
 static class Obj { int type,color=0xffb8b8b8; String name; float rough=.5f,metal; boolean hide; String group="",tex=""; float tile=1,emit,gap=2.5f; int array=1; boolean mirror; float[] v={0,0,0,0,0,0,1,1,1}; TreeMap<Integer,float[]> keys=new TreeMap<Integer,float[]>(); }
 static final String[] TYPES={"Cube","Sphere","Cylinder","Cone","Torus","Plane","Sun","Camera"};
  final List<Obj> objs=new CopyOnWriteArrayList<Obj>(); final ArrayList<String> undo=new ArrayList<String>(), redo=new ArrayList<String>();
 volatile Obj sel; int frame,tool,count; boolean playing; volatile boolean camView;
 float az=-1f,el=.5f,dist=12; float[] target={0,0,0};
 GLSurfaceView gl; LinearLayout outliner,props; Timeline bar; TextView frameText; View[] toolButtons=new View[4];
 final Handler handler=new Handler();

 int dp(int n){return (int)(n*getResources().getDisplayMetrics().density);}

 // Line icons on a 24x24 grid: polylines separated by ';'
 Drawable icon(final String d,final int color){return new Drawable(){
  public void draw(Canvas c){Paint p=new Paint(1);p.setColor(color);p.setStyle(Paint.Style.STROKE);p.setStrokeWidth(dp(2)*.8f);float k=getBounds().width()/24f;
   for(String line:d.split(";")){Path path=new Path();String[] pts=line.split(" ");for(int i=0;i<pts.length;i++){String[] a=pts[i].split(",");float x=getBounds().left+k*Float.parseFloat(a[0]),y=getBounds().top+k*Float.parseFloat(a[1]);if(i==0)path.moveTo(x,y);else path.lineTo(x,y);}c.drawPath(path,p);}}
  public void setAlpha(int a){} public void setColorFilter(ColorFilter f){} public int getOpacity(){return PixelFormat.TRANSLUCENT;}};}


 static final String CUR="6,3 18,13 12,14 9,20 6,3",MOVE="12,3 12,21;3,12 21,12;9,6 12,3 15,6;9,18 12,21 15,18;6,9 3,12 6,15;18,9 21,12 18,15",ROT="19,8 14,4 7,5 4,11 6,18 13,20 19,16;14,9 19,8 20,3",SCALE="4,10 4,20 14,20 14,10 4,10;11,13 20,4;14,4 20,4 20,10",
  CUBE="12,3 20,7 20,17 12,21 4,17 4,7 12,3;4,7 12,11 20,7;12,11 12,21",TRI="4,6 20,6 12,20 4,6",LIGHT="9,16 7,10 9,5 15,5 17,10 15,16 9,16;10,20 14,20",CAM="3,8 15,8 15,18 3,18 3,8;15,12 21,8 21,18 15,14",EYE="2,12 7,7 17,7 22,12 17,17 7,17 2,12;11,12 13,12",
  BALL="12,3 18,6 21,12 18,18 12,21 6,18 3,12 6,6 12,3;8,9 11,7",OUT="4,8 20,8 20,18 4,18 4,8;8,8 8,3 16,3 16,8",PLAY="7,4 19,12 7,20 7,4",PREV="6,4 6,20;19,4 8,12 19,20 19,4",NEXT="18,4 18,20;5,4 16,12 5,20 5,4",KEY="12,4 20,12 12,20 4,12 12,4";
 int tab,end=120,samples=128; View nav; LinearLayout tabs; TextView info;
 TextView title(String t){TextView v=text(t,11,0xffaaaaaa);v.setPadding(dp(8),dp(6),dp(8),dp(4));return v;}
 LinearLayout box(boolean vertical,int color){LinearLayout l=new LinearLayout(this);l.setOrientation(vertical?1:0);l.setBackgroundColor(color);return l;}
 interface Num{void set(float v);}
 GradientDrawable bg(int color){GradientDrawable g=new GradientDrawable();g.setColor(color);g.setCornerRadius(dp(4));return g;}
 TextView text(String t,int size,int color){TextView v=new TextView(this);v.setText(t);v.setTextSize(size);v.setTextColor(color);v.setGravity(Gravity.CENTER_VERTICAL);v.setSingleLine();return v;}
 void click(View v,final Runnable r){if(v.getBackground()==null){android.util.TypedValue t=new android.util.TypedValue();getTheme().resolveAttribute(android.R.attr.selectableItemBackground,t,true);v.setBackgroundResource(t.resourceId);}v.setOnClickListener(new View.OnClickListener(){public void onClick(View x){r.run();}});}
 ImageView ib(String ic,int color,final Runnable r){ImageView v=new ImageView(this);Drawable d=icon(ic,color);v.setImageDrawable(d);v.setScaleType(ImageView.ScaleType.FIT_CENTER);v.setPadding(dp(6),dp(6),dp(6),dp(6));if(r!=null)click(v,r);return v;}
 void menu(View anchor,String names,final Runnable... run){LinearLayout l=box(true,0);l.setBackground(bg(0xf5181818));l.setPadding(dp(4),dp(4),dp(4),dp(4));
  ScrollView sv=new ScrollView(this);sv.addView(l);final PopupWindow w=new PopupWindow(sv,dp(210),-2,true);w.setBackgroundDrawable(new ColorDrawable(0));w.setElevation(dp(8));
  String[] n=names.split("\\|");for(int i=0;i<n.length;i++){final int k=i;TextView t=text(n[i],12,0xffe6e6e6);t.setPadding(dp(12),0,dp(8),0);click(t,new Runnable(){public void run(){w.dismiss();run[k].run();}});l.addView(t,-1,dp(34));}w.showAsDropDown(anchor);}
 void addItem(LinearLayout bar,String name,final String items,final Runnable... run){final TextView v=text(name,12,0xffe0e0e0);v.setPadding(dp(10),0,dp(10),0);click(v,new Runnable(){public void run(){menu(v,items,run);}});bar.addView(v,-2,-1);}
 Runnable adder(final int t){return new Runnable(){public void run(){snapshot();add(t);refresh();}};}
 Runnable view(final float a,final float e){return new Runnable(){public void run(){camView=false;az=a;el=e;nav.invalidate();}};}
 Runnable reset(final int from,final float val){return new Runnable(){public void run(){if(sel==null)return;snapshot();for(int i=from;i<from+3;i++)sel.v[i]=val;refresh();}};}
 void play(){playing=!playing;handler.removeCallbacks(tick);if(playing)handler.post(tick);else refresh();}
 void key(){if(sel!=null){snapshot();sel.keys.put(frame,sel.v.clone());refresh();}}
 void jump(int dir){if(sel==null)return;Integer k=dir<0?sel.keys.lowerKey(frame):sel.keys.higherKey(frame);bar.setProgress(k!=null?k:dir<0?0:end);refresh();}

 protected void onCreate(Bundle st){
  super.onCreate(st);
  final Runnable undoR=new Runnable(){public void run(){history(undo,redo);}},redoR=new Runnable(){public void run(){history(redo,undo);}},dup=new Runnable(){public void run(){duplicate();}},
   del=new Runnable(){public void run(){if(sel!=null){snapshot();objs.remove(sel);sel=null;refresh();}}},
   py=new Runnable(){public void run(){choose(1,"scene.py");}},obj=new Runnable(){public void run(){choose(2,"scene.obj");}},proj=new Runnable(){public void run(){choose(3,"project.m3d");}},
   keyR=new Runnable(){public void run(){key();}},camR=new Runnable(){public void run(){toggleCamera();}};
  LinearLayout root=box(true,0xff161616),top=box(false,0xff1d1d1d),mid=box(false,0xff161616),left=box(true,0xff161616),head=box(false,0xff303030),right=box(true,0xff161616),time=box(false,0xff303030);

  addItem(top,"File","Project baru|Import project…|Export…",
   new Runnable(){public void run(){snapshot();objs.clear();count=0;add(0);add(6);add(7);refresh();}},
   new Runnable(){public void run(){Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT);i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("*/*");startActivityForResult(i,4);}},
   new Runnable(){public void run(){menu(info,"Script Blender (.py)|Mesh OBJ (.obj)|Project (.m3d)",py,obj,proj);}});
  addItem(top,"Edit","Undo|Redo|Duplikat|Hapus",undoR,redoR,dup,del);
  addItem(top,"Render","Export .blend (script Colab)",new Runnable(){public void run(){choose(1,"buat_blend.py");}});
  addItem(top,"Help","Gestur",new Runnable(){public void run(){toast("1 jari: putar view / transform. 2 jari: geser & zoom. Geser angka: ubah nilai. Ketuk angka: ketik.");}});
  top.addView(new View(this),new LinearLayout.LayoutParams(0,1,1));
  top.addView(ib("9,5 4,10 9,15;4,10 16,10 20,14 20,19",0xffe0e0e0,undoR),dp(40),-1);top.addView(ib("15,5 20,10 15,15;20,10 8,10 4,14 4,19",0xffe0e0e0,redoR),dp(40),-1);
  root.addView(top,-1,dp(34));

  addItem(head,"Object Mode ▾","Object Mode",new Runnable(){public void run(){}});
  addItem(head,"View","Kamera|Depan|Kanan|Atas|Fokus objek",camR,view(-1.5708f,0),view(0,0),view(-1.5708f,1.5f),new Runnable(){public void run(){if(sel!=null)for(int i=0;i<3;i++)target[i]=sel.v[i];}});
  addItem(head,"Add","Cube|UV Sphere|Cylinder|Cone|Torus|Plane|Sun light|Camera|Template: Pedang|Template: Karakter",adder(0),adder(1),adder(2),adder(3),adder(4),adder(5),adder(6),adder(7),new Runnable(){public void run(){sword();}},new Runnable(){public void run(){character();}});
  addItem(head,"Object","Insert keyframe|Hapus keyframe|Reset lokasi|Reset rotasi|Reset skala|Duplikat|Hapus|Masukkan ke grup…|Keluarkan dari grup",keyR,
   new Runnable(){public void run(){if(sel!=null){snapshot();sel.keys.remove(frame);refresh();}}},reset(0,0),reset(3,0),reset(6,1),dup,del,new Runnable(){public void run(){groupDialog();}},new Runnable(){public void run(){if(sel!=null){snapshot();sel.group="";groupSel=null;refresh();}}});
  left.addView(head,-1,dp(30));

  FrameLayout stage=new FrameLayout(this);gl=new GLSurfaceView(this);gl.setEGLContextClientVersion(2);gl.setRenderer(this);touch();stage.addView(gl);
  LinearLayout toolCol=box(true,0);String[] ic={CUR,MOVE,ROT,SCALE};
  for(int i=0;i<4;i++){final int t=i;toolButtons[i]=ib(ic[i],0xffeeeeee,new Runnable(){public void run(){setTool(t);}});LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(dp(36),dp(36));q.bottomMargin=dp(2);toolCol.addView(toolButtons[i],q);}
  ImageView addB=ib(CUBE,0xff8fd9b0,null);addB.setBackground(bg(0xee2b2b2b));click(addB,adder(0));toolCol.addView(addB,dp(36),dp(36));
  FrameLayout.LayoutParams f=new FrameLayout.LayoutParams(-2,-2);f.setMargins(dp(6),dp(6),0,0);stage.addView(toolCol,f);
  info=text("",10,0xffffffff);info.setSingleLine(false);f=new FrameLayout.LayoutParams(-2,-2);f.setMargins(dp(50),dp(6),0,0);stage.addView(info,f);
  nav=new View(this){Paint q=new Paint(1);float[][] pt=new float[3][2];
   protected void onDraw(Canvas c){float r=getWidth()/2f,ca=(float)Math.cos(az),sa=(float)Math.sin(az),se=(float)Math.sin(el),ce=(float)Math.cos(el);
    float[][] ax={{-sa,-se*ca},{ca,-se*sa},{0,ce}};int[] col={0xffff3653,0xff8adb00,0xff2c8fff};q.setTextSize(dp(10));q.setTextAlign(Paint.Align.CENTER);q.setStrokeWidth(dp(2));
    for(int i=0;i<3;i++){pt[i][0]=r+ax[i][0]*r*.72f;pt[i][1]=r-ax[i][1]*r*.72f;q.setColor(col[i]);c.drawLine(r,r,pt[i][0],pt[i][1],q);c.drawCircle(pt[i][0],pt[i][1],dp(8),q);q.setColor(0xff000000);c.drawText("XYZ".substring(i,i+1),pt[i][0],pt[i][1]+dp(4),q);}}
   float lx,ly;boolean drag;
   public boolean onTouchEvent(MotionEvent e){if(e.getAction()==0){lx=e.getX();ly=e.getY();drag=false;return true;}
    if(e.getAction()==2){float dx=e.getX()-lx,dy=e.getY()-ly;if(drag||Math.hypot(dx,dy)>dp(6)){drag=true;camView=false;az-=dx*.012f;el=Math.max(-1.5f,Math.min(1.5f,el+dy*.012f));lx=e.getX();ly=e.getY();invalidate();}return true;}
    if(e.getAction()!=1||drag)return true;int best=0;double d=1e9;for(int i=0;i<3;i++){double h=Math.hypot(e.getX()-pt[i][0],e.getY()-pt[i][1]);if(h<d){d=h;best=i;}}
    float[][] to={{0,0},{-1.5708f,0},{-1.5708f,1.5f}};view(to[best][0],to[best][1]).run();return true;}};
  f=new FrameLayout.LayoutParams(dp(76),dp(76),Gravity.RIGHT);f.setMargins(0,dp(6),dp(6),0);stage.addView(nav,f);
  ImageView cv=ib(CAM,0xffeeeeee,camR);cv.setBackground(bg(0xaa222222));f=new FrameLayout.LayoutParams(dp(34),dp(34),Gravity.RIGHT);f.setMargins(0,dp(88),dp(8),0);stage.addView(cv,f);
  LinearLayout dirs=box(true,0);String[] dn={"Depan","Blkg","Kiri","Kanan","Atas","Bawah"};float P=1.5708f;Runnable[] dr={view(-P,0),view(P,0),view(2*P,0),view(0,0),view(-P,1.5f),view(-P,-1.5f)};
  for(int i=0;i<6;i+=2){LinearLayout r=box(false,0);for(int j=i;j<i+2;j++){TextView t=text(dn[j],10,-1);t.setGravity(Gravity.CENTER);t.setBackground(bg(0xcc333333));click(t,dr[j]);LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(dp(42),dp(26));q.setMargins(dp(1),dp(1),dp(1),dp(1));r.addView(t,q);}dirs.addView(r);}
  TextView sc=text("Set kamera",10,-1);sc.setGravity(Gravity.CENTER);sc.setBackground(bg(0xee4772b3));click(sc,new Runnable(){public void run(){cameraFromView();}});dirs.addView(sc,dp(88),dp(28));
  f=new FrameLayout.LayoutParams(-2,-2,Gravity.RIGHT);f.setMargins(0,dp(124),dp(6),0);stage.addView(dirs,f);
  left.addView(stage,new LinearLayout.LayoutParams(-1,0,1));

  String[] tc={PREV,PLAY,NEXT,KEY};Runnable[] tr={new Runnable(){public void run(){jump(-1);}},new Runnable(){public void run(){play();}},new Runnable(){public void run(){jump(1);}},keyR};
  for(int i=0;i<4;i++)time.addView(ib(tc[i],i==3?0xffffc43d:0xffe0e0e0,tr[i]),dp(34),-1);
  frameText=text("",11,0xffe0e0e0);time.addView(frameText,dp(70),-1);
  bar=new Timeline();time.addView(bar,new LinearLayout.LayoutParams(0,-1,1));
  left.addView(time,-1,dp(44));
  mid.addView(left,new LinearLayout.LayoutParams(0,-1,1));

  outliner=box(true,0xff282828);ScrollView os=new ScrollView(this);os.setBackgroundColor(0xff282828);os.addView(outliner);right.addView(os,new LinearLayout.LayoutParams(-1,0,2));
  LinearLayout lower=box(false,0xff303030);tabs=box(true,0xff1d1d1d);lower.addView(tabs,dp(32),-1);
  props=box(true,0);props.setPadding(dp(6),dp(4),dp(6),dp(8));ScrollView ps=new ScrollView(this);ps.addView(props);lower.addView(ps,new LinearLayout.LayoutParams(0,-1,1));
  LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(-1,0,3);q.topMargin=dp(3);right.addView(lower,q);
  LinearLayout.LayoutParams w=new LinearLayout.LayoutParams(dp(210),-1);w.leftMargin=dp(3);mid.addView(right,w);
  root.addView(mid,new LinearLayout.LayoutParams(-1,0,1));setContentView(root);
  os.setBackground(bg(0xff282828));lower.setBackground(bg(0xff303030));time.setBackground(bg(0xff303030));head.setBackground(bg(0xff303030));mid.setPadding(dp(3),dp(3),dp(3),dp(3));

  String saved=getPreferences(0).getString("scene",null);
  if(saved!=null)load(saved);else{add(0);add(6);add(7);sel=objs.get(0);}
  bar.setMax(end);setTool(0);seek(0);refresh();
 }
 protected void onPause(){super.onPause();playing=false;handler.removeCallbacks(tick);getPreferences(0).edit().putString("scene",save()).apply();gl.onPause();}
 protected void onResume(){super.onResume();gl.onResume();}
 final Runnable tick=new Runnable(){public void run(){if(!playing)return;bar.setProgress(frame>=end?0:frame+1);handler.postDelayed(this,41);}};

 void seek(int f){frame=f;frameText.setText("Frame "+f);
  for(Obj o:objs){if(o.keys.isEmpty())continue;Map.Entry<Integer,float[]> a=o.keys.floorEntry(f),b=o.keys.ceilingEntry(f);if(a==null)a=b;if(b==null)b=a;
   float t=a.getKey().equals(b.getKey())?0:(f-a.getKey())/(float)(b.getKey()-a.getKey());t=t*t*(3-2*t);
   for(int i=0;i<9;i++)o.v[i]=a.getValue()[i]+(b.getValue()[i]-a.getValue()[i])*t;}}

 void setTool(int t){tool=t;for(int i=0;i<4;i++)toolButtons[i].setBackground(bg(i==t?0xff4772b3:0xee2b2b2b));}
 void addMenu(){new AlertDialog.Builder(this).setTitle("Tambah objek").setItems(TYPES,new DialogInterface.OnClickListener(){public void onClick(DialogInterface d,int i){snapshot();add(i);refresh();}}).show();}
 void add(int type){Obj o=new Obj();o.type=type;o.name=TYPES[type]+" "+(++count);
  if(type==6){o.v[0]=4;o.v[1]=-3;o.v[2]=6;o.color=0xffffd66b;}
  if(type==7){float[] e=eye();for(int i=0;i<3;i++)o.v[i]=e[i];o.v[3]=90-(float)Math.toDegrees(el);o.v[5]=(float)Math.toDegrees(az)+90;o.color=0xff7fa8e0;}
  objs.add(o);sel=o;}
 void duplicate(){if(sel==null)return;snapshot();Obj o=parse(line(sel));o.name=TYPES[o.type]+" "+(++count);o.v[0]+=1;for(float[] k:o.keys.values())k[0]+=1;objs.add(o);sel=o;refresh();}
 void toggleCamera(){for(Obj o:objs)if(o.type==7){camView=!camView;return;}toast("Tambahkan Camera dulu");}
 void toast(String s){Toast.makeText(this,s,Toast.LENGTH_SHORT).show();}

 // Project text format, also used for undo
 String line(Obj o){StringBuilder b=new StringBuilder(o.type+";"+o.name+";"+o.color+";"+o.rough+";"+o.metal+";"+join(o.v)+";");for(Map.Entry<Integer,float[]> k:o.keys.entrySet())b.append(k.getKey()).append(':').append(join(k.getValue())).append('|');return b.append(";"+(o.hide?1:0)+";"+o.group+";"+o.tex+","+o.tile+","+o.emit+","+o.array+","+o.gap+","+(o.mirror?1:0)).toString();}
 String join(float[] v){String s="";for(float f:v)s+=f+",";return s;}
 float[] floats(String s){String[] a=s.split(",");float[] v=new float[9];for(int i=0;i<9;i++)v[i]=Float.parseFloat(a[i]);return v;}
 Obj parse(String l){String[] a=l.split(";",-1);Obj o=new Obj();o.type=Integer.parseInt(a[0]);o.name=a[1];o.color=Integer.parseInt(a[2]);o.rough=Float.parseFloat(a[3]);o.metal=Float.parseFloat(a[4]);o.v=floats(a[5]);
  for(String k:a[6].split("\\|"))if(k.length()>0){String[] p=k.split(":");o.keys.put(Integer.parseInt(p[0]),floats(p[1]));}if(a.length>7)o.hide=a[7].equals("1");if(a.length>8)o.group=a[8];if(a.length>9){String[] x=a[9].split(",",-1);o.tex=x[0];o.tile=Float.parseFloat(x[1]);o.emit=Float.parseFloat(x[2]);o.array=Integer.parseInt(x[3]);o.gap=Float.parseFloat(x[4]);o.mirror=x[5].equals("1");}return o;}
 String save(){String s=count+","+end+","+samples+"\n";for(Obj o:objs)s+=line(o)+"\n";return s;}
 void load(String s){String[] l=s.split("\n");String[] h=l[0].split(",");count=Integer.parseInt(h[0]);if(h.length>2){end=Integer.parseInt(h[1]);samples=Integer.parseInt(h[2]);}objs.clear();sel=null;for(int i=1;i<l.length;i++)objs.add(parse(l[i]));}
 void snapshot(){undo.add(save());if(undo.size()>50)undo.remove(0);redo.clear();}
 void history(ArrayList<String> from,ArrayList<String> to){if(from.isEmpty())return;String n=sel==null?"":sel.name;to.add(save());load(from.remove(from.size()-1));for(Obj o:objs)if(o.name.equals(n))sel=o;bar.setMax(end);refresh();}

 void ask(String name,float now,final Num n){final EditText e=new EditText(this);e.setInputType(2|8192|4096);e.setText(String.format(Locale.US,"%.2f",now));
  new AlertDialog.Builder(this).setTitle(name).setView(e).setPositiveButton("OK",new DialogInterface.OnClickListener(){public void onClick(DialogInterface d,int w){try{n.set(Float.parseFloat(e.getText().toString()));}catch(NumberFormatException x){toast("Angka tidak valid");}}}).show();}
 void row(String name,View v){LinearLayout r=box(false,0);TextView t=text(name,11,0xffcccccc);t.setGravity(Gravity.RIGHT|Gravity.CENTER_VERTICAL);t.setPadding(0,0,dp(6),0);r.addView(t,dp(70),dp(30));r.addView(v,new LinearLayout.LayoutParams(0,dp(28),1));props.addView(r);}
 TextView field(String value){TextView t=text(value,11,0xffffffff);t.setGravity(Gravity.CENTER);t.setBackground(bg(0xff545454));return t;}
 // Blender-style number field: drag to scrub, tap to type
 void drag(final Obj o,final int i,final float sens,String name){final TextView t=field(String.format(Locale.US,"%.2f",o.v[i]));
  t.setOnTouchListener(new View.OnTouchListener(){float x,start;boolean moved;public boolean onTouch(View v,MotionEvent e){int a=e.getActionMasked();
   if(a==0){x=e.getRawX();start=o.v[i];moved=false;v.getParent().requestDisallowInterceptTouchEvent(true);}
   else if(a==2){float d=(e.getRawX()-x)/dp(1);if(!moved&&Math.abs(d)>6){moved=true;snapshot();}if(moved){o.v[i]=start+d*sens;t.setText(String.format(Locale.US,"%.2f",o.v[i]));}}
   else if(a==1&&!moved)ask("Nilai",o.v[i],new Num(){public void set(float n){change(o,i,n);}});
   return true;}});row(name,t);}
 String groupSel; final HashSet<String> closed=new HashSet<String>();
 void groupDialog(){if(sel==null)return;final EditText e=new EditText(this);e.setSingleLine();e.setText(sel.group.length()>0?sel.group:"Karakter");
  new AlertDialog.Builder(this).setTitle("Nama grup untuk "+sel.name).setView(e).setPositiveButton("OK",new DialogInterface.OnClickListener(){public void onClick(DialogInterface d,int w){snapshot();sel.group=e.getText().toString().replaceAll("[;|:'\\\\\\n]","").trim();refresh();}}).show();}
 void objRow(final Obj o,int indent){boolean on=o==sel&&groupSel==null;LinearLayout r=box(false,0);if(on)r.setBackground(bg(0xff334d80));r.setPadding(dp(indent),0,0,0);r.addView(ib(o.type==6?LIGHT:o.type==7?CAM:TRI,0xffe8944a,null),dp(28),dp(30));
  TextView n=text(o.name,12,on?0xffffaa40:0xffdddddd);click(n,new Runnable(){public void run(){sel=o;groupSel=null;refresh();}});r.addView(n,new LinearLayout.LayoutParams(0,dp(30),1));
  r.addView(ib(EYE,o.hide?0xff555555:0xffdddddd,new Runnable(){public void run(){snapshot();o.hide=!o.hide;refresh();}}),dp(32),dp(30));outliner.addView(r);}
 Obj part(int type,String name,String group,float x,float y,float z,float sx,float sy,float sz,int color,float rough,float metal){add(type);Obj o=sel;o.name=name+" "+count;o.group=group;o.v=new float[]{x,y,z,0,0,0,sx,sy,sz};o.color=color;o.rough=rough;o.metal=metal;return o;}
 void sword(){snapshot();String g="Pedang "+(count+1);int steel=0xffc4c9d1,gold=0xfff1c04a;
  part(0,"Bilah",g,0,0,2.6f,.2f,.04f,1.5f,steel,.28f,1);part(3,"Ujung",g,0,0,4.35f,.2f,.04f,.25f,steel,.28f,1);part(0,"Pelindung",g,0,0,1,.65f,.12f,.1f,gold,.3f,1);
  part(2,"Gagang",g,0,0,.47f,.1f,.1f,.45f,0xff5a2d16,.7f,0);part(1,"Pommel",g,0,0,-.1f,.17f,.17f,.17f,gold,.3f,1);refresh();}
 void character(){snapshot();String g="Karakter "+(count+1);int skin=0xffe8b48a,shirt=0xff2980b9,pants=0xff303a4a;
  part(1,"Kepala",g,0,0,3.35f,.5f,.5f,.5f,skin,.6f,0);part(0,"Badan",g,0,0,2.1f,.5f,.3f,.7f,shirt,.8f,0);
  for(int i=-1;i<2;i+=2){part(2,"Lengan",g,i*.75f,0,2.1f,.15f,.15f,.7f,skin,.6f,0);part(2,"Kaki",g,i*.27f,0,.7f,.2f,.2f,.7f,pants,.8f,0);}refresh();}
 void paintEditor(final Obj o){
  Bitmap src=o.tex.length()>0?bitmap(o.tex):null;final Bitmap bmp=Bitmap.createBitmap(512,512,Bitmap.Config.ARGB_8888);final Canvas cv=new Canvas(bmp);cv.drawColor(o.color);
  if(src!=null)cv.drawBitmap(src,null,new Rect(0,0,512,512),null);
  final ArrayList<Bitmap> back=new ArrayList<Bitmap>();final Paint pen=new Paint(1);pen.setColor(0xffc0392b);pen.setStrokeCap(Paint.Cap.ROUND);pen.setStrokeWidth(24);
  final View pad=new View(this){float x,y;
   protected void onDraw(Canvas c){int z=Math.min(getWidth(),getHeight());c.drawBitmap(bmp,null,new Rect(0,0,z,z),null);}
   public boolean onTouchEvent(MotionEvent e){float k=512f/Math.min(getWidth(),getHeight()),nx=e.getX()*k,ny=e.getY()*k;
    if(e.getAction()==0){back.add(bmp.copy(Bitmap.Config.ARGB_8888,true));if(back.size()>10)back.remove(0);x=nx;y=ny;}cv.drawLine(x,y,nx+.1f,ny,pen);x=nx;y=ny;invalidate();return true;}};
  final Dialog d=new Dialog(this,android.R.style.Theme_Material_NoActionBar_Fullscreen);LinearLayout root=box(false,0xff232323),side=box(true,0xff303030);side.setPadding(dp(8),dp(8),dp(8),dp(8));
  side.addView(title("Editor Texture · "+o.name));int[] cols={0xff000000,0xffffffff,0xff808080,0xffc0392b,0xffe67e22,0xfff1c40f,0xff27ae60,0xff2980b9,0xff8e44ad,0xff8d5a3b,0xffe8b48a,0xffc4c9d1};
  for(int i=0;i<12;i+=4){LinearLayout r=box(false,0);for(int j=i;j<i+4;j++){final int c=cols[j];View v=new View(this);v.setBackground(bg(c));click(v,new Runnable(){public void run(){pen.setColor(c);}});LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(0,dp(32),1);q.setMargins(dp(2),dp(2),dp(2),dp(2));r.addView(v,q);}side.addView(r);}
  String[] names={"Kuas kecil","Kuas sedang","Kuas besar","Isi penuh","Undo","Batal","Simpan ke objek"};
  Runnable[] run={new Runnable(){public void run(){pen.setStrokeWidth(8);}},new Runnable(){public void run(){pen.setStrokeWidth(24);}},new Runnable(){public void run(){pen.setStrokeWidth(64);}},
   new Runnable(){public void run(){back.add(bmp.copy(Bitmap.Config.ARGB_8888,true));cv.drawColor(pen.getColor());pad.invalidate();}},
   new Runnable(){public void run(){if(back.isEmpty())return;cv.drawBitmap(back.remove(back.size()-1),0,0,null);pad.invalidate();}},
   new Runnable(){public void run(){d.dismiss();}},
   new Runnable(){public void run(){try{String id="img"+System.currentTimeMillis();java.io.FileOutputStream f=openFileOutput(id+".png",0);bmp.compress(Bitmap.CompressFormat.PNG,100,f);f.close();snapshot();o.tex=id;o.color=-1;d.dismiss();refresh();}catch(java.io.IOException x){toast("Gagal menyimpan texture");}}}};
  for(int i=0;i<names.length;i++){TextView t=field(names[i]);if(i==6)t.setBackground(bg(0xff4772b3));click(t,run[i]);LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(-1,dp(32));q.topMargin=dp(4);side.addView(t,q);}
  ScrollView sv=new ScrollView(this);sv.addView(side);root.addView(sv,dp(230),-1);LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(0,-1,1);q.setMargins(dp(12),dp(12),dp(12),dp(12));root.addView(pad,q);d.setContentView(root);d.show();}
 // Arahkan objek Camera ke pandangan viewport sekarang
 void cameraFromView(){snapshot();Obj keep=sel,c=null;for(Obj o:objs)if(o.type==7&&(c==null||o==keep))c=o;if(c==null){add(7);c=sel;}float[] e=eye();for(int i=0;i<3;i++)c.v[i]=e[i];c.v[3]=90-(float)Math.toDegrees(el);c.v[4]=0;c.v[5]=(float)Math.toDegrees(az)+90;sel=keep;refresh();toast("Kamera diarahkan ke tampilan ini");}
 void refresh(){
  if(bar!=null)bar.invalidate();
  boolean hasCam=false;for(Obj o:objs)if(o.type==7)hasCam=true;if(!hasCam)camView=false;
  nav.invalidate();info.setText("User Perspective\nCollection | "+(sel==null?"-":sel.name));
  outliner.removeAllViews();outliner.addView(title("Scene Collection"));
  LinkedHashSet<String> groups=new LinkedHashSet<String>();for(Obj o:objs)if(o.group.length()>0)groups.add(o.group);else objRow(o,0);
  for(final String g:groups){LinearLayout r=box(false,0);if(g.equals(groupSel))r.setBackground(bg(0xff334d80));final boolean shut=closed.contains(g);
   TextView a=text(shut?"  ▸":"  ▾",14,0xffcccccc);click(a,new Runnable(){public void run(){if(shut)closed.remove(g);else closed.add(g);refresh();}});r.addView(a,dp(28),dp(30));
   TextView n=text(g,12,0xffffffff);n.setTypeface(null,Typeface.BOLD);click(n,new Runnable(){public void run(){groupSel=g;for(Obj o:objs)if(o.group.equals(g)){sel=o;break;}setTool(1);refresh();}});r.addView(n,new LinearLayout.LayoutParams(0,dp(30),1));
   r.addView(ib(EYE,0xffdddddd,new Runnable(){public void run(){snapshot();boolean any=false;for(Obj o:objs)if(o.group.equals(g)&&!o.hide)any=true;for(Obj o:objs)if(o.group.equals(g))o.hide=any;refresh();}}),dp(32),dp(30));outliner.addView(r);
   if(!shut)for(Obj o:objs)if(o.group.equals(g))objRow(o,16);}
  tabs.removeAllViews();String[] ic={CUBE,BALL,OUT};for(int i=0;i<3;i++){final int t=i;ImageView v=ib(ic[i],i==1?0xffe0707a:0xffe8944a,new Runnable(){public void run(){tab=t;refresh();}});if(tab==i)v.setBackgroundColor(0xff303030);tabs.addView(v,-1,dp(34));}
  props.removeAllViews();final Obj o=sel;
  if(tab==2){props.addView(title("Scene (untuk file .blend)"));
   TextView a=field(""+samples),b=field(""+end);
   click(a,new Runnable(){public void run(){ask("Samples",samples,new Num(){public void set(float n){samples=Math.max(1,(int)n);refresh();}});}});
   click(b,new Runnable(){public void run(){ask("End frame",end,new Num(){public void set(float n){end=Math.max(1,(int)n);bar.setMax(end);refresh();}});}});
   row("End frame",b);return;}
  if(o==null){props.addView(title("Tidak ada objek terpilih"));return;}
  props.addView(title(o.name+"  ·  "+o.keys.size()+" keyframe"));
  if(tab==0){String[] g={"Location ","Rotation ","Scale "};float[] sens={.02f,.5f,.01f};
   for(int i=0;i<9;i++){drag(o,i,sens[i/3],(i%3==0?g[i/3]:"")+"XYZ".charAt(i%3));if(i%3==2)props.addView(new View(this),-1,dp(6));}
   if(o.type<6&&section("Modifier")){slide("Array jumlah",1,10,o.array,true,new Num(){public void set(float v){o.array=(int)v;}});slide("Array jarak X",.5f,6,o.gap,false,new Num(){public void set(float v){o.gap=v;}});
    TextView t=field("Mirror X: "+(o.mirror?"aktif":"mati"));if(o.mirror)t.setBackground(bg(0xff4772b3));click(t,new Runnable(){public void run(){snapshot();o.mirror=!o.mirror;refresh();}});props.addView(t,-1,dp(30));}return;}
  if(o.type>=6){props.addView(title("Objek ini tanpa material"));return;}
  if(section("Image Texture")){LinearLayout a=box(false,0),b=box(false,0);texButton(a,"","Tanpa",o);texButton(a,"checker","Kotak",o);texButton(b,"brick","Bata",o);texButton(b,"wood","Kayu",o);props.addView(a);b.setPadding(0,dp(2),0,dp(2));props.addView(b);
   TextView im=field("+ Impor gambar dari HP");click(im,new Runnable(){public void run(){Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT);i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("image/*");startActivityForResult(i,5);}});props.addView(im,-1,dp(32));
   TextView ed=field("✎ Buka Editor Texture");ed.setBackground(bg(0xff4772b3));click(ed,new Runnable(){public void run(){paintEditor(o);}});LinearLayout.LayoutParams eq=new LinearLayout.LayoutParams(-1,dp(32));eq.topMargin=dp(3);props.addView(ed,eq);
   if(o.tex.length()>0)slide("Tiling",.25f,6,o.tile,false,new Num(){public void set(float v){o.tile=v;}});}
  if(section("Surface")){int[] colors={0xffb8b8b8,0xfff2f2f2,0xff303030,0xffc0392b,0xffe67e22,0xfff1c40f,0xff27ae60,0xff2980b9,0xff8e44ad,0xff8d5a3b};
  for(int i=0;i<10;i+=5){LinearLayout r=box(false,0);for(int j=i;j<i+5;j++){final int c=colors[j];View v=new View(this);v.setBackground(bg(c));click(v,new Runnable(){public void run(){snapshot();o.color=c;}});
    LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(0,dp(26),1);q.setMargins(dp(2),dp(2),dp(2),dp(2));r.addView(v,q);}props.addView(r);}
  slide("Roughness",0,1,o.rough,false,new Num(){public void set(float v){o.rough=v;}});slide("Metallic",0,1,o.metal,false,new Num(){public void set(float v){o.metal=v;}});slide("Emission",0,5,o.emit,false,new Num(){public void set(float v){o.emit=v;}});}
  props.addView(title("Preset material"));final String[] pn={"Besi","Emas","Kayu","Plastik","Karet"};final int[] pc={0xffc4c9d1,0xfff1c04a,0xff8d5a3b,0xffd63b30,0xff252525};final float[][] pv={{.28f,1},{.3f,1},{.75f,0},{.25f,0},{.95f,0}};
  for(int i=0;i<5;i++){final int k=i;TextView t=field(pn[i]);click(t,new Runnable(){public void run(){snapshot();o.color=pc[k];o.rough=pv[k][0];o.metal=pv[k][1];refresh();}});LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(-1,dp(30));q.bottomMargin=dp(3);props.addView(t,q);}
 }
 // Slider bergaya Blender: isi biru, geser untuk mengubah
 void slide(final String name,final float min,final float max,final float now,final boolean whole,final Num n){
  View v=new View(this){float val=now;Paint q=new Paint(1);
   protected void onDraw(Canvas c){float w=getWidth(),h=getHeight(),r=dp(5);q.setColor(0xff545454);c.drawRoundRect(0,0,w,h,r,r,q);q.setColor(0xff4772b3);c.save();c.clipRect(0,0,w*(val-min)/(max-min),h);c.drawRoundRect(0,0,w,h,r,r,q);c.restore();
    q.setColor(-1);q.setTextSize(dp(11));c.drawText(name,dp(8),h/2+dp(4),q);String t=whole?""+(int)val:String.format(Locale.US,"%.2f",val);c.drawText(t,w-dp(8)-q.measureText(t),h/2+dp(4),q);}
   public boolean onTouchEvent(MotionEvent e){if(e.getAction()==0){getParent().requestDisallowInterceptTouchEvent(true);snapshot();}
    val=min+(max-min)*Math.max(0,Math.min(1,e.getX()/getWidth()));if(whole)val=Math.round(val);n.set(val);invalidate();return true;}};
  LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(-1,dp(30));q.bottomMargin=dp(3);props.addView(v,q);}
 boolean section(final String name){final boolean shut=closed.contains("§"+name);TextView t=text((shut?"▸  ":"▾  ")+name,12,0xffeeeeee);t.setBackground(bg(0xff3d3d3d));t.setPadding(dp(8),0,0,0);
  click(t,new Runnable(){public void run(){if(shut)closed.remove("§"+name);else closed.add("§"+name);refresh();}});LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(-1,dp(30));q.topMargin=dp(5);q.bottomMargin=dp(4);props.addView(t,q);return !shut;}
 // Timeline dengan penggaris frame dan penanda keyframe
 class Timeline extends View{int max=120;Paint q=new Paint(1);Timeline(){super(Main.this);}
  void setMax(int m){max=m;invalidate();} void setProgress(int f){seek(f);invalidate();}
  protected void onDraw(Canvas c){float w=getWidth()-dp(16),h=getHeight(),x0=dp(8);q.setTextSize(dp(9));int step=max>200?50:max>60?10:5;
   for(int f=0;f<=max;f+=step){float x=x0+w*f/max;q.setColor(0xff555555);c.drawRect(x,dp(14),x+1,h,q);q.setColor(0xff999999);c.drawText(""+f,x-dp(4),dp(11),q);}
   if(sel!=null)for(int f:sel.keys.keySet()){float x=x0+w*f/max,y=h*.68f;q.setColor(0xffffc43d);c.save();c.rotate(45,x,y);c.drawRect(x-dp(4),y-dp(4),x+dp(4),y+dp(4),q);c.restore();}
   float x=x0+w*frame/max;q.setColor(0xff4a90e2);c.drawRect(x-1,dp(12),x+2,h,q);c.drawRoundRect(x-dp(13),0,x+dp(13),dp(14),dp(4),dp(4),q);q.setColor(-1);String t=""+frame;c.drawText(t,x-q.measureText(t)/2,dp(11),q);}
  public boolean onTouchEvent(MotionEvent e){setProgress(Math.max(0,Math.min(max,Math.round((e.getX()-dp(8))/(getWidth()-dp(16))*max))));if(e.getAction()==1)refresh();return true;}}
 // Texture: bawaan dibuat di app, impor disimpan di folder app
 final HashMap<String,Integer> glTex=new HashMap<String,Integer>();
 Bitmap bitmap(String id){if(id.startsWith("img"))return BitmapFactory.decodeFile(getFilesDir()+"/"+id+".png");int[] px=new int[65536];Random r=new Random(1);
  for(int y=0;y<256;y++)for(int x=0;x<256;x++){int c;if(id.equals("checker"))c=((x/32+y/32)&1)==0?0xffe0e0e0:0xff505050;
    else if(id.equals("brick"))c=y%32<3||(x+(y/32%2)*32)%64<3?0xffc9c2b8:0xffa5482f+r.nextInt(14)*0x010101;
    else{double g=Math.sin(x*.12+Math.sin(y*.03)*3+r.nextDouble()*.4);c=Color.rgb((int)(140+30*g),(int)(92+22*g),(int)(52+14*g));}px[y*256+x]=c;}
  return Bitmap.createBitmap(px,256,256,Bitmap.Config.ARGB_8888);}
 String png(String id){java.io.ByteArrayOutputStream b=new java.io.ByteArrayOutputStream();Bitmap m=bitmap(id);if(m!=null)m.compress(Bitmap.CompressFormat.PNG,100,b);return android.util.Base64.encodeToString(b.toByteArray(),2);}
 int texture(String id){Integer t=glTex.get(id);if(t!=null)return t;Bitmap b=bitmap(id);if(b==null)return 0;int[] n=new int[1];GLES20.glGenTextures(1,n,0);GLES20.glBindTexture(GLES20.GL_TEXTURE_2D,n[0]);
  GLUtils.texImage2D(GLES20.GL_TEXTURE_2D,0,b,0);GLES20.glGenerateMipmap(GLES20.GL_TEXTURE_2D);GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D,GLES20.GL_TEXTURE_MIN_FILTER,GLES20.GL_LINEAR_MIPMAP_LINEAR);glTex.put(id,n[0]);return n[0];}
 void texButton(LinearLayout r,final String id,final String label,final Obj o){TextView t=field(label);if(o.tex.equals(id))t.setBackground(bg(0xff4772b3));
  click(t,new Runnable(){public void run(){snapshot();o.tex=id;if(id.length()>0)o.color=-1;refresh();}});LinearLayout.LayoutParams q=new LinearLayout.LayoutParams(0,dp(30),1);q.rightMargin=dp(2);r.addView(t,q);}
 void change(Obj o,int i,float value){snapshot();o.v[i]=value;refresh();}
 void touch(){gl.setOnTouchListener(new View.OnTouchListener(){float x,y,sx,sy,span;boolean moved,edited;
  public boolean onTouch(View view,MotionEvent e){int a=e.getActionMasked();float nx=e.getX(),ny=e.getY();
   if(e.getPointerCount()>1){float x2=e.getX(1),y2=e.getY(1),s=(float)Math.hypot(x2-nx,y2-ny),mx=(nx+x2)/2,my=(ny+y2)/2;
    if(a==MotionEvent.ACTION_MOVE&&span>0){dist=Math.max(2,Math.min(60,dist*span/Math.max(s,1)));pan(target,0,x-mx,y-my);}
    span=Math.max(s,1);x=mx;y=my;moved=true;return true;}
   if(a==MotionEvent.ACTION_DOWN){x=sx=nx;y=sy=ny;span=0;moved=edited=false;}
   else if(a==MotionEvent.ACTION_MOVE){if(span>0)return true;float dx=nx-x,dy=ny-y;x=nx;y=ny;if(Math.hypot(nx-sx,ny-sy)>dp(8))moved=true;if(!moved)return true;
    Obj o=sel;if(tool==0||o==null){{camView=false;az-=dx*.008f;nav.invalidate();el=Math.max(-1.5f,Math.min(1.5f,el+dy*.008f));}}
    else{if(!edited){snapshot();edited=true;}
     if(tool==1){float[] m={0,0,0};pan(m,0,dx,dy);for(Obj q:objs)if(q==o||groupSel!=null&&q.group.equals(groupSel)){for(int i=0;i<3;i++){q.v[i]+=m[i];for(float[] k:q.keys.values())if(groupSel!=null)k[i]+=m[i];}}}else if(tool==2){o.v[5]+=dx*.4f;o.v[3]+=dy*.4f;}else for(int i=6;i<9;i++)o.v[i]=Math.max(.05f,o.v[i]*(1+dx*.005f));}}
   else if(a==MotionEvent.ACTION_UP){if(!moved)pick(nx,ny);refresh();}
   return true;}});}
 void pan(float[] p,int at,float dx,float dy){float k=dist*.0015f*(dp(1)>0?2f/dp(1):1);float ca=(float)Math.cos(az),sa=(float)Math.sin(az),ce=(float)Math.cos(el),se=(float)Math.sin(el);
  p[at]+=(-sa*dx+se*ca*dy)*k;p[at+1]+=(ca*dx+se*sa*dy)*k;p[at+2]+=-ce*dy*k;}
 void pick(float x,float y){Obj best=null;float near=dp(70);float[] r=new float[4];for(Obj o:objs){if(o.hide)continue;float[] p={o.v[0],o.v[1],o.v[2],1};Matrix.multiplyMV(r,0,viewProj,0,p,0);if(r[3]<=0)continue;
   float d=(float)Math.hypot((r[0]/r[3]+1)/2*gl.getWidth()-x,(1-r[1]/r[3])/2*gl.getHeight()-y);if(d<near){near=d;best=o;}}sel=best;groupSel=null;}

 float[] eye(){return new float[]{target[0]+dist*(float)(Math.cos(el)*Math.cos(az)),target[1]+dist*(float)(Math.cos(el)*Math.sin(az)),target[2]+dist*(float)Math.sin(el)};}

 // ---------- Export: Blender Python script for Colab ----------
 void choose(int code,String name){Intent i=new Intent(Intent.ACTION_CREATE_DOCUMENT);i.addCategory(Intent.CATEGORY_OPENABLE);i.setType("application/octet-stream");i.putExtra(Intent.EXTRA_TITLE,name);startActivityForResult(i,code);}
 protected void onActivityResult(int q,int r,Intent d){if(r!=RESULT_OK||d==null)return;
  try{if(q==5){Bitmap b=BitmapFactory.decodeStream(getContentResolver().openInputStream(d.getData()));if(sel==null||b==null)return;String id="img"+System.currentTimeMillis();java.io.FileOutputStream f=openFileOutput(id+".png",0);Bitmap.createScaledBitmap(b,512,512,true).compress(Bitmap.CompressFormat.PNG,100,f);f.close();snapshot();sel.tex=id;sel.color=-1;tab=1;refresh();return;}
   if(q==4){String data=readProject(getContentResolver().openInputStream(d.getData()));String old=save();
     try{load(data);}catch(RuntimeException x){load(old);throw x;}undo.add(old);bar.setMax(end);refresh();return;}
   java.io.OutputStream out=getContentResolver().openOutputStream(d.getData(),"wt");out.write((q==1?script():q==2?obj():save()).getBytes("UTF-8"));out.close();toast("Tersimpan");}
  catch(java.io.IOException e){toast("Gagal: "+e.getMessage());}
  catch(OutOfMemoryError e){toast("Gagal: file terlalu besar untuk memori HP");}
  catch(Exception e){toast("Gagal: file tidak bisa dibaca atau ditulis");}}

 // Baca dan periksa seluruh file sebelum scene diganti, supaya file asing tidak membuat aplikasi tertutup.
 String readProject(java.io.InputStream in)throws java.io.IOException{
  try{
   java.io.ByteArrayOutputStream b=new java.io.ByteArrayOutputStream();byte[] buf=new byte[8192];int n;
   while((n=in.read(buf))>0){b.write(buf,0,n);if(b.size()>4000000)throw new java.io.IOException("file terlalu besar, bukan project .m3d");}
   byte[] a=b.toByteArray();
   boolean blend=a.length>6&&(new String(a,0,7,"ISO-8859-1").equals("BLENDER")||(a[0]==(byte)0x1f&&a[1]==(byte)0x8b)||(a[0]==(byte)0x28&&a[1]==(byte)0xb5&&a[2]==(byte)0x2f&&a[3]==(byte)0xfd));
   if(blend)throw new java.io.IOException("file .blend belum didukung, pilih file .m3d");
   String s=new String(a,"UTF-8").replace("\r","");String[] l=s.split("\n");
   if(l.length==0||!l[0].matches("\\d+(,\\d+){0,2}"))throw new java.io.IOException("ini bukan project .m3d");
   for(int i=1;i<l.length;i++){
    Obj o;try{o=parse(l[i]);}catch(RuntimeException x){throw new java.io.IOException("baris "+(i+1)+" rusak");}
    if(o.type<0||o.type>=TYPES.length)throw new java.io.IOException("tipe objek tidak dikenal di baris "+(i+1));
   }
   return s;
  }finally{in.close();}
 }
 String obj(){StringBuilder s=new StringBuilder();int n=1;float[] m=new float[16],r=new float[4];
  for(Obj o:objs){if(o.type>=6||o.hide)continue;s.append("o "+o.name.replace(' ','_')+"\n");model(m,o.v,0);List<Float> l=shape(o.type);
   for(int i=0;i<l.size();i+=6){Matrix.multiplyMV(r,0,m,0,new float[]{l.get(i),l.get(i+1),l.get(i+2),1},0);s.append("v "+r[0]+" "+r[2]+" "+(-r[1])+"\n");}
   for(int i=0;i<l.size()/6;i+=3,n+=3)s.append("f "+n+" "+(n+1)+" "+(n+2)+"\n");}return s.toString();}
 String vec(float[] v,int at,boolean rad){float k=rad?(float)(Math.PI/180):1;return "("+v[at]*k+","+v[at+1]*k+","+v[at+2]*k+")";}
 String transform(float[] v){return "o.location="+vec(v,0,false)+"; o.rotation_euler="+vec(v,3,true)+"; o.scale="+vec(v,6,false)+"\n";}
 List<float[]> variants(Obj o){List<float[]> l=new ArrayList<float[]>();for(int i=0;i<(o.type<6?o.array:1);i++){float[] v=o.v.clone();v[0]+=i*o.gap;l.add(v);if(o.mirror&&o.type<6){float[] w=v.clone();w[0]=-w[0];w[4]=-w[4];w[5]=-w[5];l.add(w);}}return l;}
 String script(){
  String[] ops={"mesh.primitive_cube_add()","mesh.primitive_uv_sphere_add(segments=48,ring_count=24)","mesh.primitive_cylinder_add(vertices=48)","mesh.primitive_cone_add(vertices=48)","mesh.primitive_torus_add()","mesh.primitive_plane_add()","object.light_add(type='SUN')","object.camera_add()"};
  StringBuilder s=new StringBuilder("# Jalankan: blender -b --python scene.py\nimport bpy, math\nfrom mathutils import Vector\nbpy.ops.wm.read_factory_settings(use_empty=True)\nsc=bpy.context.scene\nsc.frame_start=0; sc.frame_end="+end+"\nw=bpy.data.worlds.new('World'); sc.world=w; w.color=(0.05,0.05,0.05)\n");
  boolean cam=false,anim=false;
  for(Obj o:objs){s.append("\nbpy.ops."+ops[o.type]+"\no=bpy.context.object; o.name='"+o.name+"'\n"+transform(o.v));
   if(o.type<6){float[] c={(float)Math.pow(Color.red(o.color)/255.0,2.2),(float)Math.pow(Color.green(o.color)/255.0,2.2),(float)Math.pow(Color.blue(o.color)/255.0,2.2)};
    s.append("m=bpy.data.materials.new(o.name); m.use_nodes=True\nb=next(n for n in m.node_tree.nodes if n.type=='BSDF_PRINCIPLED')\nb.inputs['Base Color'].default_value=("+c[0]+","+c[1]+","+c[2]+",1)\nb.inputs['Roughness'].default_value="+o.rough+"\nb.inputs['Metallic'].default_value="+o.metal+"\no.data.materials.append(m)\n");
    if(o.type>0&&o.type<5)s.append("for p in o.data.polygons: p.use_smooth = len(p.vertices)<5\n");}
   if(o.hide)s.append("o.hide_render=True\n");
   if(o.type<6){if(o.tex.length()>0)s.append("import base64\nfp='/tmp/"+o.tex+".png'; open(fp,'wb').write(base64.b64decode('"+png(o.tex)+"'))\nnt=m.node_tree; t=nt.nodes.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(fp); t.image.pack(); t.projection='BOX'\ntc=nt.nodes.new('ShaderNodeTexCoord'); mp=nt.nodes.new('ShaderNodeMapping')\nmp.inputs['Scale'].default_value=("+o.tile*.5f+",)*3; mp.inputs['Location'].default_value=(.5,.5,.5)\nnt.links.new(tc.outputs['Object'],mp.inputs['Vector']); nt.links.new(mp.outputs['Vector'],t.inputs['Vector']); nt.links.new(t.outputs['Color'],b.inputs['Base Color'])\n");
    if(o.emit>0)s.append("e=b.inputs.get('Emission Color') or b.inputs['Emission']\ne.default_value=b.inputs['Base Color'].default_value; b.inputs['Emission Strength'].default_value="+o.emit+"\n");
    int n=0;for(float[] v:variants(o))if(n++>0)s.append("d=o.copy(); sc.collection.objects.link(d); d.animation_data_clear(); d.location="+vec(v,0,false)+"; d.rotation_euler="+vec(v,3,true)+"\n");}
   if(o.group.length()>0)s.append("g=bpy.data.collections.get('"+o.group+"')\nif not g:\n    g=bpy.data.collections.new('"+o.group+"'); sc.collection.children.link(g)\nfor c in list(o.users_collection): c.objects.unlink(o)\ng.objects.link(o)\n");
   if(o.type==7){cam=true;s.append("o.data.sensor_fit='VERTICAL'; o.data.angle_y=math.radians(45); sc.camera=o\n");}
   for(Map.Entry<Integer,float[]> k:o.keys.entrySet()){anim=true;s.append(transform(k.getValue()));for(String p:new String[]{"location","rotation_euler","scale"})s.append("o.keyframe_insert('"+p+"', frame="+k.getKey()+")\n");}
   if(o.type==6){s.append("o.data.energy=3\n");if(o.keys.isEmpty())s.append("o.rotation_euler=Vector(o.location).to_track_quat('Z','Y').to_euler()\n");}}
  if(!cam){float[] e=eye();s.append("\nbpy.ops.object.camera_add(location=("+e[0]+","+e[1]+","+e[2]+"), rotation=("+(Math.PI/2-el)+",0,"+(az+Math.PI/2)+")); sc.camera=bpy.context.object\n");}
  s.append("\nbpy.ops.wm.save_as_mainfile(filepath='/content/scene.blend')\nprint('Tersimpan: /content/scene.blend')\n");
  return s.toString();}

 // ---------- OpenGL ES 2 ----------
 int program,curTex; float curTile=1,curEmit; FloatBuffer axis; FloatBuffer[] mesh=new FloatBuffer[6]; int[] size=new int[6]; FloatBuffer grid; float aspect=1; final float[] viewProj=new float[16];
 static FloatBuffer buffer(List<Float> l){FloatBuffer b=ByteBuffer.allocateDirect(l.size()*4).order(ByteOrder.nativeOrder()).asFloatBuffer();for(float f:l)b.put(f);b.position(0);return b;}
 static void vert(List<Float> l,double... a){for(double d:a)l.add((float)d);}
 // Revolve a profile segment (radius, z, normalR, normalZ) around Z
 static void revolve(List<Float> l,double[] a,double[] b){for(int i=0;i<48;i++){double t=i*Math.PI/24,u=(i+1)*Math.PI/24;double[][] q={a,b,b,a,b,a};double[] ang={t,t,u,t,u,u};
   for(int k=0;k<6;k++){double[] p=q[k];double c=Math.cos(ang[k]),s=Math.sin(ang[k]);vert(l,p[0]*c,p[0]*s,p[1],p[2]*c,p[2]*s,p[3]);}}}
 static void face(List<Float> l,int axis,int sign,double depth){int[][] q={{-1,-1},{1,-1},{1,1},{-1,-1},{1,1},{-1,1}};for(int[] c:q){double[] p=new double[3],n=new double[3];p[axis]=depth;n[axis]=sign;p[(axis+1)%3]=c[0];p[(axis+2)%3]=c[1];vert(l,p[0],p[1],p[2],n[0],n[1],n[2]);}}
 List<Float> shape(int type){List<Float> l=new ArrayList<Float>();
  if(type==0)for(int a=0;a<3;a++){face(l,a,1,1);face(l,a,-1,-1);}
  if(type==5)face(l,2,1,0);
  if(type==1)for(int i=0;i<24;i++){double a=-Math.PI/2+i*Math.PI/24,b=a+Math.PI/24;revolve(l,new double[]{Math.cos(a),Math.sin(a),Math.cos(a),Math.sin(a)},new double[]{Math.cos(b),Math.sin(b),Math.cos(b),Math.sin(b)});}
  if(type==2){revolve(l,new double[]{1,-1,1,0},new double[]{1,1,1,0});revolve(l,new double[]{1,1,0,1},new double[]{0,1,0,1});revolve(l,new double[]{0,-1,0,-1},new double[]{1,-1,0,-1});}
  if(type==3){revolve(l,new double[]{1,-1,.894,.447},new double[]{0,1,.894,.447});revolve(l,new double[]{0,-1,0,-1},new double[]{1,-1,0,-1});}
  if(type==4)for(int i=0;i<24;i++){double a=i*Math.PI/12,b=a+Math.PI/12;revolve(l,new double[]{1+.25*Math.cos(a),.25*Math.sin(a),Math.cos(a),Math.sin(a)},new double[]{1+.25*Math.cos(b),.25*Math.sin(b),Math.cos(b),Math.sin(b)});}
  return l;}
 static int shader(int type,String src){int s=GLES20.glCreateShader(type);GLES20.glShaderSource(s,src);GLES20.glCompileShader(s);return s;}
 public void onSurfaceCreated(GL10 g,EGLConfig c){
  program=GLES20.glCreateProgram();
  glTex.clear();
  GLES20.glAttachShader(program,shader(GLES20.GL_VERTEX_SHADER,"uniform mat4 vp,m,nm;attribute vec3 p,n;varying vec3 N,P,lp,ln;void main(){vec4 w=m*vec4(p,1.);P=w.xyz;lp=p;ln=n;N=(nm*vec4(n,0.)).xyz;gl_Position=vp*w;}"));
  GLES20.glAttachShader(program,shader(GLES20.GL_FRAGMENT_SHADER,"precision mediump float;uniform vec3 col,L,E;uniform float rough,metal,flat_,useTex,tile,emit;uniform sampler2D tx;varying vec3 N,P,lp,ln;void main(){if(flat_>.5){gl_FragColor=vec4(col,1.);return;}vec3 b=col;if(useTex>.5){vec3 w=abs(ln);w/=w.x+w.y+w.z;vec3 t=lp*.5*tile+.5;b*=texture2D(tx,vec2(t.y,1.-t.z)).rgb*w.x+texture2D(tx,vec2(t.x,1.-t.z)).rgb*w.y+texture2D(tx,vec2(t.x,1.-t.y)).rgb*w.z;}vec3 n=normalize(N),v=normalize(E-P);if(dot(n,v)<0.)n=-n;float d=max(dot(n,L),0.);float s=pow(max(dot(n,normalize(L+v)),0.),mix(200.,4.,rough))*(1.-rough*.85);vec3 env=mix(vec3(.12),vec3(.6),reflect(-v,n).z*.5+.5);gl_FragColor=vec4(b*(.22+.8*d)*(1.-metal)+b*env*metal*1.4+mix(vec3(.5),b,metal)*s+b*emit,1.);}"));
  GLES20.glLinkProgram(program);
  for(int i=0;i<6;i++){List<Float> l=shape(i);mesh[i]=buffer(l);size[i]=l.size()/6;}
  List<Float> l=new ArrayList<Float>();for(int i=-10;i<=10;i++)vert(l,i,-10,0,0,0,1,i,10,0,0,0,1,-10,i,0,0,0,1,10,i,0,0,0,1);grid=buffer(l);
  List<Float> ax=new ArrayList<Float>();vert(ax,0,0,0,0,0,1,1.9,0,0,0,0,1);axis=buffer(ax);
  GLES20.glEnable(GLES20.GL_DEPTH_TEST);GLES20.glClearColor(.23f,.23f,.23f,1);}
 public void onSurfaceChanged(GL10 g,int w,int h){GLES20.glViewport(0,0,w,h);aspect=w/(float)h;}
 void model(float[] m,float[] v,float scale){Matrix.setIdentityM(m,0);Matrix.translateM(m,0,v[0],v[1],v[2]);Matrix.rotateM(m,0,v[5],0,0,1);Matrix.rotateM(m,0,v[4],0,1,0);Matrix.rotateM(m,0,v[3],1,0,0);if(scale>0)Matrix.scaleM(m,0,scale,scale,scale);else if(scale==0)Matrix.scaleM(m,0,v[6],v[7],v[8]);}
 int loc(String n){return GLES20.glGetUniformLocation(program,n);}
 void draw(FloatBuffer b,int count,int mode,float[] m,int color,float rough,float metal,boolean flat){
  float[] inv=new float[16],nm=new float[16];if(!Matrix.invertM(inv,0,m,0))return;Matrix.transposeM(nm,0,inv,0);
  GLES20.glUniformMatrix4fv(loc("m"),1,false,m,0);GLES20.glUniformMatrix4fv(loc("nm"),1,false,nm,0);
  GLES20.glUniform3f(loc("col"),Color.red(color)/255f,Color.green(color)/255f,Color.blue(color)/255f);GLES20.glUniform1f(loc("rough"),rough);GLES20.glUniform1f(loc("metal"),metal);GLES20.glUniform1f(loc("flat_"),flat?1:0);GLES20.glUniform1f(loc("useTex"),curTex!=0&&!flat?1:0);GLES20.glUniform1f(loc("tile"),curTile);GLES20.glUniform1f(loc("emit"),curEmit);if(curTex!=0)GLES20.glBindTexture(GLES20.GL_TEXTURE_2D,curTex);
  int p=GLES20.glGetAttribLocation(program,"p"),n=GLES20.glGetAttribLocation(program,"n");GLES20.glEnableVertexAttribArray(p);GLES20.glEnableVertexAttribArray(n);
  b.position(0);GLES20.glVertexAttribPointer(p,3,GLES20.GL_FLOAT,false,24,b);b.position(3);GLES20.glVertexAttribPointer(n,3,GLES20.GL_FLOAT,false,24,b);GLES20.glDrawArrays(mode,0,count);}
 public void onDrawFrame(GL10 g){
  GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT|GLES20.GL_DEPTH_BUFFER_BIT);GLES20.glUseProgram(program);
  float[] proj=new float[16],view=new float[16],m=new float[16],e=eye();Matrix.perspectiveM(proj,0,45,aspect,.1f,200);
  Matrix.setLookAtM(view,0,e[0],e[1],e[2],target[0],target[1],target[2],0,0,1);
  Obj cam=null,sun=null;for(Obj o:objs){if(o.type==7&&(cam==null||o==sel))cam=o;if(o.type==6&&sun==null)sun=o;}
  if(camView&&cam!=null){model(m,cam.v,-1);Matrix.invertM(view,0,m,0);e=cam.v;}
  Matrix.multiplyMM(viewProj,0,proj,0,view,0);
  GLES20.glUniformMatrix4fv(loc("vp"),1,false,viewProj,0);GLES20.glUniform3f(loc("E"),e[0],e[1],e[2]);
  float lx=sun==null?0:sun.v[0],ly=sun==null?0:sun.v[1],lz=sun==null?1:sun.v[2],len=(float)Math.max(.001,Math.sqrt(lx*lx+ly*ly+lz*lz));GLES20.glUniform3f(loc("L"),lx/len,ly/len,lz/len);
  Matrix.setIdentityM(m,0);draw(grid,84,GLES20.GL_LINES,m,0xff4d4d4d,1,0,true);
  int[] axc={0xffa0404c,0xff5f8a2c};for(int i=0;i<4;i++){Matrix.setIdentityM(m,0);Matrix.rotateM(m,0,90*i,0,0,1);Matrix.scaleM(m,0,5.3f,1,1);draw(axis,2,GLES20.GL_LINES,m,axc[i%2],0,0,true);}
  Obj s=sel;if(s!=null&&!camView&&!s.hide&&s.type<6){GLES20.glDepthMask(false);GLES20.glLineWidth(7);model(m,s.v,0);draw(mesh[s.type],size[s.type],GLES20.GL_LINE_STRIP,m,0xffffa028,0,0,true);GLES20.glLineWidth(1);GLES20.glDepthMask(true);}
  for(Obj o:objs){if(o.hide||camView&&o.type>=6)continue;boolean helper=o.type>=6;int k=helper?0:o.type;curTex=helper||o.tex.length()==0?0:texture(o.tex);curTile=o.tile;curEmit=o.emit;
   for(float[] v:variants(o)){model(m,v,helper?.2f:0);draw(mesh[k],size[k],helper?GLES20.GL_LINE_STRIP:GLES20.GL_TRIANGLES,m,o.color,o.rough,o.metal,helper);}curTex=0;curEmit=0;
  }
  Obj o=sel;if(o!=null&&!camView&&tool==1){GLES20.glDisable(GLES20.GL_DEPTH_TEST);GLES20.glLineWidth(5);int[] c={0xffe5484d,0xff6cc24a,0xff4a90e2};
   for(int i=0;i<3;i++){Matrix.setIdentityM(m,0);Matrix.translateM(m,0,o.v[0],o.v[1],o.v[2]);if(i==1)Matrix.rotateM(m,0,90,0,0,1);if(i==2)Matrix.rotateM(m,0,-90,0,1,0);draw(axis,2,GLES20.GL_LINES,m,c[i],0,0,true);}
   GLES20.glLineWidth(1);GLES20.glEnable(GLES20.GL_DEPTH_TEST);}
 }
}
