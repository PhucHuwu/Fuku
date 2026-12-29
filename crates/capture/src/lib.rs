//! A picture of what the window shows, made by the web view itself. So it has no other windows in it, and needs no
//! permission to record the screen.

use std::{sync::mpsc, time::Duration};

use tauri::{WebviewWindow, webview::PlatformWebview};

const PATIENCE: Duration = Duration::from_secs(10);
const FAILED: &str = "Không chụp được màn hình. Hãy thử lại.";

type Tell = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;

/// The window as PNG. Must not be called on the main thread, which does the work.
pub fn capture(window: &WebviewWindow) -> Result<Vec<u8>, String> {
    let (sender, receiver) = mpsc::channel();
    let tell: Tell = Box::new(move |picture| {
        let _ = sender.send(picture);
    });
    window
        .with_webview(move |view| begin(&view, tell))
        .map_err(|_| FAILED)?;
    let picture = receiver.recv_timeout(PATIENCE).ok().flatten();
    picture.ok_or_else(|| FAILED.into())
}

#[cfg(target_os = "linux")]
fn begin(view: &PlatformWebview, tell: Tell) {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt, gio::Cancellable};
    view.inner().snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        None::<&Cancellable>,
        move |surface| {
            let mut data = Vec::new();
            let written = surface.is_ok_and(|surface| surface.write_to_png(&mut data).is_ok());
            tell(written.then_some(data));
        },
    );
}

#[cfg(windows)]
fn begin(view: &PlatformWebview, tell: Tell) {
    use std::sync::{Arc, Mutex};

    use webview2_com::{
        CapturePreviewCompletedHandler,
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
    };
    use windows::Win32::UI::Shell::SHCreateMemStream;

    // Either the handler or the end of this function tells, whichever knows first.
    let tell = Arc::new(Mutex::new(Some(tell)));
    let once = |tell: &Mutex<Option<Tell>>, picture| {
        if let Some(tell) = tell.lock().ok().and_then(|mut tell| tell.take()) {
            tell(picture);
        }
    };
    // SAFETY: this runs on the thread of the web view, and the handler holds its own reference to the stream.
    let begun = unsafe {
        (|| {
            let core = view.controller().CoreWebView2().ok()?;
            let stream = SHCreateMemStream(None)?;
            let (written, later) = (stream.clone(), Arc::clone(&tell));
            let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                once(&later, result.ok().and_then(|()| content(&written)));
                Ok(())
            }));
            core.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            )
            .ok()
        })()
    };
    if begun.is_none() {
        once(&tell, None);
    }
}

#[cfg(windows)]
fn content(stream: &windows::Win32::System::Com::IStream) -> Option<Vec<u8>> {
    use windows::Win32::System::Com::{STREAM_SEEK_END, STREAM_SEEK_SET};

    // SAFETY: the buffer is as long as the stream is told it is.
    unsafe {
        let mut length = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length)).ok()?;
        stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let size = u32::try_from(length).ok()?;
        let mut data = vec![0; size as usize];
        let mut read = 0;
        stream
            .Read(data.as_mut_ptr().cast(), size, Some(&mut read))
            .ok()
            .ok()?;
        (read == size && size > 0).then_some(data)
    }
}

#[cfg(target_os = "macos")]
fn begin(view: &PlatformWebview, tell: Tell) {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2_app_kit::NSImage;
    use objc2_foundation::NSError;
    use objc2_web_kit::WKWebView;

    let tell = Cell::new(Some(tell));
    let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
        // SAFETY: the web view passes an image that lives as long as this call, or nothing.
        let picture = unsafe { image.as_ref() }.and_then(png);
        if let Some(tell) = tell.take() {
            tell(picture);
        }
    });
    // SAFETY: Tauri runs this on the main thread and passes the web view of the window, which it keeps alive meanwhile.
    unsafe {
        let view: &WKWebView = &*view.inner().cast();
        view.takeSnapshotWithConfiguration_completionHandler(None, &done);
    }
}

#[cfg(target_os = "macos")]
fn png(image: &objc2_app_kit::NSImage) -> Option<Vec<u8>> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::NSDictionary;

    let pixels = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
    // SAFETY: without properties, there is none of a wrong type.
    let data = unsafe {
        pixels.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(data.to_vec())
}
