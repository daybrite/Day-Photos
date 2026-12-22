// Read-only. Identifiers and immutable snapshots stay local to this device.
#import <Photos/Photos.h>
#import <TargetConditionals.h>
#import <stdatomic.h>
#if TARGET_OS_OSX
#import <AppKit/AppKit.h>
typedef NSImage DPImage;
#else
#import <UIKit/UIKit.h>
typedef UIImage DPImage;
#endif

static _Atomic uint64_t generation;
@interface DPChanges : NSObject <PHPhotoLibraryChangeObserver>
@end
@implementation DPChanges
- (void)photoLibraryDidChange:(PHChange *)change {
    atomic_fetch_add(&generation, 1);
}
@end

int dp_access(bool prompt) {
    @autoreleasepool {
        PHAuthorizationStatus status = [PHPhotoLibrary authorizationStatusForAccessLevel:PHAccessLevelReadWrite];
        if (prompt && status == PHAuthorizationStatusNotDetermined) {
            dispatch_semaphore_t ready = dispatch_semaphore_create(0);
            dispatch_async(dispatch_get_main_queue(), ^{
                [PHPhotoLibrary requestAuthorizationForAccessLevel:PHAccessLevelReadWrite handler:^(PHAuthorizationStatus ignored) {
                    (void)ignored;
                    dispatch_semaphore_signal(ready);
                }];
            });
            dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 120*NSEC_PER_SEC));
            status = [PHPhotoLibrary authorizationStatusForAccessLevel:PHAccessLevelReadWrite];
        }
        return (int)status;
    }
}

uint64_t dp_revision(void) {
    static DPChanges *observer;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        observer = [DPChanges new];
        [[PHPhotoLibrary sharedPhotoLibrary] registerChangeObserver:observer];
    });
    return atomic_load(&generation);
}

typedef void (*Sink)(void *, const uint8_t *, size_t);
bool dp_snapshot(void *out, Sink accept) {
    @autoreleasepool {
        PHFetchOptions *options = [PHFetchOptions new];
        options.sortDescriptors = @[[NSSortDescriptor sortDescriptorWithKey:@"creationDate" ascending:NO]];
        options.includeHiddenAssets = NO;
        PHFetchResult *snapshot = [PHAsset fetchAssetsWithMediaType:PHAssetMediaTypeImage options:options];
        if (!snapshot) return false;
        NSCalendar *calendar = [NSCalendar calendarWithIdentifier:NSCalendarIdentifierGregorian];
        for (NSUInteger i=0; i<snapshot.count; i+=256) @autoreleasepool {
            NSMutableString *rows = [NSMutableString string];
            for (NSUInteger j=i; j<MIN(i+256,snapshot.count); ++j) {
                PHAsset *asset = snapshot[j];
                [rows appendFormat:@"%@\t%llu\t%lu\t%lu\t",asset.localIdentifier,
                    (unsigned long long)MAX(0.,asset.modificationDate.timeIntervalSince1970*1000),
                    (unsigned long)asset.pixelWidth,(unsigned long)asset.pixelHeight];
                if (asset.creationDate) {
                    NSDateComponents *d=[calendar components:NSCalendarUnitYear|NSCalendarUnitMonth|NSCalendarUnitDay fromDate:asset.creationDate];
                    [rows appendFormat:@"%04ld-%02ld-%02ld",(long)d.year,(long)d.month,(long)d.day];
                }
                [rows appendString:@"\n"];
            }
            NSData *data=[rows dataUsingEncoding:NSUTF8StringEncoding];
            accept(out,data.bytes,data.length);
        }
        return true;
    }
}

// Wait on a worker. No Rust references escape into PhotoKit's completion.
int dp_read(const uint8_t *key, size_t len, int side, void *out, Sink accept,
            const void *token, bool (*cancelled)(const void *)) {
    @autoreleasepool {
        NSString *identifier=[[NSString alloc] initWithBytes:key length:len encoding:NSUTF8StringEncoding];
        if (!identifier) return 1;
        PHAsset *asset=[PHAsset fetchAssetsWithLocalIdentifiers:@[identifier] options:nil].firstObject;
        if (!asset) return 1;
        PHImageRequestOptions *options=[PHImageRequestOptions new];
        options.networkAccessAllowed=NO;
        options.resizeMode=PHImageRequestOptionsResizeModeExact;
        options.deliveryMode=PHImageRequestOptionsDeliveryModeHighQualityFormat;
        dispatch_semaphore_t ready=dispatch_semaphore_create(0);
        PHImageManager *manager=[PHImageManager defaultManager];
        __block DPImage *image=nil;
        PHImageRequestID req=[manager requestImageForAsset:asset targetSize:CGSizeMake(side,side)
            contentMode:PHImageContentModeAspectFit options:options resultHandler:^(DPImage *value, NSDictionary *info) {
                if ([info[PHImageResultIsDegradedKey] boolValue]) return;
                image=value;
                dispatch_semaphore_signal(ready);
            }];
        for (int tick=0;dispatch_semaphore_wait(ready,dispatch_time(DISPATCH_TIME_NOW,12*NSEC_PER_MSEC));tick++) {
            if (cancelled(token) || tick>=2500) {
                [manager cancelImageRequest:req];
                return tick>=2500 ? 3 : 2;
            }
        }
        if (!image) return 3;
        if (cancelled(token)) return 2;
#if TARGET_OS_OSX
        CGImageRef cg=[image CGImageForProposedRect:NULL context:nil hints:nil];
        if (!cg) return 3;
        NSBitmapImageRep *rep=[[NSBitmapImageRep alloc] initWithCGImage:cg];
        NSData *data=[rep representationUsingType:NSBitmapImageFileTypeJPEG properties:@{NSImageCompressionFactor:@(side>512 ? 0.94:0.82)}];
#else
        NSData *data=UIImageJPEGRepresentation(image,side>512 ? 0.94:0.82);
#endif
        if (!data.length || data.length>32*1024*1024) return 3;
        accept(out,data.bytes,data.length);
        return 0;
    }
}
