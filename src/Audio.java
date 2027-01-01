package com.nexsus.mesh3d;
import android.media.*;
import java.io.File;
import java.nio.*;
import java.util.ArrayList;

/** Campur klip (nama file: frameMulai_waktu) jadi AAC stereo 44,1 kHz sepanjang video. */
final class Audio {
 MediaFormat format;
 final ArrayList<ByteBuffer> data=new ArrayList<ByteBuffer>();
 final ArrayList<MediaCodec.BufferInfo> info=new ArrayList<MediaCodec.BufferInfo>();
 static Audio campur(File folder,double detik)throws Exception{
  File[] klip=folder.listFiles();if(klip==null||klip.length==0)return null;
  int[] mix=new int[(int)(detik*44100)*2];
  for(File f:klip)dekode(f,mix,(Integer.parseInt(f.getName().split("_")[0])-1)*44100/24);
  Audio a=new Audio();a.enkode(mix);return a;
 }
 private static void dekode(File f,int[] mix,int mulai)throws Exception{
  MediaExtractor x=new MediaExtractor();x.setDataSource(f.getPath());
  MediaFormat fm=null;for(int i=0;i<x.getTrackCount();i++){MediaFormat t=x.getTrackFormat(i);if(t.getString(MediaFormat.KEY_MIME).startsWith("audio/")){x.selectTrack(i);fm=t;break;}}
  if(fm==null){x.release();throw new Exception("file bukan audio");}
  MediaCodec d=MediaCodec.createDecoderByType(fm.getString(MediaFormat.KEY_MIME));
  try{
   d.configure(fm,null,null,0);d.start();
   MediaCodec.BufferInfo b=new MediaCodec.BufferInfo();
   int rate=fm.getInteger(MediaFormat.KEY_SAMPLE_RATE),ch=fm.getInteger(MediaFormat.KEY_CHANNEL_COUNT),diam=0;long sudah=0;boolean akhir=false;
   while(diam<500&&mulai+sudah*44100/rate<mix.length/2){
    if(!akhir){int i=d.dequeueInputBuffer(5000);if(i>=0){int n=x.readSampleData(d.getInputBuffer(i),0);akhir=n<0;d.queueInputBuffer(i,0,akhir?0:n,akhir?0:x.getSampleTime(),akhir?MediaCodec.BUFFER_FLAG_END_OF_STREAM:0);x.advance();}}
    int o=d.dequeueOutputBuffer(b,5000);
    if(o==MediaCodec.INFO_OUTPUT_FORMAT_CHANGED){rate=d.getOutputFormat().getInteger(MediaFormat.KEY_SAMPLE_RATE);ch=d.getOutputFormat().getInteger(MediaFormat.KEY_CHANNEL_COUNT);}
    else if(o>=0){
     diam=0;
     ByteBuffer out=d.getOutputBuffer(o);out.position(b.offset);out.limit(b.offset+b.size);
     ShortBuffer s=out.order(ByteOrder.nativeOrder()).asShortBuffer();int n=s.remaining()/ch;
     long dari=sudah*44100/rate,sampai=(sudah+n)*44100/rate;
     for(long t=dari;t<sampai;t++){
      long pos=mulai+t;if(pos<0||pos>=mix.length/2)continue;
      int src=(int)Math.max(0,Math.min(n-1,t*rate/44100-sudah));
      mix[(int)pos*2]+=s.get(src*ch);mix[(int)pos*2+1]+=s.get(src*ch+(ch>1?1:0));
     }
     sudah+=n;d.releaseOutputBuffer(o,false);
     if((b.flags&MediaCodec.BUFFER_FLAG_END_OF_STREAM)!=0)break;
    }else diam++;
   }
  }finally{d.release();x.release();}
 }
 private void enkode(int[] mix)throws Exception{
  MediaFormat f=MediaFormat.createAudioFormat("audio/mp4a-latm",44100,2);
  f.setInteger(MediaFormat.KEY_AAC_PROFILE,MediaCodecInfo.CodecProfileLevel.AACObjectLC);f.setInteger(MediaFormat.KEY_BIT_RATE,128000);
  MediaCodec e=MediaCodec.createEncoderByType("audio/mp4a-latm");
  try{
   e.configure(f,null,null,MediaCodec.CONFIGURE_FLAG_ENCODE);e.start();
   MediaCodec.BufferInfo b=new MediaCodec.BufferInfo();int pos=0,diam=0;boolean habis=false;
   while(!habis){
    if(pos<=mix.length){int i=e.dequeueInputBuffer(5000);if(i>=0){
     ByteBuffer in=e.getInputBuffer(i);in.clear();in.order(ByteOrder.nativeOrder());
     int n=Math.min(in.remaining()/4*2,mix.length-pos);long waktu=pos/2*1000000L/44100;
     for(int k=0;k<n;k++)in.putShort((short)Math.max(-32768,Math.min(32767,mix[pos+k])));
     e.queueInputBuffer(i,0,n*2,waktu,n==0?MediaCodec.BUFFER_FLAG_END_OF_STREAM:0);pos+=n==0?1:n;
    }}
    int o=e.dequeueOutputBuffer(b,5000);
    if(o==MediaCodec.INFO_OUTPUT_FORMAT_CHANGED)format=e.getOutputFormat();
    else if(o>=0){
     diam=0;
     if(b.size>0&&(b.flags&MediaCodec.BUFFER_FLAG_CODEC_CONFIG)==0){
      ByteBuffer out=e.getOutputBuffer(o);out.position(b.offset);out.limit(b.offset+b.size);
      ByteBuffer c=ByteBuffer.allocate(b.size);c.put(out);c.flip();data.add(c);
      MediaCodec.BufferInfo bi=new MediaCodec.BufferInfo();bi.set(0,b.size,b.presentationTimeUs,b.flags);info.add(bi);
     }
     habis=(b.flags&MediaCodec.BUFFER_FLAG_END_OF_STREAM)!=0;e.releaseOutputBuffer(o,false);
    }else if(++diam>1000)throw new Exception("encoder audio macet");
   }
  }finally{e.release();}
 }
}
