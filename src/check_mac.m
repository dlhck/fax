// The captures: `FAX_CHECK=<image path>`, and with `FAX_KEYS` also the checks of the keys. The window stays
// outside all displays and never takes the focus: see `src/focus_guard.rs`.
#import "web_mac.h"
#import <ImageIO/ImageIO.h>
#import <objc/runtime.h>

static const char *image_path(void) { return getenv("FAX_CHECK"); }
BOOL fax_in_capture(void) { return image_path() != NULL; }

static void stub(Class cls, SEL sel, id block) {
    class_replaceMethod(cls, sel, imp_implementationWithBlock(block),
                        method_getTypeEncoding(class_getInstanceMethod(cls, sel)));
}

static NSPasteboard *(*with_name)(Class, SEL, NSPasteboardName);
static NSInteger general_count;

static NSInteger general_changes(void) {
    return with_name(NSPasteboard.class, @selector(pasteboardWithName:), NSPasteboardNameGeneral).changeCount;
}

// A capture copies and pastes through a private pasteboard. See `src/capture_pasteboard.rs`.
static void use_private_pasteboard(void) {
    Class meta = object_getClass(NSPasteboard.class);
    with_name = (void *)class_getMethodImplementation(meta, @selector(pasteboardWithName:));
    general_count = general_changes();
    // Each capture has its own one, so that some can run at the same time.
    NSPasteboard *own = NSPasteboard.pasteboardWithUniqueName;
    atexit_b(^{ [own releaseGlobally]; });
    stub(meta, @selector(generalPasteboard), ^(id me) { return own; });
    stub(meta, @selector(pasteboardWithName:), ^(id me, NSPasteboardName name) {
        return [name isEqualToString:NSPasteboardNameGeneral] ? own : with_name(me, @selector(pasteboardWithName:), name);
    });
}

// A capture has no menu bar. This does what the menus do with their keys.
static BOOL edit_action(NSEvent *event) {
    if ((event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask) != NSEventModifierFlagCommand) return NO;
    if ([event.charactersIgnoringModifiers isEqual:@","]) { fax_post(@"app:menu-settings"); return YES; }
    NSDictionary *actions = @{@"a" : @"selectAll:", @"c" : @"copy:", @"x" : @"cut:", @"v" : @"paste:"};
    NSString *action = actions[event.charactersIgnoringModifiers];
    return action && [event.window.firstResponder tryToPerform:NSSelectorFromString(action) with:nil];
}

// Call it before the first window opens.
void fax_web_guard(void) {
    if (!image_path()) return;
    use_private_pasteboard();
    [NSApplication.sharedApplication setActivationPolicy:NSApplicationActivationPolicyProhibited];
    Class app = object_getClass(NSApp), win = NSWindow.class;
    stub(app, @selector(setActivationPolicy:), ^BOOL(id me, NSInteger policy) { return YES; });
    stub(app, @selector(activate), ^(id me) {});
    stub(app, @selector(activateIgnoringOtherApps:), ^(id me, BOOL flag) {});
    stub(win, @selector(canBecomeKeyWindow), ^BOOL(id me) { return NO; });
    stub(win, @selector(canBecomeMainWindow), ^BOOL(id me) { return NO; });
    stub(win, @selector(constrainFrameRect:toScreen:), ^NSRect(id me, NSRect r, NSScreen *s) { return r; });
    stub(win, @selector(center), ^(NSWindow *me) { [me setFrameOrigin:NSMakePoint(-20000, -20000)]; });
    // `NSApp` gives keys only to a key window, and this window is never key. Give them to the window
    // directly. The event loop of Blood still decides if it calls `sendEvent:`.
    void (*send)(id, SEL, NSEvent *) = (void *)class_getMethodImplementation(app, @selector(sendEvent:));
    stub(app, @selector(sendEvent:), ^(id me, NSEvent *event) {
        if (event.type == NSEventTypeKeyDown || event.type == NSEventTypeKeyUp) {
            if (event.type == NSEventTypeKeyDown && [event.window performKeyEquivalent:event]) return;
            if (event.type == NSEventTypeKeyDown && edit_action(event)) return;
            [event.window sendEvent:event];
        }
        else send(me, @selector(sendEvent:), event);
    });
}

// WebKit does not paint in a window that nobody sees. See `keep_painting` in `src/editor.rs`.
void fax_keep_painting(WKWebView *view) {
    SEL sel = NSSelectorFromString(@"_setWindowOcclusionDetectionEnabled:");
    if (!image_path() || ![view respondsToSelector:sel]) return;
    ((void (*)(id, SEL, BOOL))[view methodForSelector:sel])(view, sel, NO);
    view.hidden = YES;
    view.hidden = NO;
}

static int failed;

static void expect(NSString *name, BOOL ok, id got) {
    if (!ok) failed = 1;
    fprintf(stderr, "%s %s%s\n", ok ? "ok  " : "FAIL", name.UTF8String,
            ok ? "" : [NSString stringWithFormat:@" (got %@)", got].UTF8String);
}

static void check_focus(void) {
    NSWindow *w = fax_web_view.window;
    if (!NSApp.isActive && !w.isKeyWindow && !w.isMainWindow) return;
    fprintf(stderr, "fax: capture took the focus\n");
    exit(1);
}

static void after(double seconds, dispatch_block_t body);
static int waiting;
static NSMutableArray<NSArray<NSEvent *> *> *queued;

// One key for each turn of the loop, as a person types. Blood draws between them.
static void post_next(void) {
    NSArray<NSEvent *> *next = queued.firstObject;
    if (!next) return;
    for (NSEvent *event in next) [NSApp postEvent:event atStart:NO];
    after(0.03, ^{ [queued removeObjectAtIndex:0]; waiting--; fax_wake(); post_next(); });
}

// Sends a key through the event queue, so it takes the way of a real key.
static void press(NSString *chars, unsigned short code, NSEventModifierFlags flags) {
    NSString *shown = flags & NSEventModifierFlagShift && !(flags & NSEventModifierFlagCommand) ? chars.uppercaseString : chars;
    NSMutableArray<NSEvent *> *events = [NSMutableArray new];
    for (NSNumber *type in @[ @(NSEventTypeKeyDown), @(NSEventTypeKeyUp) ])
        [events addObject:[NSEvent keyEventWithType:type.unsignedIntegerValue location:NSZeroPoint
                                      modifierFlags:flags timestamp:NSProcessInfo.processInfo.systemUptime
                                       windowNumber:fax_web_view.window.windowNumber context:nil
                                         characters:shown charactersIgnoringModifiers:shown
                                          isARepeat:NO keyCode:code]];
    if (!queued) queued = [NSMutableArray new];
    [queued addObject:events];
    waiting++;
    if (queued.count == 1) post_next();
}
// The key of `name` in the keyboard layout of this Mac: Blood reads the code of a key with it.
static unsigned short code_of(NSString *name) {
    for (unsigned short code = 0; code < 50; code++) {
        NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                                           context:nil characters:@"" charactersIgnoringModifiers:@"" isARepeat:NO keyCode:code];
        if ([[event charactersByApplyingModifiers:0] isEqual:name]) return code;
    }
    return 50;
}
static void key(NSString *chars, unsigned short code) { press(chars, code, 0); }

static void after(double seconds, dispatch_block_t body) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(seconds * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        check_focus();
        body();
    });
}

static void page(NSString *script, void (^then)(NSString *)) {
    [fax_web_view evaluateJavaScript:script completionHandler:^(id value, NSError *error) {
        then(error ? error.localizedDescription : [NSString stringWithFormat:@"%@", value]);
    }];
}

static BOOL save_image(void) {
    CGImageRef image = fax_window_image(fax_web_view.window);
    if (!image) return NO;
    NSURL *url = [NSURL fileURLWithPath:@(image_path())];
    CGImageDestinationRef out = CGImageDestinationCreateWithURL((__bridge CFURLRef)url, CFSTR("public.png"), 1, NULL);
    if (!out) { CGImageRelease(image); return NO; }
    CGImageDestinationAddImage(out, image, NULL);
    BOOL ok = CGImageDestinationFinalize(out);
    CFRelease(out);
    CGImageRelease(image);
    return ok;
}

static NSString *string(const uint8_t *text, size_t len) {
    return [[NSString alloc] initWithBytes:text length:len encoding:NSUTF8StringEncoding] ?: @"";
}

// `keys` is a key with its modifiers, such as `cmd-shift-a` or `down`.
void fax_check_press(const uint8_t *text, size_t len) {
    NSMutableArray<NSString *> *parts = [[string(text, len) componentsSeparatedByString:@"-"] mutableCopy];
    NSString *name = parts.lastObject;
    [parts removeLastObject];
    NSEventModifierFlags flags = 0;
    if ([parts containsObject:@"cmd"]) flags |= NSEventModifierFlagCommand;
    if ([parts containsObject:@"shift"]) flags |= NSEventModifierFlagShift;
    if ([parts containsObject:@"alt"]) flags |= NSEventModifierFlagOption;
    NSDictionary<NSString *, NSArray *> *special = @{
        @"enter" : @[ @"\r", @36 ], @"tab" : @[ @"\t", @48 ], @"escape" : @[ @"\e", @53 ], @"backspace" : @[ @"\x7f", @51 ],
        @"space" : @[ @" ", @49 ], @"delete" : @[ @"\uF728", @117 ], @"left" : @[ @"\uF702", @123 ], @"right" : @[ @"\uF703", @124 ],
        @"down" : @[ @"\uF701", @125 ], @"up" : @[ @"\uF700", @126 ], @"home" : @[ @"\uF729", @115 ], @"end" : @[ @"\uF72B", @119 ],
    };
    if (special[name]) return press(special[name][0], [special[name][1] unsignedShortValue], flags);
    press(name, code_of(name), flags);
}

void fax_check_type(const uint8_t *text, size_t len) {
    NSString *all = string(text, len);
    [all enumerateSubstringsInRange:NSMakeRange(0, all.length) options:NSStringEnumerationByComposedCharacterSequences
                         usingBlock:^(NSString *c, NSRange r, NSRange e, BOOL *stop) { press(c, 50, 0); }];
}

enum { MAIL = 1000000 };
// The script must give `true` within 5 s. `slot` is an editor, or `MAIL` for the mail.
void fax_check_expect(uint32_t slot, const uint8_t *text, size_t len) {
    NSString *script = string(text, len);
    double end = NSProcessInfo.processInfo.systemUptime + 5;
    __block void (^again)(void);
    waiting++;
    again = ^{
        WKWebView *view = slot == MAIL ? fax_web_view : fax_editor_view(slot);
        void (^got)(id, NSError *) = ^(id value, NSError *error) {
            BOOL ok = [value isEqual:@YES];
            if (!ok && NSProcessInfo.processInfo.systemUptime < end) return after(0.05, again);
            if (!ok) expect(script, NO, error ? error.userInfo[@"WKJavaScriptExceptionMessage"] ?: error.localizedDescription : value);
            waiting--;
            again = nil;
            fax_wake();
        };
        if (!view || (slot != MAIL && !fax_editor_ready(slot))) got(@"no page", nil);
        else [view evaluateJavaScript:script completionHandler:got];
    };
    again();
}
uint32_t fax_check_waits(void) { return waiting + fax_editor_loading(); }

void fax_check_fail(const uint8_t *text, size_t len) { expect(string(text, len), NO, @"another state"); }

void fax_check_insert(uint32_t code) {
    unichar c = (unichar)code;
    id first = fax_web_view.window.firstResponder;
    [first insertText:[NSString stringWithCharacters:&c length:1] replacementRange:NSMakeRange(NSNotFound, 0)];
}

void fax_check_action(const uint8_t *text, size_t len) {
    NSString *name = string(text, len);
    if (![fax_web_view.window.firstResponder tryToPerform:NSSelectorFromString(name) with:nil]) expect(name, NO, @"no responder");
}

void fax_check_board(const uint8_t *html, size_t html_len, const uint8_t *text, size_t len) {
    NSPasteboard *board = NSPasteboard.generalPasteboard;
    [board clearContents];
    if (html_len) [board setString:string(html, html_len) forType:NSPasteboardTypeHTML];
    [board setString:string(text, len) forType:NSPasteboardTypeString];
}

// WebKit writes to the pasteboard after the key.
void fax_check_copied(const uint8_t *text, size_t len) {
    NSString *want = string(text, len);
    double end = NSProcessInfo.processInfo.systemUptime + 5;
    __block void (^again)(void);
    waiting++;
    again = ^{
        NSString *got = [NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
        BOOL ok = [got containsString:want];
        if (!ok && NSProcessInfo.processInfo.systemUptime < end) return after(0.05, again);
        if (!ok) expect([@"the pasteboard has " stringByAppendingString:want], NO, got);
        waiting--;
        again = nil;
        fax_wake();
    };
    again();
}

void fax_check_mail_keys(void) { [fax_web_view.window makeFirstResponder:fax_web_view]; }

// `FAX_TYPE` has keys for a capture, with spaces between them: `a`, `down`, `cmd-shift-u`. They come before
// the image. The result is the time that they need.
static double type_keys(void) {
    if (!getenv("FAX_TYPE")) return 0;
    NSArray<NSString *> *names = [@(getenv("FAX_TYPE")) componentsSeparatedByString:@" "];
    for (NSString *name in names) {
        NSData *keys = [name dataUsingEncoding:NSUTF8StringEncoding];
        fax_check_press(keys.bytes, keys.length);
    }
    return names.count * 0.15 + 0.6;
}

// The last step played. The image shows the state after a short time.
void fax_check_end(void) {
    static BOOL ended;
    if (!image_path() || ended || getenv("FAX_KEYS")) return;
    ended = YES;
    // The hidden window drops a frame that comes soon after the first three. This text only draws again.
    after(0.5, ^{ fax_post(@"app:draw"); });
    after(1.2 + type_keys(), ^{
        expect(@"macOS gives an image", save_image(), @"no image");
        if (general_changes() != general_count) fprintf(stderr, "note: the general pasteboard changed during the capture\n");
        exit(failed);
    });
}

// The text area of a dialog gets the keys, and Escape closes the dialog.
static void check_area(NSTextView *area) {
    NSString *before = area.string.copy;
    key(@"j", 38);
    after(0.5, ^{
        expect(@"a key types in the text area", area.string.length == before.length + 1, area.string);
        key(@"\e", 53);
        after(0.5, ^{
            expect(@"Escape in the text area closes the dialog", area.isHiddenOrHasHiddenAncestor, @"a text area");
            exit(failed);
        });
    });
}

void fax_web_check_start(void) {
    if (!image_path()) return;
    fax_keep_painting(fax_web_view);
    NSString *text = @"document.body.innerText";
    after(35, ^{ expect(@"the scene ends in time", NO, @"a step that waits"); exit(failed); });
    if (getenv("FAX_KEYS")) after(2.5, ^{
        expect(@"macOS gives an image", save_image(), @"no image");
        NSResponder *first = fax_web_view.window.firstResponder;
        if ([first isKindOfClass:NSTextView.class]) return check_area((NSTextView *)first);
        expect(@"no thread is open at the start", fax_web_view.hidden, @"a web view");
        key(@"j", 38);
        after(1.0, ^{ page(text, ^(NSString *first) {
            expect(@"j opens a thread", !fax_web_view.hidden && first.length > 20, first);
            key(@"j", 38);
            after(1.0, ^{ page(text, ^(NSString *second) {
                expect(@"j opens the next thread", second.length > 20 && ![second isEqualToString:first], second);
                key(@"k", 40);
                after(1.0, ^{ page(text, ^(NSString *back) {
                    expect(@"k goes back", [back isEqualToString:first], back);
                    [fax_web_view.window makeFirstResponder:fax_web_view];
                    key(@"\e", 53);
                    after(0.5, ^{
                        expect(@"Escape in the page closes the thread", fax_web_view.hidden, @"a web view");
                        exit(failed);
                    });
                }); });
            }); });
        }); });
    });
}
