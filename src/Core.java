package com.nexsus.mesh3d;
/** Mesin scene dalam Rust (core/). */
final class Core {
 static{System.loadLibrary("mesh3d");}
 static native String command(String input);
 /** Isi balasan; error Rust jadi exception. */
 static String data(String input){String r=command(input);int n=r.indexOf('\n');String d=r.substring(n+1);if(!r.startsWith("ok"))throw new IllegalStateException(d);return d;}
}
