// The menus "Fax" and "Edit" in the menu bar, and the `fax://` links that macOS gives to the app.
#import "web_mac.h"

@interface FaxMenu : NSObject
@end
@implementation FaxMenu
- (void)about:(id)sender { [NSApp orderFrontStandardAboutPanel:nil]; }
- (void)updates:(id)sender { fax_post(@"app:menu-updates"); }
- (void)feedback:(id)sender { fax_post(@"app:menu-feedback"); }
- (void)settings:(id)sender { fax_post(@"app:menu-settings"); }
- (void)open:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    NSString *url = [event paramDescriptorForKeyword:keyDirectObject].stringValue;
    // The bundle of the port has its own scheme, so the links of the Rust app stay with that app.
    if ([url hasPrefix:@"fax-blood:"]) url = [@"fax:" stringByAppendingString:[url substringFromIndex:10]];
    if (url) fax_post([@"app:open/" stringByAppendingString:url]);
}
// Finder opens a setup file with the app. As in the Rust app, the first file counts.
- (void)files:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    NSAppleEventDescriptor *list = [event paramDescriptorForKeyword:keyDirectObject];
    NSAppleEventDescriptor *first = list.descriptorType == typeAEList ? [list descriptorAtIndex:1] : list;
    NSURL *file = [first coerceToDescriptorType:typeFileURL].fileURLValue;
    if (file) fax_post([@"app:open/" stringByAppendingString:file.absoluteString]);
}
- (void)takeFiles:(NSNotification *)note {
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:self andSelector:@selector(files:reply:)
                                                   forEventClass:kCoreEventClass andEventID:kAEOpenDocuments];
}
@end

static FaxMenu *target;

// Call it before the first window opens, so that the link that starts the app arrives too.
void fax_links_install(void) {
    if (fax_in_capture()) return;
    target = [FaxMenu new];
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:target andSelector:@selector(open:reply:)
                                                   forEventClass:kInternetEventClass andEventID:kAEGetURL];
    // AppKit sets its own handler for files while it starts.
    [NSNotificationCenter.defaultCenter addObserver:target selector:@selector(takeFiles:) name:NSApplicationWillFinishLaunchingNotification object:nil];
}

// The Rust app and this app use the same files and the same outbox. Two that run at the same time
// could send a message twice.
static BOOL is_other(NSRunningApplication *app) {
    return app.processIdentifier != getpid() && [@[ @"io.github.dlhck.fax", @"io.github.dlhck.fax.blood" ] containsObject:app.bundleIdentifier ?: @""];
}

/// 0 when another Fax runs: the user reads why, and this app must stop. When another Fax starts
/// later, this app quits.
int32_t fax_alone(void) {
    for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
        if (!is_other(app)) continue;
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        [NSApp activateIgnoringOtherApps:YES];
        NSAlert *alert = [NSAlert new];
        alert.messageText = @"Fax is already open";
        alert.informativeText = @"Both apps use the same mail and the same outbox, so only one can run. Quit the other Fax, then open this one again.";
        [alert addButtonWithTitle:@"OK"];
        [alert runModal];
        return 0;
    }
    [NSWorkspace.sharedWorkspace.notificationCenter addObserverForName:NSWorkspaceDidLaunchApplicationNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *note) {
        if (is_other(note.userInfo[NSWorkspaceApplicationKey])) [NSApp terminate:nil];
    }];
    return 1;
}

void fax_built_client(void) {
    for (NSString *part in @[ @"ID", @"Secret" ]) {
        NSString *value = [NSBundle.mainBundle objectForInfoDictionaryKey:[@"FaxGoogleClient" stringByAppendingString:part]];
        if ([value isKindOfClass:NSString.class]) setenv([@"FAX_BUILD_CLIENT_" stringByAppendingString:part.uppercaseString].UTF8String, value.UTF8String, 1);
    }
}

// Blood makes its menus with the first window. The items "Hide", "Quit" and those of "Edit" stay,
// because Blood knows them. Fax has no menus "View" and "Window".
int32_t fax_menu_set(NSMenu *bar) {
    if (bar.numberOfItems < 2) return 0;
    if (!target) target = [FaxMenu new];
    while (bar.numberOfItems > 2) [bar removeItemAtIndex:2];
    NSMenu *app = [bar itemAtIndex:0].submenu, *edit = [bar itemAtIndex:1].submenu;
    NSMenuItem *(^item)(NSString *, SEL, NSString *) = ^(NSString *title, SEL action, NSString *key) {
        NSMenuItem *new = [[NSMenuItem alloc] initWithTitle:title action:action keyEquivalent:key];
        new.target = target;
        return new;
    };
    NSArray<NSMenuItem *> *items = @[
        item(@"About Fax", @selector(about:), @""),
        item(@"Check for Updates…", @selector(updates:), @"U"),
        item(@"Send Feedback…", @selector(feedback:), @"I"),
        NSMenuItem.separatorItem,
        item(@"Settings…", @selector(settings:), @","),
        NSMenuItem.separatorItem,
    ];
    [items enumerateObjectsUsingBlock:^(NSMenuItem *new, NSUInteger at, BOOL *stop) { [app insertItem:new atIndex:(NSInteger)at]; }];
    items[1].keyEquivalentModifierMask = items[2].keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagShift;
    // The first responder does it: the web view of the editor or a text view.
    NSMenuItem *plain = [[NSMenuItem alloc] initWithTitle:@"Paste and Match Style" action:@selector(pasteAsPlainText:) keyEquivalent:@"V"];
    plain.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagShift | NSEventModifierFlagOption;
    [edit insertItem:plain atIndex:[edit indexOfItemWithTitle:@"Paste"] + 1];
    return 1;
}

void fax_menu_install(void) {
    if (!fax_in_capture()) fax_menu_set(NSApp.mainMenu);
}

// The folder of the share extension in the App Group. The result is the size of the path, or 0 in a
// build without the extension.
uint32_t fax_shares(uint8_t *out, size_t size) {
    NSString *group = [NSBundle.mainBundle objectForInfoDictionaryKey:@"FaxShareGroup"];
    if (fax_in_capture() || ![group isKindOfClass:NSString.class]) return 0;
    NSURL *place = [NSFileManager.defaultManager containerURLForSecurityApplicationGroupIdentifier:group];
    NSData *path = [[place URLByAppendingPathComponent:@"Shares"].path dataUsingEncoding:NSUTF8StringEncoding];
    if (!path || path.length > size) return 0;
    [path getBytes:out length:path.length];
    return (uint32_t)path.length;
}
