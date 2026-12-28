#pragma once
#import <WebKit/WebKit.h>

// The web view with the mail. `NULL` before `fax_web_attach`.
extern WKWebView *fax_web_view;
// The view of Blood that gets the keys.
NSView *fax_web_app_view(void);
// The app draws an image or runs checks: it never takes the focus and opens nothing.
BOOL fax_in_capture(void);
void fax_web_check_start(void);
// In a capture, WebKit paints the view although its window is outside all displays.
void fax_keep_painting(WKWebView *view);
// The window as macOS shows it, or `NULL`. The caller releases it.
CGImageRef fax_window_image(NSWindow *window);
// The pixels of `view` as macOS shows it, 4 bytes each, or `nil`.
NSMutableData *fax_photograph(NSView *view, uint32_t *w, uint32_t *h);
// The page of an editor (`editor_mac.m`), or `nil`.
WKWebView *fax_editor_view(uint32_t slot);
uint32_t fax_editor_ready(uint32_t slot);
// The user chose or dropped these files for an editor.
void fax_editor_files(uint32_t slot, NSArray<NSString *> *paths);
// The number of pages that load.
uint32_t fax_editor_loading(void);
// Wakes the window loop (`os_mac.m`).
void fax_wake(void);
// Gives a text to the window loop: `fax.native.take` reads it.
void fax_post(NSString *link);
