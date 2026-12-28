// Small functions of macOS for `native.blood`.
#import "web_mac.h"
#import <sys/stat.h>
#import <sys/xattr.h>

int64_t fax_macos_part(uint32_t index) {
    NSOperatingSystemVersion v = NSProcessInfo.processInfo.operatingSystemVersion;
    return index == 0 ? v.majorVersion : index == 1 ? v.minorVersion : v.patchVersion;
}

static NSString *string(const uint8_t *text, size_t n) {
    return [[NSString alloc] initWithBytes:text length:n encoding:NSUTF8StringEncoding] ?: @"";
}

int32_t fax_path_writable(const uint8_t *path, size_t n) {
    return access(string(path, n).fileSystemRepresentation, W_OK) == 0;
}

// A link is not followed: its own owner counts.
int32_t fax_path_own(const uint8_t *path, size_t n) {
    struct stat info;
    return lstat(string(path, n).fileSystemRepresentation, &info) == 0 && info.st_uid == getuid();
}

int32_t fax_command_down(void) {
    return !fax_in_capture() && (NSEvent.modifierFlags & NSEventModifierFlagCommand) != 0;
}

// Flags, time, agent and event id, as Safari writes them.
int32_t fax_quarantine(const uint8_t *path, size_t n) {
    char value[32];
    int size = snprintf(value, sizeof value, "0083;%08lx;Fax;", time(NULL));
    return setxattr(string(path, n).fileSystemRepresentation, "com.apple.quarantine", value, (size_t)size, 0, 0) == 0;
}

int32_t fax_open_file(const uint8_t *path, size_t n, int32_t reveal) {
    if (fax_in_capture()) return 0;
    NSURL *file = [NSURL fileURLWithPath:string(path, n)];
    if (!reveal) return [NSWorkspace.sharedWorkspace openURL:file];
    [NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:@[ file ]];
    return 1;
}

// The tile of a logo: a square image of `size` bytes, that is, 64 pixels wide. Many logos are dark on
// a transparent ground, so the ground is white. The size of the image does not change its shape.
int32_t fax_tile(const uint8_t *file, size_t n, uint8_t *pixels, size_t size) {
    const size_t side = 64;
    NSImage *image = [[NSImage alloc] initWithData:[NSData dataWithBytes:file length:n]];
    if (!image.valid || size != side * side * 4 || image.size.width <= 0 || image.size.height <= 0) return 0;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef to = CGBitmapContextCreate(pixels, side, side, 8, side * 4, space, kCGImageAlphaPremultipliedLast);
    CGColorSpaceRelease(space);
    CGPathRef shape = CGPathCreateWithRoundedRect(CGRectMake(0, 0, side, side), side / 4.0, side / 4.0, NULL);
    CGContextAddPath(to, shape);
    CGContextClip(to);
    CGPathRelease(shape);
    CGContextSetRGBFillColor(to, 1, 1, 1, 1);
    CGContextFillRect(to, CGRectMake(0, 0, side, side));
    CGFloat scale = MIN(side / image.size.width, side / image.size.height);
    CGFloat w = image.size.width * scale, h = image.size.height * scale;
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:to flipped:NO];
    NSGraphicsContext.currentContext.imageInterpolation = NSImageInterpolationHigh;
    [image drawInRect:NSMakeRect((side - w) / 2, (side - h) / 2, w, h)];
    [NSGraphicsContext restoreGraphicsState];
    CGContextRelease(to);
    // Blood takes colors that are not multiplied with the alpha.
    for (size_t i = 0; i < size; i += 4) {
        uint8_t a = pixels[i + 3];
        for (size_t c = 0; a && c < 3; c++) pixels[i + c] = (uint8_t)(pixels[i + c] * 255 / a);
    }
    return 1;
}
