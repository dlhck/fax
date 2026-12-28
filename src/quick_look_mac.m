// The Quick Look panel of macOS for one file. The panel shows the items of a controller, which it
// looks for in the responder chain of the key window. Blood has no such object, so `install` adds the
// three controller methods to the class of the app and of the key window. They accept only while this
// file shows a file. Quick Look draws the file in a process of its own. A capture shows no panel,
// because the panel takes the focus.
//
// With `FAX_PREVIEW_LOG`, each step writes one line to stderr: the step and counts only, never a name
// or a path.
#import "web_mac.h"
#import <Quartz/Quartz.h>
#import <objc/runtime.h>

// The file that the panel shows.
static NSURL *shown;

static void note(NSString *step) {
    if (getenv("FAX_PREVIEW_LOG")) fprintf(stderr, "fax preview: %s\n", step.UTF8String);
}

@interface FaxPreviewSource : NSObject <QLPreviewPanelDataSource, QLPreviewPanelDelegate>
@end
@implementation FaxPreviewSource
- (NSInteger)numberOfPreviewItemsInPreviewPanel:(QLPreviewPanel *)panel { return shown ? 1 : 0; }
- (id<QLPreviewItem>)previewPanel:(QLPreviewPanel *)panel previewItemAtIndex:(NSInteger)index {
    return index == 0 ? (id<QLPreviewItem>)shown : nil;
}
// The arrows up and down, Space and Escape. The panel takes all other keys.
- (BOOL)previewPanel:(QLPreviewPanel *)panel handleEvent:(NSEvent *)event {
    if (event.type != NSEventTypeKeyDown) return NO;
    switch (event.keyCode) {
        case 126: fax_post(@"app:preview-up"); return YES;
        case 125: fax_post(@"app:preview-down"); return YES;
        case 49: case 53: fax_post(@"app:preview-close"); return YES;
        default: return NO;
    }
}
@end

static FaxPreviewSource *source;

static void install(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        source = [FaxPreviewSource new];
        IMP accepts = imp_implementationWithBlock(^BOOL(id me, QLPreviewPanel *panel) { return shown != nil; });
        IMP begin = imp_implementationWithBlock(^(id me, QLPreviewPanel *panel) {
            note(@"begin");
            panel.dataSource = source;
            panel.delegate = source;
        });
        IMP end = imp_implementationWithBlock(^(id me, QLPreviewPanel *panel) {
            note(@"end");
            panel.dataSource = nil;
            panel.delegate = nil;
            // The user closed the panel, for example with its button.
            if (shown) fax_post(@"app:preview-close");
            shown = nil;
        });
        int added = 0;
        for (id object in [NSArray arrayWithObjects:NSApp, NSApp.keyWindow, nil]) {
            Class cls = object_getClass(object);
            added += class_addMethod(cls, @selector(acceptsPreviewPanelControl:), accepts, "B@:@");
            added += class_addMethod(cls, @selector(beginPreviewPanelControl:), begin, "v@:@");
            added += class_addMethod(cls, @selector(endPreviewPanelControl:), end, "v@:@");
        }
        note([NSString stringWithFormat:@"install: %d methods", added]);
    });
}

// When the panel is open, it shows the new file.
void fax_quick_look_show(const uint8_t *path, size_t n) {
    if (fax_in_capture()) return;
    NSString *file = [[NSString alloc] initWithBytes:path length:n encoding:NSUTF8StringEncoding];
    if (!file) return;
    shown = [NSURL fileURLWithPath:file];
    install();
    QLPreviewPanel *panel = QLPreviewPanel.sharedPreviewPanel;
    if (!panel.isVisible) {
        note(@"open");
        [panel makeKeyAndOrderFront:nil];
    }
    if (!panel.dataSource) {
        note(@"no controller: set the data source");
        panel.dataSource = source;
        panel.delegate = source;
    }
    note(@"reload");
    [panel reloadData];
    panel.currentPreviewItemIndex = 0;
}

void fax_quick_look_close(void) {
    if (!shown) return;
    shown = nil;
    note(@"close");
    if (QLPreviewPanel.sharedPreviewPanelExists) [QLPreviewPanel.sharedPreviewPanel orderOut:nil];
}
