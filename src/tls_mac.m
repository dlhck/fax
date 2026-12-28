// One TLS connection for `imap_idle.blood`. Network.framework checks the certificate and the name of
// the host. The calls block, and each connection belongs to one thread.
#import "web_mac.h"
#import <Network/Network.h>

// The callbacks of all connections run on one queue and wake the threads that wait.
static NSCondition *lock;
static BOOL ending;

@interface FaxTls : NSObject
@property nw_connection_t connection;
@property NSMutableData *bytes;
@property BOOL ready, asks, closed, broken, sent;
@end
@implementation FaxTls
@end

static dispatch_queue_t queue(void) {
    static dispatch_queue_t q;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        lock = [NSCondition new];
        q = dispatch_queue_create("fax.tls", DISPATCH_QUEUE_SERIAL);
    });
    return q;
}

// Waits until `done` is true, for at most `seconds`. The caller holds the lock.
static BOOL wait_for(NSTimeInterval seconds, BOOL (^done)(void)) {
    NSDate *end = [NSDate dateWithTimeIntervalSinceNow:seconds];
    while (!done() && !ending && [lock waitUntilDate:end]) {
    }
    return done();
}

static void change(void (^apply)(void)) {
    [lock lock];
    apply();
    [lock broadcast];
    [lock unlock];
}

static FaxTls *of(uint64_t handle) { return (__bridge FaxTls *)(void *)handle; }

void fax_tls_close(uint64_t handle) {
    if (!handle) return;
    nw_connection_cancel(of(handle).connection);
    CFRelease((void *)handle);
}

// 0 when there is no connection.
uint64_t fax_tls_connect(const char *host, size_t host_n, uint32_t port, uint32_t seconds) {
    if (fax_in_capture()) return 0;
    @autoreleasepool {
        dispatch_queue_t on = queue();
        NSString *name = [[NSString alloc] initWithBytes:host length:host_n encoding:NSUTF8StringEncoding];
        nw_endpoint_t endpoint = nw_endpoint_create_host(name.UTF8String, [NSString stringWithFormat:@"%u", port].UTF8String);
        FaxTls *t = [FaxTls new];
        t.bytes = [NSMutableData new];
        t.connection = nw_connection_create(endpoint, nw_parameters_create_secure_tcp(NW_PARAMETERS_DEFAULT_CONFIGURATION, NW_PARAMETERS_DEFAULT_CONFIGURATION));
        nw_connection_set_queue(t.connection, on);
        __weak FaxTls *weak = t;
        nw_connection_set_state_changed_handler(t.connection, ^(nw_connection_state_t state, nw_error_t error) {
            change(^{
                if (state == nw_connection_state_ready) weak.ready = YES;
                // `waiting` is a connection that failed and that tries again when the network changes.
                if (state == nw_connection_state_waiting || state == nw_connection_state_failed) weak.broken = YES;
            });
        });
        nw_connection_start(t.connection);
        [lock lock];
        wait_for(seconds, ^{ return (BOOL)(t.ready || t.broken); });
        BOOL ready = t.ready && !t.broken;
        [lock unlock];
        uint64_t handle = (uint64_t)CFBridgingRetain(t);
        if (ready) return handle;
        fax_tls_close(handle);
        return 0;
    }
}

// The number of bytes, 0 at the end of the connection, -1 after `seconds` without data, or -2 when
// the connection broke.
int64_t fax_tls_read(uint64_t handle, uint8_t *out, size_t n, uint32_t seconds) {
    @autoreleasepool {
        FaxTls *t = of(handle);
        [lock lock];
        // After a timeout, the last request still waits for its data.
        if (!t.asks && !t.closed && !t.broken && t.bytes.length == 0) {
            t.asks = YES;
            nw_connection_receive(t.connection, 1, (uint32_t)n, ^(dispatch_data_t data, nw_content_context_t context, bool last, nw_error_t error) {
                change(^{
                    t.asks = NO;
                    if (data) [t.bytes appendData:(NSData *)data];
                    if (last) t.closed = YES;
                    if (error) t.broken = YES;
                });
            });
        }
        wait_for(seconds, ^{ return (BOOL)(t.bytes.length > 0 || t.closed || t.broken); });
        int64_t result = -1;
        if (t.bytes.length > 0) {
            result = (int64_t)MIN(n, t.bytes.length);
            [t.bytes getBytes:out length:(NSUInteger)result];
            [t.bytes replaceBytesInRange:NSMakeRange(0, (NSUInteger)result) withBytes:NULL length:0];
        } else if (t.broken || ending) result = -2;
        else if (t.closed) result = 0;
        [lock unlock];
        return result;
    }
}

// 1 when all bytes went out in at most `seconds`.
uint32_t fax_tls_write(uint64_t handle, const uint8_t *bytes, size_t n, uint32_t seconds) {
    @autoreleasepool {
        FaxTls *t = of(handle);
        dispatch_data_t data = dispatch_data_create(bytes, n, NULL, DISPATCH_DATA_DESTRUCTOR_DEFAULT);
        [lock lock];
        t.sent = NO;
        nw_connection_send(t.connection, data, NW_CONNECTION_DEFAULT_MESSAGE_CONTEXT, false, ^(nw_error_t error) {
            change(^{
                t.sent = YES;
                if (error) t.broken = YES;
            });
        });
        BOOL sent = wait_for(seconds, ^{ return (BOOL)(t.sent || t.broken); }) && !t.broken;
        [lock unlock];
        return sent;
    }
}

// The app ends: each call returns at once.
void fax_tls_end(void) {
    queue();
    change(^{ ending = YES; });
}
