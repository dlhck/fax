// The hooks of `key_log.blood`. They give it key codes, flags, states and class names. It writes the
// lines, and it leaves out each key that types text.
#import "web_mac.h"
#import <objc/runtime.h>

static NSString *pending;  // The key down that the event loop took last.
static BOOL sent;          // It went on to AppKit, not to a view of Blood.
static int equivalent;     // The answer of `performKeyEquivalent:`: 1, 0, or -1 when nobody asked.

static IMP replace(Class class, SEL name, id block) {
    Method method = class_getInstanceMethod(class, name);
    if (!method) return NULL;
    IMP old = method_getImplementation(method);
    class_replaceMethod(class, name, imp_implementationWithBlock(block), method_getTypeEncoding(method));
    return old;
}

static void flush(void) {
    if (!pending) return;
    fax_post([NSString stringWithFormat:@"app:key/%d/%d/%@", sent, equivalent, pending]);
    pending = nil;
}

static void watch(NSWindow *window) {
    static BOOL done;
    if (done || !window) return;
    done = YES;
    SEL name = @selector(performKeyEquivalent:);
    __block BOOL (*old)(id, SEL, NSEvent *) = NULL;
    old = (void *)replace(object_getClass(window), name, ^BOOL(id me, NSEvent *event) {
        BOOL yes = old(me, name, event);
        equivalent = yes;
        return yes;
    });
}

void fax_key_log_install(void) {
    SEL next = @selector(nextEventMatchingMask:untilDate:inMode:dequeue:), send = @selector(sendEvent:);
    SEL insert = @selector(insertText:replacementRange:);
    Class app = object_getClass(NSApplication.sharedApplication);
    __block NSEvent *(*old_next)(id, SEL, NSEventMask, NSDate *, NSRunLoopMode, BOOL) = NULL;
    old_next = (void *)replace(app, next, ^NSEvent *(id me, NSEventMask mask, NSDate *until, NSRunLoopMode mode, BOOL take) {
        flush();
        NSEvent *event = old_next(me, next, mask, until, mode, take);
        if (take && event.type == NSEventTypeKeyDown) {
            NSWindow *window = event.window;
            watch(window);
            sent = NO;
            equivalent = -1;
            pending = [NSString stringWithFormat:@"%u/%lu/%d/%d/%@", event.keyCode, (unsigned long)event.modifierFlags,
                       window ? window.isKeyWindow : -1, NSApp.isActive,
                       window.firstResponder ? @(object_getClassName(window.firstResponder)) : @""];
        }
        return event;
    });
    __block void (*old_send)(id, SEL, NSEvent *) = NULL;
    old_send = (void *)replace(app, send, ^(id me, NSEvent *event) {
        if (event.type == NSEventTypeKeyDown) sent = YES;
        old_send(me, send, event);
    });
    __block void (*old_insert)(id, SEL, id, NSRange) = NULL;
    old_insert = (void *)replace(WKWebView.class, insert, ^(id me, id text, NSRange range) {
        NSString *plain = [text isKindOfClass:NSAttributedString.class] ? [text string] : text;
        if (plain.length == 1) fax_post([NSString stringWithFormat:@"app:key-text/%u/%s", [plain characterAtIndex:0], object_getClassName(me)]);
        old_insert(me, insert, text, range);
    });
}
