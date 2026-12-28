// HTTPS, the browser and the keychain for `os.blood`.
#import "web_mac.h"
#import <Security/Security.h>

@interface FaxAnswer : NSObject
@property NSInteger status;
@property NSData *note;
@property NSData *body;
@end
@implementation FaxAnswer
@end

static NSString *text(const uint8_t *bytes, size_t length) {
    return [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding] ?: @"";
}

static NSURLSession *session(void) {
    static NSURLSession *shared;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSURLSessionConfiguration *config = NSURLSessionConfiguration.ephemeralSessionConfiguration;
        config.HTTPCookieStorage = nil;
        config.URLCache = nil;
        config.HTTPMaximumConnectionsPerHost = 8;
        shared = [NSURLSession sessionWithConfiguration:config];
    });
    return shared;
}

static NSMutableURLRequest *request_of(NSURL *target, NSString *method, NSString *headers, NSData *body, uint32_t timeout_s) {
    NSMutableURLRequest *request = [NSMutableURLRequest requestWithURL:target];
    request.HTTPMethod = method;
    request.timeoutInterval = timeout_s;
    for (NSString *line in [headers componentsSeparatedByString:@"\n"]) {
        NSRange colon = [line rangeOfString:@": "];
        if (colon.location == NSNotFound) continue;
        [request setValue:[line substringFromIndex:NSMaxRange(colon)]
            forHTTPHeaderField:[line substringToIndex:colon.location]];
    }
    if (body.length > 0) request.HTTPBody = body;
    return request;
}

// The domain and the code only. The text of an error can have the address.
static NSData *cause_of(NSError *error) {
    return [[NSString stringWithFormat:@"%@ %ld", error.domain, (long)error.code] dataUsingEncoding:NSUTF8StringEncoding];
}

// A token never goes over a connection without TLS.
static BOOL is_https(NSURL *url) { return [url.scheme.lowercaseString isEqualToString:@"https"]; }

// Collects an answer of at most `max` bytes.
@interface FaxLimit : NSObject <NSURLSessionDataDelegate>
@property uint64_t max;
@property BOOL redirects;
@property FaxAnswer *answer;
@property NSMutableData *body;
@property dispatch_semaphore_t done;
@end
@implementation FaxLimit
- (void)URLSession:(NSURLSession *)s task:(NSURLSessionTask *)task willPerformHTTPRedirection:(NSHTTPURLResponse *)response
        newRequest:(NSURLRequest *)request completionHandler:(void (^)(NSURLRequest *))go {
    go(self.redirects && is_https(request.URL) ? request : nil);
}
- (void)URLSession:(NSURLSession *)s dataTask:(NSURLSessionDataTask *)task didReceiveData:(NSData *)data {
    if (self.body.length + data.length > self.max) {
        self.answer.note = [@"The answer is too large" dataUsingEncoding:NSUTF8StringEncoding];
        return [task cancel];
    }
    [self.body appendData:data];
}
- (void)URLSession:(NSURLSession *)s task:(NSURLSessionTask *)task didCompleteWithError:(NSError *)error {
    if (error) self.answer.note = self.answer.note ?: cause_of(error);
    else {
        self.answer.status = ((NSHTTPURLResponse *)task.response).statusCode;
        self.answer.body = self.body;
    }
    dispatch_semaphore_signal(self.done);
}
@end

// As `fax_http_send`, with a limit for the size of the answer.
uint64_t fax_http_limited(const uint8_t *method, size_t method_n, const uint8_t *url, size_t url_n,
                          const uint8_t *headers, size_t headers_n, const uint8_t *body, size_t body_n,
                          uint32_t timeout_s, uint64_t max, uint32_t redirects) {
    @autoreleasepool {
        FaxLimit *limit = [FaxLimit new];
        limit.max = max;
        limit.redirects = redirects != 0;
        limit.answer = [FaxAnswer new];
        limit.body = [NSMutableData new];
        limit.done = dispatch_semaphore_create(0);
        NSURL *target = [NSURL URLWithString:text(url, url_n)];
        if (!is_https(target)) {
            limit.answer.note = [@"The address is not https" dataUsingEncoding:NSUTF8StringEncoding];
            return (uint64_t)CFBridgingRetain(limit.answer);
        }
        NSURLSession *own = [NSURLSession sessionWithConfiguration:session().configuration delegate:limit delegateQueue:nil];
        [[own dataTaskWithRequest:request_of(target, text(method, method_n), text(headers, headers_n),
                                             [NSData dataWithBytes:body length:body_n], timeout_s)] resume];
        dispatch_semaphore_wait(limit.done, DISPATCH_TIME_FOREVER);
        [own finishTasksAndInvalidate];
        return (uint64_t)CFBridgingRetain(limit.answer);
    }
}

// Blocks the calling thread. `headers` has one `Name: value` on each line. The result holds the
// answer until `fax_http_free`.
uint64_t fax_http_send(const uint8_t *method, size_t method_n, const uint8_t *url, size_t url_n,
                       const uint8_t *headers, size_t headers_n, const uint8_t *body, size_t body_n,
                       uint32_t timeout_s) {
    @autoreleasepool {
        FaxAnswer *answer = [FaxAnswer new];
        NSURL *target = [NSURL URLWithString:text(url, url_n)];
        if (!is_https(target)) {
            answer.note = [@"The address is not https" dataUsingEncoding:NSUTF8StringEncoding];
            return (uint64_t)CFBridgingRetain(answer);
        }
        NSURLRequest *request = request_of(target, text(method, method_n), text(headers, headers_n),
                                           [NSData dataWithBytes:body length:body_n], timeout_s);
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        [[session() dataTaskWithRequest:request
                      completionHandler:^(NSData *data, NSURLResponse *response, NSError *error) {
            if (error || ![response isKindOfClass:NSHTTPURLResponse.class]) {
                answer.note = cause_of(error);
            } else {
                NSHTTPURLResponse *http = (NSHTTPURLResponse *)response;
                answer.status = http.statusCode;
                answer.note = [[http valueForHTTPHeaderField:@"Retry-After"] dataUsingEncoding:NSUTF8StringEncoding];
                answer.body = data;
            }
            dispatch_semaphore_signal(done);
        }] resume];
        dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
        return (uint64_t)CFBridgingRetain(answer);
    }
}

static FaxAnswer *answer_of(uint64_t handle) { return (__bridge FaxAnswer *)(void *)handle; }
static NSData *part_of(uint64_t handle, uint32_t part) {
    return part == 0 ? answer_of(handle).note : answer_of(handle).body;
}
int32_t fax_http_status(uint64_t handle) { return (int32_t)answer_of(handle).status; }
size_t fax_http_size(uint64_t handle, uint32_t part) { return part_of(handle, part).length; }
void fax_http_copy(uint64_t handle, uint32_t part, uint8_t *out, size_t n) {
    [part_of(handle, part) getBytes:out length:n];
}
void fax_http_free(uint64_t handle) { CFRelease((void *)handle); }

// Only a page of the web: a mail or a setup file must not start another app. In a capture, the
// browser would take the focus.
void fax_copy_text(const uint8_t *text, size_t len) {
    if (fax_in_capture()) return;
    [NSPasteboard.generalPasteboard clearContents];
    [NSPasteboard.generalPasteboard setString:[[NSString alloc] initWithBytes:text length:len encoding:NSUTF8StringEncoding] ?: @""
                                      forType:NSPasteboardTypeString];
}

static NSData *pasted;

// The text stays here until `fax_paste_copy`, because the pasteboard can change between the calls.
uint64_t fax_paste_size(void) {
    pasted = fax_in_capture() ? nil : [[NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString] dataUsingEncoding:NSUTF8StringEncoding];
    return pasted.length;
}

void fax_paste_copy(uint8_t *out, size_t cap) {
    [pasted getBytes:out length:MIN(cap, pasted.length)];
    pasted = nil;
}

// The system font with digits of one width, as `fax.draw.font` has it.
float fax_text_width(const uint8_t *bytes, size_t n, float pt, uint32_t weight) {
    NSFont *font = [NSFont monospacedDigitSystemFontOfSize:pt weight:weight == 2 ? NSFontWeightSemibold : weight == 1 ? NSFontWeightMedium : NSFontWeightRegular];
    return (float)[text(bytes, n) sizeWithAttributes:@{ NSFontAttributeName : font }].width;
}

void fax_open_url(const uint8_t *url, size_t n) {
    NSURL *target = [NSURL URLWithString:text(url, n)];
    if (fax_in_capture() || ![@[ @"https", @"http" ] containsObject:target.scheme.lowercaseString ?: @""]) return;
    dispatch_async(dispatch_get_main_queue(), ^{ [NSWorkspace.sharedWorkspace openURL:target]; });
}

// Fax 0.12.0 and older use the same names, so the sign-in stays after an update.
static NSMutableDictionary *query(const uint8_t *name, size_t n) {
    return [@{
        (id)kSecClass : (id)kSecClassGenericPassword,
        (id)kSecAttrService : @"fax",
        (id)kSecAttrAccount : text(name, n),
    } mutableCopy];
}

static NSData *secret(const uint8_t *name, size_t n) {
    NSMutableDictionary *q = query(name, n);
    q[(id)kSecReturnData] = @YES;
    CFTypeRef found = NULL;
    if (SecItemCopyMatching((__bridge CFDictionaryRef)q, &found) != errSecSuccess) return nil;
    return CFBridgingRelease(found);
}

int64_t fax_secret_size(const uint8_t *name, size_t n) {
    NSData *data = secret(name, n);
    return data ? (int64_t)data.length : -1;
}
void fax_secret_copy(const uint8_t *name, size_t n, uint8_t *out, size_t out_n) {
    [secret(name, n) getBytes:out length:out_n];
}
int32_t fax_secret_set(const uint8_t *name, size_t n, const uint8_t *value, size_t value_n) {
    NSData *data = [NSData dataWithBytes:value length:value_n];
    OSStatus status = SecItemUpdate((__bridge CFDictionaryRef)query(name, n),
                                    (__bridge CFDictionaryRef)@{(id)kSecValueData : data});
    if (status == errSecItemNotFound) {
        NSMutableDictionary *q = query(name, n);
        q[(id)kSecValueData] = data;
        status = SecItemAdd((__bridge CFDictionaryRef)q, NULL);
    }
    return status;
}
int32_t fax_secret_delete(const uint8_t *name, size_t n) {
    OSStatus status = SecItemDelete((__bridge CFDictionaryRef)query(name, n));
    return status == errSecItemNotFound ? 0 : status;
}

// ---- the wake pipe of the window loop ----

#include <fcntl.h>
#include <unistd.h>

static int wake_fds[2] = {-1, -1};

/// The end that the window loop watches, or -1. The first call must be on the main thread, before
/// the first worker starts.
int32_t fax_wake_fd(void) {
    if (wake_fds[0] < 0 && pipe(wake_fds) == 0) {
        for (int i = 0; i < 2; i++) {
            fcntl(wake_fds[i], F_SETFL, O_NONBLOCK);
            fcntl(wake_fds[i], F_SETFD, FD_CLOEXEC);
        }
    }
    return wake_fds[0];
}

/// A full pipe already wakes the loop, so a failed write is no error.
void fax_wake(void) {
    char one = 1;
    (void)!write(wake_fds[1], &one, 1);
}

void fax_wake_drain(void) {
    char bytes[256];
    while (read(wake_fds[0], bytes, sizeof bytes) > 0) {
    }
}
