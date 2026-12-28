// The native text view for `area.blood`.
#import "web_mac.h"

@interface FaxArea : NSTextView
@end
@implementation FaxArea
// These keys are for the dialog.
- (void)keyDown:(NSEvent *)event {
    if (event.keyCode == 53 && !self.hasMarkedText) return fax_post(@"app:area-escape");
    [super keyDown:event];
}
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    BOOL enter = event.keyCode == 36 || event.keyCode == 76;
    if (!enter || !(event.modifierFlags & NSEventModifierFlagCommand) || self.window.firstResponder != self)
        return [super performKeyEquivalent:event];
    fax_post(@"app:area-submit");
    return YES;
}
@end

static const CGFloat LINE = 16;
static FaxArea *area;
static NSScrollView *frame_view;

@interface FaxAreaText : NSObject <NSTextViewDelegate>
@end
@implementation FaxAreaText
- (void)textDidChange:(NSNotification *)note {
    [area.layoutManager ensureLayoutForTextContainer:area.textContainer];
    CGFloat height = [area.layoutManager usedRectForTextContainer:area.textContainer].size.height;
    fax_post([NSString stringWithFormat:@"app:area-text/%lu/%@", (unsigned long)MAX(1, lround(height / LINE)), area.string]);
}
@end
static FaxAreaText *watcher;

static void make(NSView *parent) {
    frame_view = [[NSScrollView alloc] initWithFrame:NSZeroRect];
    // The view of Blood is a layer, and a view without one is below it.
    frame_view.wantsLayer = YES;
    frame_view.drawsBackground = NO;
    frame_view.hidden = YES;
    area = [[FaxArea alloc] initWithFrame:NSZeroRect];
    area.drawsBackground = NO;
    area.richText = NO;
    area.importsGraphics = NO;
    area.allowsUndo = YES;
    area.verticallyResizable = YES;
    area.autoresizingMask = NSViewWidthSizable;
    area.maxSize = NSMakeSize(CGFLOAT_MAX, CGFLOAT_MAX);
    area.textContainer.widthTracksTextView = YES;
    area.textContainer.lineFragmentPadding = 0;
    area.textContainerInset = NSZeroSize;
    NSMutableParagraphStyle *lines = [NSMutableParagraphStyle new];
    lines.minimumLineHeight = lines.maximumLineHeight = LINE;
    area.defaultParagraphStyle = lines;
    area.font = [NSFont systemFontOfSize:14];
    watcher = [FaxAreaText new];
    area.delegate = watcher;
    frame_view.documentView = area;
    [parent addSubview:frame_view];
}

// `y` counts from the top of the window.
void fax_area_place(float x, float y, float w, float h, const uint8_t *name, size_t name_n, uint32_t rgb) {
    NSView *parent = fax_web_view.superview;
    if (!parent) return;
    if (!area) make(parent);
    NSRect frame = NSMakeRect(x, parent.flipped ? y : parent.bounds.size.height - y - h, w, h);
    if (!NSEqualRects(frame_view.frame, frame)) {
        frame_view.frame = frame;
        [area setFrameSize:NSMakeSize(w, MAX(h, area.frame.size.height))];
    }
    NSColor *color = [NSColor colorWithSRGBRed:(rgb >> 16 & 255) / 255.0 green:(rgb >> 8 & 255) / 255.0
                                          blue:(rgb & 255) / 255.0 alpha:1];
    if (![area.textColor isEqual:color]) {
        area.textColor = color;
        area.insertionPointColor = color;
        area.typingAttributes = @{ NSFontAttributeName : area.font, NSForegroundColorAttributeName : color,
                                   NSParagraphStyleAttributeName : area.defaultParagraphStyle };
    }
    if (!frame_view.hidden) return;
    frame_view.hidden = NO;
    area.accessibilityLabel = [[NSString alloc] initWithBytes:name length:name_n encoding:NSUTF8StringEncoding];
    [area.window makeFirstResponder:area];
}

void fax_area_set(const uint8_t *text, size_t n) {
    NSString *value = [[NSString alloc] initWithBytes:text length:n encoding:NSUTF8StringEncoding] ?: @"";
    if (!area || area.hasMarkedText || [area.string isEqualToString:value]) return;
    area.string = value;
    [area.textStorage setAttributes:area.typingAttributes range:NSMakeRange(0, area.textStorage.length)];
    [area.undoManager removeAllActionsWithTarget:area.textStorage];
    [watcher textDidChange:nil];
    // AppKit does not draw a window that nobody sees.
    if (fax_in_capture()) [frame_view display];
}

void fax_area_hide(void) {
    if (!frame_view || frame_view.hidden) return;
    frame_view.hidden = YES;
    [area.window makeFirstResponder:fax_web_app_view()];
}
