package com.nexsus.mesh3d;
import java.util.*;
/** Parser dan penulis JSON kecil. */
final class Json {
 private final String s; private int i, depth;
 private Json(String s){this.s=s;}
 static Object parse(String text){Json j=new Json(text);Object v=j.value();j.skip();if(j.i!=text.length())throw new IllegalArgumentException("json");return v;}
 private void skip(){while(i<s.length()&&" \t\r\n".indexOf(s.charAt(i))>=0)i++;}
 private boolean eat(char c){skip();if(i<s.length()&&s.charAt(i)==c){i++;return true;}return false;}
 private void need(char c){if(!eat(c))throw new IllegalArgumentException("json");}
 private Object value(){
  skip();if(++depth>32)throw new IllegalArgumentException("json");
  Object r;
  if(eat('{')){Map<String,Object> m=new LinkedHashMap<String,Object>();if(!eat('}')){do{skip();String k=string();need(':');m.put(k,value());}while(eat(','));need('}');}r=m;}
  else if(eat('[')){List<Object> l=new ArrayList<Object>();if(!eat(']')){do{l.add(value());}while(eat(','));need(']');}r=l;}
  else if(s.charAt(i)=='"')r=string();
  else if(s.startsWith("true",i)){i+=4;r=true;}else if(s.startsWith("false",i)){i+=5;r=false;}else if(s.startsWith("null",i)){i+=4;r=null;}
  else{int a=i;while(i<s.length()&&"+-.eE0123456789".indexOf(s.charAt(i))>=0)i++;String n=s.substring(a,i);
   if(n.matches("-?\\d{1,18}"))r=Long.valueOf(n);else r=Double.valueOf(n);}
  depth--;return r;
 }
 private String string(){
  need('"');StringBuilder b=new StringBuilder();
  while(true){char c=s.charAt(i++);if(c=='"')return b.toString();
   if(c=='\\'){char e=s.charAt(i++);
    if(e=='n')b.append('\n');else if(e=='t')b.append('\t');else if(e=='r')b.append('\r');else if(e=='b')b.append('\b');else if(e=='f')b.append('\f');
    else if(e=='u'){b.append((char)Integer.parseInt(s.substring(i,i+4),16));i+=4;}else b.append(e);}
   else b.append(c);}
 }
 static String write(Object o){StringBuilder b=new StringBuilder();write(o,b);return b.toString();}
 private static void write(Object o,StringBuilder b){
  if(o instanceof Map){b.append('{');boolean f=true;for(Map.Entry<?,?> e:((Map<?,?>)o).entrySet()){if(!f)b.append(',');f=false;write(String.valueOf(e.getKey()),b);b.append(':');write(e.getValue(),b);}b.append('}');}
  else if(o instanceof List){b.append('[');boolean f=true;for(Object v:(List<?>)o){if(!f)b.append(',');f=false;write(v,b);}b.append(']');}
  else if(o instanceof String){b.append('"');for(char c:((String)o).toCharArray()){if(c=='"'||c=='\\')b.append('\\').append(c);else if(c<32)b.append(String.format("\\u%04x",(int)c));else b.append(c);}b.append('"');}
  else b.append(o);
 }
}
