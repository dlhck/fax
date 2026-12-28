// Notifications, the badge of the Dock icon, the sounds and the active window, for `notify.blood`.
// `UNUserNotificationCenter` stops a process without a bundle identifier, so without one nothing
// here calls it. A capture shows nothing and plays nothing.
#import "web_mac.h"
#import <UserNotifications/UserNotifications.h>

static BOOL available(void) { return !fax_in_capture() && NSBundle.mainBundle.bundleIdentifier != nil; }
static UNUserNotificationCenter *center(void) { return UNUserNotificationCenter.currentNotificationCenter; }
static NSString *text(const uint8_t *bytes, size_t n) {
    return [[NSString alloc] initWithBytes:bytes length:n encoding:NSUTF8StringEncoding] ?: @"";
}

// Only the main thread uses these.
static NSMutableArray<NSData *> *clicks;
static int32_t blocked = -1;

@interface FaxNotifications : NSObject <UNUserNotificationCenterDelegate>
@end
@implementation FaxNotifications
- (void)userNotificationCenter:(UNUserNotificationCenter *)c didReceiveNotificationResponse:(UNNotificationResponse *)response
         withCompletionHandler:(void (^)(void))done {
    NSData *identifier = [response.notification.request.identifier dataUsingEncoding:NSUTF8StringEncoding];
    dispatch_async(dispatch_get_main_queue(), ^{
        [clicks addObject:identifier];
        [NSApp activateIgnoringOtherApps:YES];
        [fax_web_view.window makeKeyAndOrderFront:nil];
        fax_wake();
        done();
    });
}
@end

// Call it when the window is there.
void fax_notify_start(void) {
    clicks = [NSMutableArray new];
    for (NSNotificationName name in @[ NSWindowDidBecomeKeyNotification, NSWindowDidResignKeyNotification ])
        [NSNotificationCenter.defaultCenter addObserverForName:name object:fax_web_view.window queue:nil
                                                    usingBlock:^(NSNotification *n) { fax_wake(); }];
    static FaxNotifications *delegate;
    if (!available()) return;
    delegate = [FaxNotifications new];
    center().delegate = delegate;
}

uint32_t fax_window_active(void) { return !fax_in_capture() && fax_web_view.window.isKeyWindow; }

// The first time, macOS asks the user. Later, it answers at once.
static void allowed(void (^then)(void)) {
    [center() requestAuthorizationWithOptions:UNAuthorizationOptionAlert | UNAuthorizationOptionSound | UNAuthorizationOptionBadge
                            completionHandler:^(BOOL granted, NSError *error) {
        if (granted) dispatch_async(dispatch_get_main_queue(), then);
    }];
}

void fax_notify_post(const uint8_t *identifier, size_t identifier_n, const uint8_t *title, size_t title_n,
                     const uint8_t *address, size_t address_n, const uint8_t *body, size_t body_n, uint32_t sound) {
    if (!available()) return;
    UNMutableNotificationContent *content = [UNMutableNotificationContent new];
    content.title = text(title, title_n);
    content.subtitle = text(address, address_n);
    content.body = text(body, body_n);
    if (sound) content.sound = UNNotificationSound.defaultSound;
    // A new notification with the same identifier replaces the old one.
    UNNotificationRequest *request = [UNNotificationRequest requestWithIdentifier:text(identifier, identifier_n) content:content trigger:nil];
    allowed(^{ [center() addNotificationRequest:request withCompletionHandler:nil]; });
}

// 0 removes the badge. Fax asks for the permission at the first other count.
void fax_notify_badge(uint64_t count) {
    static uint64_t latest;
    static BOOL asked;
    latest = count;
    if (!available() || (!asked && count == 0)) return;
    asked = YES;
    allowed(^{ [center() setBadgeCount:(NSInteger)latest withCompletionHandler:nil]; });
}

void fax_notify_ask_blocked(void) {
    if (!available()) return;
    [center() getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
        int32_t answer = settings.authorizationStatus == UNAuthorizationStatusDenied;
        dispatch_async(dispatch_get_main_queue(), ^{
            blocked = answer;
            fax_wake();
        });
    }];
}
// 1 when macOS blocks the notifications, 0 when not, -1 without a new answer.
int32_t fax_notify_blocked(void) {
    int32_t answer = blocked;
    blocked = -1;
    return answer;
}

size_t fax_notify_click_size(void) { return clicks.firstObject.length; }
void fax_notify_click_take(uint8_t *out, size_t n) {
    [clicks.firstObject getBytes:out length:n];
    if (clicks.count) [clicks removeObjectAtIndex:0];
}

void fax_notify_play(const uint8_t *name, size_t n) {
    if (!fax_in_capture()) [[NSSound soundNamed:text(name, n)] play];
}

void fax_notify_open_settings(void) {
    if (fax_in_capture()) return;
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@"x-apple.systempreferences:com.apple.Notifications-Settings.extension"]];
}

// While `on` is 1, macOS does not slow down the timers of the app. The Mac can still sleep.
void fax_notify_activity(uint32_t on) {
    static id activity;
    if (fax_in_capture() || (on != 0) == (activity != nil)) return;
    if (on) {
        activity = [NSProcessInfo.processInfo beginActivityWithOptions:NSActivityUserInitiatedAllowingIdleSystemSleep
                                                                reason:@"Fax checks for new mail"];
    } else {
        [NSProcessInfo.processInfo endActivity:activity];
        activity = nil;
    }
}
