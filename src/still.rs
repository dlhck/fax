//! A web view that GPUI content can cover. The native view draws above all GPUI content,
//! so it hides while a dialog or a menu is over it. An image of the page takes its place,
//! so that the page does not go blank behind the dialog.

use std::ffi::c_void;
use std::sync::Arc;

use gpui_kit::*;
use gpui_webview::WebView;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;

use crate::theme::palette;

struct Image {
    data: Arc<RenderImage>,
    size: Size<Pixels>,
    /// The page had the dark colors.
    dark: bool,
    /// The key of `cover`.
    key: SharedString,
}

pub struct Still {
    web: Entity<WebView>,
    image: Option<Image>,
}

impl Still {
    pub fn new(web: Entity<WebView>) -> Self {
        Self { web, image: None }
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        if !self.web.read(cx).visible() {
            self.web.update(cx, |web, _| web.show());
            self.clear(cx);
        }
    }

    /// Hide the page, and show nothing in its place.
    pub fn hide(&mut self, cx: &mut Context<Self>) {
        if self.web.read(cx).visible() {
            self.web.update(cx, |web, _| web.hide());
        }
        self.clear(cx);
    }

    /// Hide the page, and show its image in its place. A page that is hidden stays as it is.
    /// `key` names the content of the page: an image of other content goes.
    pub fn cover(&mut self, key: SharedString, window: &Window, cx: &mut Context<Self>) {
        let web = self.web.read(cx);
        if !web.visible() {
            if self.image.as_ref().is_some_and(|image| image.key != key) {
                self.clear(cx);
            }
            return;
        }
        let bounds = web.bounds();
        let data = photograph(web.raw(), bounds, window.scale_factor());
        let dark = palette(cx).is_dark();
        self.web.update(cx, |web, _| web.hide());
        self.image = data.map(|data| Image { data, size: bounds.size, dark, key });
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        if let Some(image) = self.image.take() {
            // Not in a frame that still paints the image.
            cx.defer(move |cx| cx.drop_image(image.data, None));
            cx.notify();
        }
    }
}

impl Render for Still {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = palette(cx).is_dark();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(self.web.clone())
            .children(self.image.as_ref().filter(|image| image.dark == dark).map(|image| {
                img(image.data.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(image.size.width)
                    .h(image.size.height)
            }))
    }
}

#[repr(C)]
struct CGRect([f64; 4]);

/// The part `bounds` of the window of `webview`, as the window server shows it now. macOS
/// gives a process its own windows without the Screen Recording permission. The snapshot
/// of WebKit does not have the layer that makes a page dark (`DARK_FILTER` in `theme.rs`).
///
/// The function is deprecated, so Fax looks it up while it runs. Without it, the page is
/// blank behind a dialog.
fn photograph(webview: &wry::WebView, bounds: Bounds<Pixels>, scale: f32) -> Option<Arc<RenderImage>> {
    use wry::WebViewExtMacOS as _;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGImageCreateWithImageInRect(image: *mut c_void, rect: CGRect) -> *mut c_void;
        fn CGImageRelease(image: *mut c_void);
    }
    type CreateImage = unsafe extern "C" fn(CGRect, u32, u32, u32) -> *mut c_void;
    /// `kCGWindowListOptionIncludingWindow`.
    const ONE_WINDOW: u32 = 1 << 3;
    /// `kCGWindowImageBoundsIgnoreFraming | kCGWindowImageBestResolution`: no shadow, and
    /// all pixels.
    const PIXELS: u32 = 1 | 1 << 3;

    let view = webview.webview();
    let view: *const AnyObject = Retained::as_ptr(&view).cast();
    // SAFETY: AppKit and Core Graphics calls on the live view and its window, on the main
    // thread. Null results are checked. The function has this type since macOS 10.5.
    unsafe {
        let create = libc::dlsym(libc::RTLD_DEFAULT, c"CGWindowListCreateImage".as_ptr());
        if create.is_null() {
            return None;
        }
        let create: CreateImage = std::mem::transmute(create);
        let window: *mut AnyObject = msg_send![view, window];
        if window.is_null() {
            return None;
        }
        let number: isize = msg_send![window, windowNumber];
        // `CGRectNull`: the bounds of the window.
        let all = CGRect([f64::INFINITY, f64::INFINITY, 0., 0.]);
        let image = create(all, ONE_WINDOW, number as u32, PIXELS);
        if image.is_null() {
            return None;
        }
        let part = [bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height];
        let part = CGRect(part.map(|side| f64::from(f32::from(side) * scale)));
        let page = CGImageCreateWithImageInRect(image, part);
        CGImageRelease(image);
        if page.is_null() {
            return None;
        }
        let data = pixels(page);
        CGImageRelease(page);
        data
    }
}

/// The pixels of a `CGImage`, as GPUI needs them: BGRA.
///
/// # Safety
/// `picture` is a live `CGImage`.
unsafe fn pixels(picture: *mut c_void) -> Option<Arc<RenderImage>> {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGColorSpaceSRGB: *const c_void;
        fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
        fn CGColorSpaceRelease(space: *mut c_void);
        fn CGImageGetWidth(image: *mut c_void) -> usize;
        fn CGImageGetHeight(image: *mut c_void) -> usize;
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits: usize,
            row: usize,
            space: *mut c_void,
            info: u32,
        ) -> *mut c_void;
        fn CGContextDrawImage(context: *mut c_void, rect: CGRect, image: *mut c_void);
        fn CGContextRelease(context: *mut c_void);
    }
    /// `kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little`: BGRA.
    const BGRA: u32 = 2 | 2 << 12;

    // SAFETY: Core Graphics calls on a live image. Null results are checked, and the
    // context ends before its buffer.
    unsafe {
        let (width, height) = (CGImageGetWidth(picture), CGImageGetHeight(picture));
        let mut data = vec![0u8; width * height * 4];
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let context = CGBitmapContextCreate(data.as_mut_ptr().cast(), width, height, 8, width * 4, space, BGRA);
        CGColorSpaceRelease(space);
        if context.is_null() {
            return None;
        }
        CGContextDrawImage(context, CGRect([0., 0., width as f64, height as f64]), picture);
        CGContextRelease(context);
        let buffer = image::RgbaImage::from_raw(width as u32, height as u32, data)?;
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
    }
}
