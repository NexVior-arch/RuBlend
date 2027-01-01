package com.nexsus.mesh3d;
import android.graphics.*;
import android.media.*;
import java.io.File;


/** Gabungkan frames/0001.png, 0002.png, ... jadi MP4 H.264 24 fps. */
final class Video {
 static void buat(File folder,File suara,File keluar)throws Exception{
  File[] daftar=folder.listFiles();if(daftar==null||daftar.length==0)throw new Exception("tidak ada frame");
  java.util.Arrays.sort(daftar);
  Bitmap awal=BitmapFactory.decodeFile(daftar[0].getPath());
  int w=awal.getWidth()&~15,h=awal.getHeight()&~15;
  MediaFormat f=MediaFormat.createVideoFormat("video/avc",w,h);
  f.setInteger(MediaFormat.KEY_COLOR_FORMAT,MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible);
  f.setInteger(MediaFormat.KEY_BIT_RATE,2000000);f.setInteger(MediaFormat.KEY_FRAME_RATE,24);f.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL,1);
  Audio audio=Audio.campur(suara,daftar.length/24.0);
  MediaCodec c=MediaCodec.createEncoderByType("video/avc");
  MediaMuxer m=null;
  try{
   c.configure(f,null,null,MediaCodec.CONFIGURE_FLAG_ENCODE);c.start();
   m=new MediaMuxer(keluar.getPath(),MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
   MediaCodec.BufferInfo info=new MediaCodec.BufferInfo();
   int n=0,jalur=-1,jalurAudio=-1,diam=0;boolean habis=false;int[] px=new int[w*h];
   while(!habis){
    if(n<=daftar.length){
     int i=c.dequeueInputBuffer(10000);
     if(i>=0){
      long waktu=n*1000000L/24;
      if(n==daftar.length)c.queueInputBuffer(i,0,0,waktu,MediaCodec.BUFFER_FLAG_END_OF_STREAM);
      else{BitmapFactory.decodeFile(daftar[n].getPath()).getPixels(px,0,w,0,0,w,h);isi(c.getInputImage(i),px,w,h);c.queueInputBuffer(i,0,w*h*3/2,waktu,0);}
      n++;
     }
    }
    int o=c.dequeueOutputBuffer(info,10000);
    if(o==MediaCodec.INFO_OUTPUT_FORMAT_CHANGED){jalur=m.addTrack(c.getOutputFormat());if(audio!=null)jalurAudio=m.addTrack(audio.format);m.start();
     if(audio!=null)for(int k=0;k<audio.data.size();k++)m.writeSampleData(jalurAudio,audio.data.get(k),audio.info.get(k));}
    else if(o>=0){
     diam=0;
     if(info.size>0&&(info.flags&MediaCodec.BUFFER_FLAG_CODEC_CONFIG)==0)m.writeSampleData(jalur,c.getOutputBuffer(o),info);
     habis=(info.flags&MediaCodec.BUFFER_FLAG_END_OF_STREAM)!=0;c.releaseOutputBuffer(o,false);
    }else if(++diam>1000)throw new Exception("encoder macet");
   }
   m.stop();
  }finally{c.release();if(m!=null)m.release();}
 }
 private static void isi(Image g,int[] px,int w,int h){
  Image.Plane[] p=g.getPlanes();
  for(int y=0;y<h;y++)for(int x=0;x<w;x++){
   int v=px[y*w+x],r=v>>16&255,gr=v>>8&255,b=v&255;
   p[0].getBuffer().put(y*p[0].getRowStride()+x*p[0].getPixelStride(),(byte)(((66*r+129*gr+25*b+128)>>8)+16));
   if((x&1)==0&&(y&1)==0){
    p[1].getBuffer().put(y/2*p[1].getRowStride()+x/2*p[1].getPixelStride(),(byte)(((-38*r-74*gr+112*b+128)>>8)+128));
    p[2].getBuffer().put(y/2*p[2].getRowStride()+x/2*p[2].getPixelStride(),(byte)(((112*r-94*gr-18*b+128)>>8)+128));
   }
  }
 }
}
