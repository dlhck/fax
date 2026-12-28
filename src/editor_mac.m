// The `WKWebView` of each message editor: the body of the composer, the reply box and the signature dialog.
// `editor.js` and `editor.css` are the page. `fax.editor` reads its messages.
#import "web_mac.h"

static const char script[] = {
#embed "editor.js"
    , 0};
static const char style[] = {
#embed "editor.css"
    , 0};
static const unsigned char mono[] = {
#embed "../assets/fonts/GeistMono-Regular.ttf"
};

@interface FaxEditor : WKWebView <WKScriptMessageHandler, WKNavigationDelegate>
@property uint32_t slot;
@property BOOL ready, loaded;
@property NSMutableArray<NSString *> *waiting;
@property NSMutableData *still;
@property uint32_t stillWidth, stillHeight;
// The time when the page came into the window.
@property double shown;
- (void)run:(NSString *)source;
@end

// Each account has its own slots.
static NSMutableDictionary<NSNumber *, FaxEditor *> *editors;
// The slot of each message, and its JSON.
static NSMutableArray<NSNumber *> *slots;
static NSMutableArray<NSData *> *messages;

static void tell(uint32_t slot, NSDictionary *message) {
    if (!slots) { slots = [NSMutableArray new]; messages = [NSMutableArray new]; }
    [slots addObject:@(slot)];
    [messages addObject:[NSJSONSerialization dataWithJSONObject:message options:0 error:nil]];
    fax_wake();
}

void fax_editor_files(uint32_t slot, NSArray<NSString *> *paths) { tell(slot, @{@"t" : @"files", @"paths" : paths}); }

static NSString *quoted(NSString *text) {
    NSData *json = [NSJSONSerialization dataWithJSONObject:@[ text ?: @"" ] options:0 error:nil];
    NSString *list = [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding];
    return [list substringWithRange:NSMakeRange(1, list.length - 2)];
}

static NSArray<NSString *> *paths(id<NSDraggingInfo> drag) {
    NSArray<NSURL *> *urls = [drag.draggingPasteboard readObjectsForClasses:@[ NSURL.class ]
                                                                    options:@{NSPasteboardURLReadingFileURLsOnlyKey : @YES}];
    return [urls valueForKey:@"path"] ?: @[];
}

@implementation FaxEditor
- (void)run:(NSString *)source {
    if (!self.ready) return [self.waiting addObject:source];
    [self evaluateJavaScript:source completionHandler:^(id value, NSError *error) {
        if (error && error.code != WKErrorJavaScriptResultTypeIsUnsupported) fprintf(stderr, "editor: script failed: %s\n", error.localizedDescription.UTF8String);
    }];
}

- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    NSData *json = [message.body isKindOfClass:NSString.class] ? [message.body dataUsingEncoding:NSUTF8StringEncoding] : nil;
    NSDictionary *told = json ? [NSJSONSerialization JSONObjectWithData:json options:0 error:nil] : nil;
    if (![told isKindOfClass:NSDictionary.class] || editors[@(self.slot)] != self) return;
    if ([told[@"t"] isEqual:@"ready"]) {
        self.ready = YES;
        NSArray *scripts = self.waiting;
        self.waiting = nil;
        for (NSString *source in scripts) [self run:source];
        fax_wake();
    } else if ([told[@"t"] isEqual:@"key"] && [told[@"key"] isEqual:@"paste"]) {
        [self pasteStyled:YES];
    } else {
        tell(self.slot, told);
    }
}

- (void)pasteStyled:(BOOL)styled {
    NSPasteboard *board = NSPasteboard.generalPasteboard;
    NSString *html = styled ? [board stringForType:NSPasteboardTypeHTML] : nil;
    [self run:[NSString stringWithFormat:@"fax.paste(%@, %@)", quoted(html), quoted([board stringForType:NSPasteboardTypeString])]];
}

- (void)webView:(WKWebView *)view
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
    // The first load is the page. After it, nothing can navigate.
    decide(self.loaded ? WKNavigationActionPolicyCancel : WKNavigationActionPolicyAllow);
    self.loaded = YES;
}

- (BOOL)hasKeys {
    NSResponder *first = self.window.firstResponder;
    return [first isKindOfClass:NSView.class] && [(NSView *)first isDescendantOf:self];
}

// The keys of the app while the page has the keys. The page and the Edit menu take the others.
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    NSEventModifierFlags flags = event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask;
    if (!self.hasKeys || !(flags & NSEventModifierFlagCommand) || flags & NSEventModifierFlagControl) return [super performKeyEquivalent:event];
    BOOL shift = (flags & NSEventModifierFlagShift) != 0;
    NSString *key = event.charactersIgnoringModifiers.lowercaseString;
    if (flags & NSEventModifierFlagOption) {
        if (!shift || ![key isEqualToString:@"v"]) return [super performKeyEquivalent:event];
        [self pasteStyled:NO];
        return YES;
    }
    BOOL enter = [key isEqualToString:@"\r"] || [key isEqualToString:@"\x03"];
    BOOL ours = enter || (shift ? key.length == 1 && [@"abcdflopst" containsString:key] : [key isEqualToString:@"y"]);
    if (!ours) return [super performKeyEquivalent:event];
    if (event.type == NSEventTypeKeyDown) tell(self.slot, @{@"t" : @"command", @"key" : enter ? @"enter" : key, @"shift" : @(shift)});
    return YES;
}

- (void)pasteAsPlainText:(id)sender { [self pasteStyled:NO]; }

// The page undoes a change of the signature first.
- (void)undo:(id)sender { [self run:@"fax.undo()"]; }
- (void)redo:(id)sender { [self run:@"document.execCommand('redo')"]; }

// WebKit would show a dropped file, or put its path into the text. Other drags go to the page.
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)drag {
    return paths(drag).count ? NSDragOperationCopy : [super draggingEntered:drag];
}
- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)drag {
    return paths(drag).count ? NSDragOperationCopy : [super draggingUpdated:drag];
}
- (BOOL)prepareForDragOperation:(id<NSDraggingInfo>)drag {
    return paths(drag).count ? YES : [super prepareForDragOperation:drag];
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)drag {
    NSArray *dropped = paths(drag);
    if (!dropped.count) return [super performDragOperation:drag];
    fax_editor_files(self.slot, dropped);
    return YES;
}
@end

static FaxEditor *editor(uint32_t slot) {
    if (editors[@(slot)] || !fax_web_view) return editors[@(slot)];
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    NSString *bridge = @"window.ipc = { postMessage: (m) => window.webkit.messageHandlers.ipc.postMessage(m) };\n";
    [config.userContentController
        addUserScript:[[WKUserScript alloc] initWithSource:[bridge stringByAppendingString:@(script)]
                                             injectionTime:WKUserScriptInjectionTimeAtDocumentStart
                                          forMainFrameOnly:YES]];
    FaxEditor *view = [[FaxEditor alloc] initWithFrame:NSZeroRect configuration:config];
    view.slot = slot;
    view.waiting = [NSMutableArray new];
    [config.userContentController addScriptMessageHandler:view name:@"ipc"];
    view.navigationDelegate = view;
    [view setValue:@NO forKey:@"drawsBackground"];
    view.hidden = YES;
    [fax_web_view.superview addSubview:view];
    if (!editors) editors = [NSMutableDictionary new];
    editors[@(slot)] = view;
    fax_keep_painting(view);
    view.hidden = YES;
    static NSString *page;
    if (!page) {
        NSString *font = [[NSData dataWithBytesNoCopy:(void *)mono length:sizeof mono freeWhenDone:NO] base64EncodedStringWithOptions:0];
        page = [NSString stringWithFormat:
            @"<!doctype html><html><head><meta charset=\"utf-8\">"
             "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'; font-src data:; img-src data: https:\">"
             "<style>@font-face { font-family: 'Geist Mono'; src: url(data:font/ttf;base64,%@) format('truetype'); }\n%@</style></head>"
             "<body><div id=\"doc\" contenteditable=\"true\" spellcheck=\"true\"></div></body></html>", font, @(style)];
    }
    [view loadHTMLString:page baseURL:nil];
    return view;
}

WKWebView *fax_editor_view(uint32_t slot) { return editors[@(slot)]; }
uint32_t fax_editor_ready(uint32_t slot) { return editors[@(slot)].ready; }
uint32_t fax_editor_loading(void) {
    uint32_t n = 0;
    for (FaxEditor *view in editors.allValues) n += !view.ready;
    return n;
}

// The first script opens the page. The scripts run in their order when it is ready.
void fax_editor_run(uint32_t slot, const uint8_t *source, size_t len) {
    [editor(slot) run:[[NSString alloc] initWithBytes:source length:len encoding:NSUTF8StringEncoding] ?: @""];
}

void fax_editor_blur(void) {
    NSWindow *window = fax_web_view.window;
    for (FaxEditor *view in editors.allValues)
        if (view.hasKeys) [window makeFirstResponder:fax_web_app_view()];
}

void fax_editor_focus(uint32_t slot) {
    FaxEditor *view = editor(slot);
    [view.window makeFirstResponder:view];
}

// Forget the page and the messages that it sent.
void fax_editor_close(uint32_t slot) {
    FaxEditor *view = editors[@(slot)];
    if (!view) return;
    if (view.hasKeys) [view.window makeFirstResponder:fax_web_app_view()];
    [view.configuration.userContentController removeScriptMessageHandlerForName:@"ipc"];
    [view removeFromSuperview];
    editors[@(slot)] = nil;
    for (NSUInteger i = slots.count; i-- > 0;)
        if (slots[i].unsignedIntValue == slot) { [slots removeObjectAtIndex:i]; [messages removeObjectAtIndex:i]; }
}

void fax_editor_place(uint32_t slot, float x, float y, float w, float h) {
    FaxEditor *view = editors[@(slot)];
    NSView *parent = view.superview;
    NSRect frame = NSMakeRect(x, parent.flipped ? y : parent.bounds.size.height - y - h, w, h);
    if (!NSEqualRects(view.frame, frame)) view.frame = frame;
    // Before the page is ready, it has no colors.
    BOOL hidden = !view.ready;
    if (view.hidden == hidden) return;
    view.hidden = hidden;
    view.shown = NSProcessInfo.processInfo.systemUptime;
}

void fax_editor_hide(uint32_t slot) {
    if (editors[@(slot)] && !editors[@(slot)].hidden) editors[@(slot)].hidden = YES;
}

size_t fax_editor_message_size(void) { return messages.firstObject.length; }
uint32_t fax_editor_message_slot(void) { return slots.firstObject.unsignedIntValue; }
void fax_editor_message_take(uint8_t *out, size_t len) {
    [messages.firstObject getBytes:out length:len];
    if (!messages.count) return;
    [messages removeObjectAtIndex:0];
    [slots removeObjectAtIndex:0];
}

static void keep_still(FaxEditor *view) {
    uint32_t w = 0, h = 0;
    view.still = fax_photograph(view, &w, &h);
    view.stillWidth = w;
    view.stillHeight = h;
    fax_wake();
}

// `slot` is an editor. The image is there after a wake. A page that just came needs a moment to be on the screen.
// All others give it at once: after the first frame of a dialog, the photograph has the scrim too.
void fax_editor_take_still(uint32_t slot) {
    FaxEditor *view = editors[@(slot)];
    [view run:@"fax.hold()"];
    double wait = view.shown + 0.15 - NSProcessInfo.processInfo.systemUptime;
    if (wait <= 0) return keep_still(view);
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(wait * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{ keep_still(view); });
}
uint32_t fax_editor_still_width(uint32_t slot) { return editors[@(slot)].still ? editors[@(slot)].stillWidth : 0; }
uint32_t fax_editor_still_height(uint32_t slot) { return editors[@(slot)].still ? editors[@(slot)].stillHeight : 0; }
void fax_editor_still_copy(uint32_t slot, uint8_t *out, size_t len) {
    [editors[@(slot)].still getBytes:out length:len];
    editors[@(slot)].still = nil;
}

// The open panel for attachments. The paths come as a message of `slot`. A capture opens no panel.
void fax_editor_attach(uint32_t slot) {
    if (fax_in_capture()) return;
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.canChooseFiles = YES;
    panel.canChooseDirectories = NO;
    panel.allowsMultipleSelection = YES;
    panel.prompt = @"Attach";
    [panel beginSheetModalForWindow:fax_web_view.window completionHandler:^(NSModalResponse answer) {
        if (answer == NSModalResponseOK) fax_editor_files(slot, [panel.URLs valueForKey:@"path"]);
    }];
}
