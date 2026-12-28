// The `WKWebView` that shows the mail. Blood has no web view, so this file puts one in its window.
#import "web_mac.h"
#import <dlfcn.h>

extern void *blood_mac_nswindow(uint64_t host);

WKWebView *fax_web_view;
static NSMutableArray<NSData *> *links;
static double keep_scroll = -1;
// The element that goes to the top of the page that loads.

NSView *fax_web_app_view(void) {
    for (NSView *view in fax_web_view.window.contentView.subviews)
        if ([NSStringFromClass(view.class) isEqualToString:@"UiMetalView"]) return view;
    return nil;
}

@interface FaxWebView : WKWebView
@end
@implementation FaxWebView
// The page has no field, so the keys are for the app. `Cmd` keys such as copy stay here.
- (void)keyDown:(NSEvent *)event {
    if (event.modifierFlags & NSEventModifierFlagCommand) return [super keyDown:event];
    // Blood takes its keys from the event queue, not from `keyDown:`.
    [self.window makeFirstResponder:fax_web_app_view()];
    [NSApp postEvent:event atStart:YES];
}
@end

static NSString *anchor;
// The page is on the screen, and not only loaded.
static BOOL page_shows;
static uint64_t page_number;

// Mail must not leave its page: only the HTML from `fax_web_load` can load.
@interface FaxWebPolicy : NSObject <WKNavigationDelegate>
@end
@implementation FaxWebPolicy
- (void)webView:(WKWebView *)view
    decidePolicyForNavigationAction:(WKNavigationAction *)action
                    decisionHandler:(void (^)(WKNavigationActionPolicy))decide {
    NSURL *url = action.request.URL;
    // The app loads its own page as about:blank. A link to about:blank must not replace that page.
    if (action.navigationType == WKNavigationTypeOther && [url.absoluteString isEqualToString:@"about:blank"]) return decide(WKNavigationActionPolicyAllow);
    decide(WKNavigationActionPolicyCancel);
    if (action.navigationType != WKNavigationTypeLinkActivated) return;
    NSString *scheme = url.scheme.lowercaseString;
    if ([scheme isEqualToString:@"fax"] || [scheme isEqualToString:@"fax-attachment"]) {
        fax_post(url.absoluteString);
    } else if (!fax_in_capture() && [@[ @"http", @"https", @"mailto" ] containsObject:scheme ?: @""]) {
        [NSWorkspace.sharedWorkspace openURL:url];
    }
}
- (void)webView:(WKWebView *)view didCommitNavigation:(WKNavigation *)navigation {
    uint64_t number = page_number;
    // The snapshot is ready when WebKit painted the page.
    [view takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *image, NSError *error) {
        if (number == page_number) page_shows = YES;
    }];
}
- (void)webView:(WKWebView *)view didFinishNavigation:(WKNavigation *)navigation {
    if (anchor.length)
        [view evaluateJavaScript:[NSString stringWithFormat:@"document.getElementById('%@')?.scrollIntoView()", anchor] completionHandler:nil];
    else if (keep_scroll > 0)
        [view evaluateJavaScript:[NSString stringWithFormat:@"scrollTo(0, %f)", keep_scroll] completionHandler:nil];
    keep_scroll = -1;
    anchor = nil;
}
@end

// Gives a text to the window loop, which takes it with `fax_web_link_take`. A page can send `fax:` and
// `fax-attachment:` links only, so `app:` is for the native parts of the app.
void fax_post(NSString *link) {
    if (!links) links = [NSMutableArray new];
    [links addObject:[link dataUsingEncoding:NSUTF8StringEncoding]];
    fax_wake();
}

static FaxWebPolicy *policy;

void fax_web_force_look(uint32_t dark) {
    NSApplication.sharedApplication.appearance =
        [NSAppearance appearanceNamed:dark ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
}

// 1 when macOS shows dark windows.
uint32_t fax_web_dark(void) {
    NSAppearance *look = NSApplication.sharedApplication.effectiveAppearance;
    return [[look bestMatchFromAppearancesWithNames:@[ NSAppearanceNameAqua, NSAppearanceNameDarkAqua ]]
        isEqualToString:NSAppearanceNameDarkAqua];
}

// Returns 0 when the window is not there yet. The web view stays hidden until `fax_web_place`.
uint64_t fax_web_attach(uint64_t host) {
    NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
    if (!window) return 0;
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    config.defaultWebpagePreferences.allowsContentJavaScript = NO;
    fax_web_view = [[FaxWebView alloc] initWithFrame:NSZeroRect configuration:config];
    // The pane shows until the page has its colors, so there is no white flash.
    [fax_web_view setValue:@NO forKey:@"drawsBackground"];
    fax_web_view.wantsLayer = YES;
    fax_web_view.layer.cornerRadius = 11;
    fax_web_view.layer.maskedCorners = kCALayerMaxXMinYCorner | kCALayerMaxXMaxYCorner;
    fax_web_view.layer.masksToBounds = YES;
    fax_web_view.hidden = YES;
    policy = [FaxWebPolicy new];
    fax_web_view.navigationDelegate = policy;
    [window.contentView addSubview:fax_web_view];
    fax_web_check_start();
    return 1;
}

// `y` counts from the top of the window.
void fax_web_place(float x, float y, float w, float h) {
    NSView *parent = fax_web_view.superview;
    NSRect frame = NSMakeRect(x, parent.flipped ? y : parent.bounds.size.height - y - h, w, h);
    // A part of a pixel at an edge shows what is below the page.
    frame = [parent backingAlignedRect:frame options:NSAlignAllEdgesNearest];
    if (!NSEqualRects(fax_web_view.frame, frame)) fax_web_view.frame = frame;
    fax_web_view.hidden = NO;
}

void fax_web_hide(void) {
    if (fax_web_view.hidden) return;
    // Another native view, such as the text area of a dialog, keeps the keys.
    NSResponder *first = fax_web_view.window.firstResponder;
    BOOL mine = [first isKindOfClass:NSView.class] && [(NSView *)first isDescendantOf:fax_web_view];
    fax_web_view.hidden = YES;
    if (mine) [fax_web_view.window makeFirstResponder:fax_web_app_view()];
}

void fax_web_load(const uint8_t *html, size_t len, uint32_t keep) {
    NSString *text = [[NSString alloc] initWithBytes:html length:len encoding:NSUTF8StringEncoding] ?: @"";
    page_number++;
    page_shows = NO;
    if (!keep) {
        keep_scroll = -1;
        [fax_web_view loadHTMLString:text baseURL:nil];
        return;
    }
    [fax_web_view evaluateJavaScript:@"scrollY" completionHandler:^(id y, NSError *error) {
        keep_scroll = [y doubleValue];
        [fax_web_view loadHTMLString:text baseURL:nil];
    }];
}

// Only a scene waits for the page.
uint32_t fax_web_drawn(void) { return !fax_in_capture() || page_shows; }

// An id is a part of a script, so it has only the characters of a message id.
void fax_web_anchor(const uint8_t *id, size_t len) {
    NSString *text = [[NSString alloc] initWithBytes:id length:len encoding:NSUTF8StringEncoding];
    BOOL plain = text && [text rangeOfString:@"^[A-Za-z0-9_-]+$" options:NSRegularExpressionSearch].location == 0;
    anchor = plain ? text : nil;
}

size_t fax_web_link_size(void) { return links.firstObject.length; }

void fax_web_link_take(uint8_t *out, size_t len) {
    [links.firstObject getBytes:out length:len];
    if (links.count) [links removeObjectAtIndex:0];
}

static NSMutableData *still;
static uint32_t still_w, still_h;

// The picture of the window as the window server shows it. macOS gives a process its own windows without a
// permission. The SDK hides this function because it is deprecated, so look it up while the app runs.
CGImageRef fax_window_image(NSWindow *window) {
    CGImageRef (*grab)(CGRect, uint32_t, uint32_t, uint32_t) = dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
    return grab && window ? grab(CGRectNull, 1 << 3, (uint32_t)window.windowNumber, 1 << 0 | 1 << 3) : NULL;
}

static NSMutableData *pixels_of(CGImageRef cg, uint32_t *w, uint32_t *h) {
    *w = (uint32_t)CGImageGetWidth(cg);
    *h = (uint32_t)CGImageGetHeight(cg);
    NSMutableData *pixels = [NSMutableData dataWithLength:(size_t)*w * *h * 4];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef to = CGBitmapContextCreate(pixels.mutableBytes, *w, *h, 8, *w * 4, space, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGContextDrawImage(to, CGRectMake(0, 0, *w, *h), cg);
    CGContextRelease(to);
    CGColorSpaceRelease(space);
    return pixels;
}

// The pixels of `view`, 4 bytes each, or `nil`. The snapshot of WebKit does not have the filter that
// makes a page dark, so this is a part of the window.
NSMutableData *fax_photograph(NSView *view, uint32_t *w, uint32_t *h) {
    NSWindow *window = view.window;
    CGImageRef all = fax_window_image(window);
    if (!all) return nil;
    CGFloat scale = CGImageGetWidth(all) / window.frame.size.width, tall = window.frame.size.height;
    NSRect in = [view convertRect:view.bounds toView:nil];
    // `CGImageCreateWithImageInRect` rounds to the outside, where the image shows what is below the page.
    CGFloat left = round(in.origin.x * scale), right = round(NSMaxX(in) * scale);
    CGFloat top = round((tall - NSMaxY(in)) * scale), bottom = round((tall - in.origin.y) * scale);
    CGImageRef part = CGImageCreateWithImageInRect(all, CGRectMake(left, top, right - left, bottom - top));
    CGImageRelease(all);
    if (!part) return nil;
    NSMutableData *pixels = pixels_of(part, w, h);
    CGImageRelease(part);
    return pixels;
}

static void keep_still(NSMutableData *pixels) {
    // Without an image, one clear pixel hides the page.
    if (!pixels) still_w = still_h = 1;
    still = pixels ?: [NSMutableData dataWithLength:4];
    fax_wake();
}

// An image of the page takes its place while a dialog shows. The call comes before the first frame of the
// dialog: after it, the photograph has the scrim too.
void fax_web_take_still(void) {
    still = nil;
    if (page_shows) return keep_still(fax_photograph(fax_web_view, &still_w, &still_h));
    [fax_web_view takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *image, NSError *error) {
        CGImageRef cg = [image CGImageForProposedRect:NULL context:nil hints:nil];
        keep_still(cg ? pixels_of(cg, &still_w, &still_h) : nil);
    }];
}
uint32_t fax_web_still_width(void) { return still ? still_w : 0; }
uint32_t fax_web_still_height(void) { return still ? still_h : 0; }
void fax_web_still_copy(uint8_t *out, size_t len) {
    [still getBytes:out length:len];
    still = nil;
}
