package com.nexsus.mesh3d;
/** Mesin scene dalam Rust (core/). */
final class Core {
 static{System.loadLibrary("mesh3d");}
 static native String command(String input);
}
