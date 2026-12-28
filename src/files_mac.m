// The file panels and the drop of a file on the window, for `panel.blood`.
#import "web_mac.h"
#import <objc/runtime.h>

static NSMutableArray<NSData *> *found;
static BOOL drops;
// An editor takes the files that the user drops on this part of the window, beside its page. The origin
// is at the top left.
static uint32_t zone_slot;
static CGRect zone;

// The first byte says what the path is for: `o` to import, `s` to save.
static void put(char what, NSURL *url) {
    if (!url.fileURL) return;
    NSMutableData *entry = [NSMutableData dataWithBytes:&what length:1];
    [entry appendData:[url.path dataUsingEncoding:NSUTF8StringEncoding]];
    [found addObject:entry];
    fax_wake();
}

static NSArray<NSURL *> *files_of(id<NSDraggingInfo> drag) {
    return [drag.draggingPasteboard readObjectsForClasses:@[ NSURL.class ]
                                                  options:@{NSPasteboardURLReadingFileURLsOnlyKey : @YES}];
}

static BOOL in_zone(id<NSDraggingInfo> drag) {
    CGPoint at = drag.draggingLocation;
    return CGRectContainsPoint(zone, CGPointMake(at.x, fax_web_view.window.contentView.bounds.size.height - at.y));
}

// The delegate of the window is a class of Blood without the methods of a drop. A window asks its
// delegate for them.
void fax_files_start(void) {
    found = [NSMutableArray new];
    NSWindow *window = fax_web_view.window;
    Class delegate = [window.delegate class];
    if (!delegate || fax_in_capture()) return;
    NSDragOperation (^over)(id, id<NSDraggingInfo>) = ^(id me, id<NSDraggingInfo> drag) {
        return (drops || in_zone(drag)) && files_of(drag).count ? NSDragOperationCopy : NSDragOperationNone;
    };
    BOOL (^drop)(id, id<NSDraggingInfo>) = ^BOOL(id me, id<NSDraggingInfo> drag) {
        NSArray<NSURL *> *files = files_of(drag);
        NSURL *first = files.firstObject;
        if (first && in_zone(drag)) {
            fax_editor_files(zone_slot, [files valueForKey:@"path"]);
            return YES;
        }
        if (!drops || !first) return NO;
        put('o', first);
        return YES;
    };
    class_addMethod(delegate, @selector(draggingEntered:), imp_implementationWithBlock(over), "Q@:@");
    class_addMethod(delegate, @selector(draggingUpdated:), imp_implementationWithBlock(over), "Q@:@");
    class_addMethod(delegate, @selector(performDragOperation:), imp_implementationWithBlock(drop), "B@:@");
    [window registerForDraggedTypes:@[ NSPasteboardTypeFileURL ]];
}

void fax_files_drops(uint32_t on) { drops = on != 0; }
void fax_files_zone(uint32_t slot, float x, float y, float w, float h) {
    zone_slot = slot;
    zone = CGRectMake(x, y, w, h);
}

void fax_files_open(void) {
    if (fax_in_capture()) return;
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.prompt = @"Import";
    [panel beginSheetModalForWindow:fax_web_view.window completionHandler:^(NSModalResponse answer) {
        if (answer == NSModalResponseOK) put('o', panel.URL);
    }];
}

void fax_files_save(void) {
    if (fax_in_capture()) return;
    NSSavePanel *panel = [NSSavePanel savePanel];
    panel.nameFieldStringValue = @"Fax.faxsetup";
    panel.directoryURL = [NSFileManager.defaultManager URLsForDirectory:NSDocumentDirectory inDomains:NSUserDomainMask].firstObject;
    [panel beginSheetModalForWindow:fax_web_view.window completionHandler:^(NSModalResponse answer) {
        if (answer == NSModalResponseOK) put('s', panel.URL);
    }];
}

size_t fax_files_size(void) { return found.firstObject.length; }

void fax_files_take(uint8_t *out, size_t len) {
    [found.firstObject getBytes:out length:len];
    if (found.count) [found removeObjectAtIndex:0];
}
