package dev.daybrite.photos;

import android.content.ContentResolver;
import android.content.ContentUris;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;
import android.provider.MediaStore;
import android.os.CancellationSignal;
import android.os.Build;
import android.util.Size;
import dev.daybrite.day.bridge.DayRuntime;
import java.io.ByteArrayOutputStream;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;

/** The Rust session owns its snapshot. Native state is limited to the
 * observer and short-lived cancellation handles. */
public final class DayPhotos {
    private static final Uri IMAGES=MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
    private static final AtomicLong generation=new AtomicLong();
    private static final ConcurrentHashMap<Long,CancellationSignal> jobs=new ConcurrentHashMap<>();
    private static android.database.ContentObserver observer;
    private static boolean granted(String name) {
        return DayRuntime.ctx.checkSelfPermission("android.permission."+name)==0;
    }
    public static int access() {
        if (granted(Build.VERSION.SDK_INT>=33 ? "READ_MEDIA_IMAGES":"READ_EXTERNAL_STORAGE")) return 1;
        return Build.VERSION.SDK_INT>=34 && granted("READ_MEDIA_VISUAL_USER_SELECTED") ? 2:0;
    }
    public static synchronized long revision() {
        if (observer==null && access()!=0) {
            android.database.ContentObserver listener=new android.database.ContentObserver(DayRuntime.main) {
                @Override public void onChange(boolean own) { generation.incrementAndGet(); }
            };
            DayRuntime.ctx.getApplicationContext().getContentResolver().registerContentObserver(IMAGES,true,listener);
            observer=listener;
        }
        return generation.get();
    }
    public static byte[] snapshot() {
        String modified=Build.VERSION.SDK_INT>=30 ? "generation_modified":"date_modified";
        try (Cursor c=DayRuntime.ctx.getContentResolver().query(IMAGES,
                new String[]{"_id",modified,"width","height",MediaStore.Images.Media.DATE_TAKEN},null,null,
                MediaStore.Images.Media.DATE_TAKEN+" DESC, _id DESC")) {
            if(c==null) return new byte[]{0};
            java.text.SimpleDateFormat fmt=new java.text.SimpleDateFormat("yyyy-MM-dd",java.util.Locale.ROOT);
            StringBuilder rows=new StringBuilder();
            while(c.moveToNext()){
                rows.append(c.getLong(0)).append('\t').append(c.getLong(1)).append('\t')
                    .append(c.getInt(2)).append('\t').append(c.getInt(3)).append('\t');
                if(c.getLong(4)>0) rows.append(fmt.format(new java.util.Date(c.getLong(4))));
                rows.append('\n');
            }
            return rows.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8);
        } catch (RuntimeException e) { return new byte[]{0}; }
    }
    public static int cancel(long token) {
        CancellationSignal signal=jobs.get(token);
        if(signal!=null) signal.cancel();
        return 0;
    }
    public static byte[] preview(long id,int side,long token) {
        ContentResolver r=DayRuntime.ctx.getContentResolver();
        Uri uri=ContentUris.withAppendedId(IMAGES,id);
        CancellationSignal signal=new CancellationSignal();
        jobs.put(token,signal);
        try {
            Bitmap b;
            if(side<=512 && android.os.Build.VERSION.SDK_INT>=29) {
                b=r.loadThumbnail(uri,new Size(side,side),signal);
            } else if(android.os.Build.VERSION.SDK_INT>=28) {
                b=android.graphics.ImageDecoder.decodeBitmap(android.graphics.ImageDecoder.createSource(r,uri),
                    (d,info,s)->{
                        int w=info.getSize().getWidth(),h=info.getSize().getHeight();
                        double scale=Math.min(1.0,(double)side/Math.max(w,h));
                        d.setTargetSize(Math.max(1,(int)(w*scale)),Math.max(1,(int)(h*scale)));
                        d.setAllocator(android.graphics.ImageDecoder.ALLOCATOR_SOFTWARE);
                    });
            } else {
                b=MediaStore.Images.Thumbnails.getThumbnail(r,id,MediaStore.Images.Thumbnails.MINI_KIND,new BitmapFactory.Options());
            }
            if(b==null) return new byte[0];
            ByteArrayOutputStream bytes=new ByteArrayOutputStream();
            b.compress(Bitmap.CompressFormat.JPEG,side>512?94:82,bytes);
            b.recycle();
            return bytes.toByteArray();
        } catch (Exception e) {return new byte[0];}
        finally {jobs.remove(token);}
    }
}
