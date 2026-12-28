// Decodes an image file for `picture.blood`.
#import <AppKit/AppKit.h>

int32_t fax_picture_draw(const uint8_t *file, size_t n, uint32_t w, uint32_t h, uint8_t *out, size_t out_n) {
    NSImage *image = [[NSImage alloc] initWithData:[NSData dataWithBytes:file length:n]];
    if (!image || image.size.width <= 0 || image.size.height <= 0 || out_n < (size_t)w * h * 4) return 0;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef to = CGBitmapContextCreate(out, w, h, 8, (size_t)w * 4, space, kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    if (!to) return 0;
    CGContextSetRGBFillColor(to, 1, 1, 1, 1);
    CGContextFillRect(to, CGRectMake(0, 0, w, h));
    CGFloat scale = MIN(w / image.size.width, h / image.size.height);
    NSSize size = NSMakeSize(image.size.width * scale, image.size.height * scale);
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:to flipped:NO];
    [image drawInRect:NSMakeRect((w - size.width) / 2, (h - size.height) / 2, size.width, size.height)
             fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1];
    [NSGraphicsContext restoreGraphicsState];
    CGContextRelease(to);
    return 1;
}
