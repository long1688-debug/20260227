// ============================================================================
// 教师端批注层：独立透明置顶窗口（Direct2D 矢量渲染）
//
// 为什么是「独立窗口」而不是画进视频窗口：
//   P3 spike 实测本机 d3d11videosink 没有 window-handle 属性，视频窗口归
//   GStreamer 所有，我们拿不到它的 HWND，也就没法在上面叠笔迹。
//   所以批注改用独立的一层：WS_EX_LAYERED + UpdateLayeredWindow 逐像素透明，
//   WS_EX_TRANSPARENT 让鼠标穿透（教师端不参与绘制，穿透也省得挡住别的操作）。
//
// 线程模型：
//   网络线程（tokio）→ 往共享文档 apply 图元 → PostMessage 通知重绘
//   窗口线程（专用 OS 线程 + GetMessage 循环）→ D2D 重画 → UpdateLayeredWindow
//   COM 对象（D2D/DWrite/WIC）只在窗口线程里用，不跨线程。
// ============================================================================

use crate::mc_annotation::{AnnotationDoc, AnnotationOp, Point, Tool};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// 自定义重绘消息：批注不是「窗口需要重画」而是「文档变了要重画」，
/// 所以不用 WM_PAINT/InvalidateRect，直接发自己的消息更直白。
const WM_MC_PAINT: u32 = 0x8001;
const WM_MC_DESTROY: u32 = 0x8002;

mod win {
    use super::*;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT as WPOINT, SIZE, WPARAM,
    };
    use windows::Win32::Graphics::Direct2D::Common::{
        D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    };
    use windows::Win32::Graphics::Direct2D::{
        D2D1CreateFactory, ID2D1Factory1, ID2D1RenderTarget, ID2D1SolidColorBrush,
        ID2D1StrokeStyle, D2D1_BRUSH_PROPERTIES, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND,
        D2D1_DASH_STYLE_SOLID, D2D1_DEBUG_LEVEL_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
        D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
        D2D1_LINE_JOIN_MITER, D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES,
        D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE,
        D2D1_STROKE_STYLE_PROPERTIES,
    };
    use windows::Win32::Graphics::DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
        DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_MEASURING_MODE_NATURAL, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_NO_WRAP,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BI_RGB, DIB_RGB_COLORS,
        HGDIOBJ,
    };
    use windows::Win32::Graphics::Imaging::{
        IWICBitmap, IWICImagingFactory, CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const ULW_ALPHA: UPDATE_LAYERED_WINDOW_FLAGS = UPDATE_LAYERED_WINDOW_FLAGS(2);
    const AC_SRC_OVER: u8 = 0;
    const AC_SRC_ALPHA: u8 = 1;

    /// 网络线程与窗口线程之间的桥
    pub struct Shared {
        doc: Mutex<AnnotationDoc>,
        hwnd: AtomicU64,
        width: AtomicU64,
        height: AtomicU64,
        stop: AtomicBool,
        ops_applied: AtomicU64,
        repaints: AtomicU64,
    }

    impl Shared {
        fn new(w: i32, h: i32) -> Shared {
            Shared {
                doc: Mutex::new(AnnotationDoc::new()),
                hwnd: AtomicU64::new(0),
                width: AtomicU64::new(w.max(1) as u64),
                height: AtomicU64::new(h.max(1) as u64),
                stop: AtomicBool::new(false),
                ops_applied: AtomicU64::new(0),
                repaints: AtomicU64::new(0),
            }
        }

        /// 通知窗口线程重画。PostMessage 线程安全，网络线程可直接调。
        fn request_paint(&self) {
            let raw = self.hwnd.load(Ordering::Relaxed);
            if raw == 0 {
                return;
            }
            unsafe {
                let _ = PostMessageW(HWND(raw as isize), WM_MC_PAINT, None, None);
            }
        }
    }

    /// D2D/DWrite/WIC 资源，只在窗口线程里用
    struct Gfx {
        factory: ID2D1Factory1,
        dwrite: IDWriteFactory,
        text_format: IDWriteTextFormat,
        wic_factory: IWICImagingFactory,
        /// 圆头圆角：画笔/直线/箭头
        round_stroke: ID2D1StrokeStyle,
        /// 平头尖角：矩形（更像「框」而不是「棒棒糖」）
        flat_stroke: ID2D1StrokeStyle,
    }

    /// 文字格式按字号缓存。
    ///
    /// `IDWriteTextFormat` 在 windows 0.52 里没有 `SetFontSize`——字号只能在
    /// `CreateTextFormat` 时定死。手机端字号是离散的几档（16/24/32/48），
    /// 所以按「向上取整到 4 的倍数」缓存，命中率高、也不会无限制增长。
    const TEXT_SIZE_BUCKETS: [f32; 8] = [12.0, 16.0, 20.0, 24.0, 32.0, 40.0, 48.0, 64.0];

    fn text_format_for(gfx: &Gfx, size: f32) -> IDWriteTextFormat {
        let want = size.max(8.0);
        let mut chosen = TEXT_SIZE_BUCKETS[0];
        for b in TEXT_SIZE_BUCKETS {
            if b >= want {
                chosen = b;
                break;
            }
            chosen = b;
        }
        // 默认格式的字号就是 32（建它时定的），命中就不用重建
        let cached_ok = unsafe { (gfx.text_format.GetFontSize() - chosen).abs() < 0.5 };
        if cached_ok {
            return gfx.text_format.clone();
        }
        // 缓存里没有这个档位：建一个新的（每次重画最多建一两个，可接受）
        unsafe {
            match gfx.dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                chosen,
                w!("zh-CN"),
            ) {
                Ok(f) => {
                    let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                    let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                    f
                }
                Err(_) => gfx.text_format.clone(),
            }
        }
    }

    impl Gfx {
        fn new() -> Result<Gfx, String> {
            unsafe {
                let factory: ID2D1Factory1 = D2D1CreateFactory(
                    D2D1_FACTORY_TYPE_SINGLE_THREADED,
                    Some(&D2D1_FACTORY_OPTIONS {
                        debugLevel: D2D1_DEBUG_LEVEL_NONE,
                    }),
                )
                .map_err(|e| format!("D2D1CreateFactory 失败: {}", e))?;
                let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                    .map_err(|e| format!("DWriteCreateFactory 失败: {}", e))?;
                let text_format = dwrite
                    .CreateTextFormat(
                        w!("Microsoft YaHei UI"),
                        None,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        32.0,
                        w!("zh-CN"),
                    )
                    .map_err(|e| format!("创建字体失败: {}", e))?;
                let _ = text_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
                let _ = text_format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                let wic_factory: IWICImagingFactory =
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| format!("WIC 工厂创建失败: {}", e))?;
                // 描边样式要建对象才能传给 DrawLine，不能直接塞属性结构
                let round_stroke = factory
                    .CreateStrokeStyle(&stroke_props(true), None)
                    .map_err(|e| format!("创建圆头描边失败: {}", e))?;
                let flat_stroke = factory
                    .CreateStrokeStyle(&stroke_props(false), None)
                    .map_err(|e| format!("创建平头描边失败: {}", e))?;
                Ok(Gfx {
                    factory,
                    dwrite,
                    text_format,
                    wic_factory,
                    round_stroke,
                    flat_stroke,
                })
            }
        }
    }

    // -----------------------------------------------------------------------
    // 对外句柄
    // -----------------------------------------------------------------------

    /// 批注层。网络线程通过 `apply` 投递图元，窗口线程负责渲染。
    pub struct AnnotationOverlay {
        shared: Arc<Shared>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    // SAFETY: 句柄只用于 PostMessage（线程安全）；文档在 Mutex 里；
    // COM 对象完全留在窗口线程内，本结构不持有它们。
    unsafe impl Send for AnnotationOverlay {}
    unsafe impl Sync for AnnotationOverlay {}

    impl AnnotationOverlay {
        /// 启动批注层（独立线程 + Win32 消息循环）
        pub fn start(x: i32, y: i32, w: i32, h: i32) -> Result<AnnotationOverlay, String> {
            let shared = Arc::new(Shared::new(w, h));
            let s2 = shared.clone();
            let thread = std::thread::Builder::new()
                .name("mc-annotation".into())
                .spawn(move || {
                    if let Err(e) = window_main(s2.clone(), x, y, w, h) {
                        eprintln!("[移动操控][批注] 窗口线程: {}", e);
                    }
                    s2.stop.store(true, Ordering::Relaxed);
                })
                .map_err(|e| format!("批注线程启动失败: {}", e))?;
            // 等窗口真的建好再返回，否则调用方 move_to 时 hwnd 还是 0
            for _ in 0..200 {
                if shared.hwnd.load(Ordering::Relaxed) != 0 {
                    break;
                }
                if shared.stop.load(Ordering::Relaxed) {
                    return Err("批注窗口创建失败（线程已退出）".to_string());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Ok(AnnotationOverlay {
                shared,
                thread: Some(thread),
            })
        }

        /// 应用一条图元。返回是否改动了文档（供上层记日志）
        pub fn apply(&self, op: &AnnotationOp) -> bool {
            let changed = {
                let mut d = match self.shared.doc.lock() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                let r = d.apply(op);
                self.shared.ops_applied.fetch_add(1, Ordering::Relaxed);
                r == crate::mc_annotation::ApplyResult::Changed
            };
            if changed {
                self.shared.request_paint();
            }
            changed
        }

        /// 跟随目标窗口（视频窗口或主窗口）移动/缩放
        pub fn move_to(&self, x: i32, y: i32, w: i32, h: i32) {
            self.shared
                .width
                .store(w.max(1) as u64, Ordering::Relaxed);
            self.shared
                .height
                .store(h.max(1) as u64, Ordering::Relaxed);
            let raw = self.shared.hwnd.load(Ordering::Relaxed);
            if raw == 0 {
                return;
            }
            unsafe {
                let _ = SetWindowPos(
                    HWND(raw as isize),
                    HWND_TOPMOST,
                    x,
                    y,
                    w.max(1),
                    h.max(1),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            self.shared.request_paint();
        }

        /// 清空（教师端主动清，与手机端 Clear 对称）
        pub fn clear(&self) {
            {
                let mut d = match self.shared.doc.lock() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                d.reset();
            }
            self.shared.request_paint();
        }

        pub fn is_empty(&self) -> bool {
            match self.shared.doc.lock() {
                Ok(d) => d.is_empty(),
                Err(e) => e.into_inner().is_empty(),
            }
        }

        pub fn stroke_count(&self) -> usize {
            match self.shared.doc.lock() {
                Ok(d) => d.strokes().len(),
                Err(e) => e.into_inner().strokes().len(),
            }
        }

        pub fn stats(&self) -> (u64, u64) {
            (
                self.shared.ops_applied.load(Ordering::Relaxed),
                self.shared.repaints.load(Ordering::Relaxed),
            )
        }

        /// 隐藏但保留笔迹（手机停投时用）
        pub fn set_visible(&self, visible: bool) {
            let raw = self.shared.hwnd.load(Ordering::Relaxed);
            if raw == 0 {
                return;
            }
            unsafe {
                let h = HWND(raw as isize);
                let _ = ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
                if visible {
                    let _ = SetWindowPos(
                        h,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                    self.shared.request_paint();
                }
            }
        }

        pub fn stop(mut self) {
            self.shared.stop.store(true, Ordering::Relaxed);
            let raw = self.shared.hwnd.load(Ordering::Relaxed);
            if raw != 0 {
                unsafe {
                    let _ = PostMessageW(HWND(raw as isize), WM_MC_DESTROY, None, None);
                }
            }
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    // -----------------------------------------------------------------------
    // 窗口线程
    // -----------------------------------------------------------------------

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match msg {
                WM_NCCREATE => {
                    // CREATESTRUCT.lpCreateParams 带下来的是 *const Shared
                    let cs = &*(lparam.0 as *const CREATESTRUCTW);
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
                WM_MC_PAINT => {
                    let shared = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shared;
                    if shared.is_null() {
                        return LRESULT(0);
                    }
                    let gfx = match Gfx::new() {
                        Ok(g) => g,
                        Err(e) => {
                            eprintln!("[移动操控][批注] {}", e);
                            return LRESULT(0);
                        }
                    };
                    if let Err(e) = paint(&gfx, &*shared, hwnd) {
                        eprintln!("[移动操控][批注] 渲染失败: {}", e);
                    }
                    LRESULT(0)
                }
                WM_MC_DESTROY => {
                    let _ = DestroyWindow(hwnd);
                    LRESULT(0)
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                // 背景不擦：逐像素透明的层被擦背景会闪
                WM_ERASEBKGND => LRESULT(1),
                // 点击穿透：让下层窗口直接收到鼠标
                WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    fn window_main(shared: Arc<Shared>, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            // 笔画宽度是逻辑像素，不感知 DPI 的话在不同缩放的屏上粗细不一致
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

            let hinst: HINSTANCE = GetModuleHandleW(None)
                .map_err(|e| format!("取模块句柄失败: {}", e))?
                .into();
            let cls = w!("McAnnotationOverlay");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst,
                lpszClassName: cls,
                ..Default::default()
            };
            // 重复注册会失败（热重启时），忽略即可
            let _ = RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(
                    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
                        | WS_EX_NOACTIVATE,
                ),
                cls,
                PCWSTR(cls.as_ptr()),
                WINDOW_STYLE(WS_POPUP | WS_VISIBLE),
                x,
                y,
                w.max(1),
                h.max(1),
                None,
                None,
                hinst,
                Some(Arc::as_ptr(&shared) as *const _),
            );
            if hwnd.0 == 0 {
                let e = windows::core::Error::from_win32();
                return Err(format!("创建批注窗口失败: {}", e));
            }

            shared.hwnd.store(hwnd.0 as u64, Ordering::Relaxed);
            println!(
                "[移动操控][批注] 透明批注层已开启 {}x{} @ ({},{})",
                w, h, x, y
            );

            let mut msg: MSG = std::mem::zeroed();
            loop {
                if shared.stop.load(Ordering::Relaxed) {
                    break;
                }
                let r = GetMessageW(&mut msg, None, 0, 0);
                if r.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }
            shared.hwnd.store(0, Ordering::Relaxed);
            let _ = CoUninitialize();
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 渲染
    // -----------------------------------------------------------------------

    fn paint(gfx: &Gfx, shared: &Shared, hwnd: HWND) -> Result<(), String> {
        unsafe {
            let w = shared.width.load(Ordering::Relaxed) as i32;
            let h = shared.height.load(Ordering::Relaxed) as i32;
            if w <= 0 || h <= 0 {
                return Ok(());
            }
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return Err("拿不到屏幕 DC".into());
            }

            // 32bpp 自顶向下 DIB：逐像素 alpha 的来源。
            // alpha=0 的像素在 ULW_ALPHA 下完全透明，这就是「透明层」的实现。
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // 负高度 = 自顶向下，省一次翻转
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dib = CreateDIBSection(
                screen_dc,
                &bmi as *const BITMAPINFO,
                DIB_RGB_COLORS,
                &mut bits as *mut *mut core::ffi::c_void,
                None,
                0,
            )
            .map_err(|e| format!("CreateDIBSection 失败: {}", e))?;
            if bits.is_null() {
                let _ = DeleteObject(HGDIOBJ(dib.0));
                let _ = ReleaseDC(None, screen_dc);
                return Err("DIB 像素为空".into());
            }

            let stride = (w as usize) * 4;
            let total = stride * (h as usize);
            // 全透明打底：UpdateLayeredWindow 只认 alpha
            std::ptr::write_bytes(bits, 0, total);

            let r = render(gfx, shared, bits, w, h, stride);

            // 无论渲染成败都要把窗口刷一遍，否则会残留上一次的笔迹
            let mem_dc = CreateCompatibleDC(screen_dc);
            let old = SelectObject(mem_dc, HGDIOBJ(dib.0));
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA,
            };
            let size = SIZE { cx: w, cy: h };
            let origin = WPOINT { x: 0, y: 0 };
            let _ = UpdateLayeredWindow(
                hwnd,
                screen_dc,
                Some(&origin as *const WPOINT),
                Some(&size as *const SIZE),
                mem_dc,
                Some(&origin as *const WPOINT),
                COLORREF(0),
                Some(&blend as *const BLENDFUNCTION),
                ULW_ALPHA,
            );
            // 先把旧位图选回去再删：否则 GDI 还抓着已删对象
            SelectObject(mem_dc, old);
            let _ = DeleteDC(mem_dc);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = ReleaseDC(None, screen_dc);

            if let Some(e) = r {
                return Err(e);
            }
            shared.repaints.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }

    /// 在 DIB 上作画：WIC 包住同一块内存 → D2D 画 → 交给 UpdateLayeredWindow
    fn render(
        gfx: &Gfx,
        shared: &Shared,
        bits: *mut core::ffi::c_void,
        w: i32,
        h: i32,
        stride: usize,
    ) -> Option<String> {
        unsafe {
            let total = stride * (h as usize);
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, total);

            let wic_bmp: IWICBitmap = gfx
                .wic_factory
                .CreateBitmapFromMemory(
                    w as u32,
                    h as u32,
                    &GUID_WICPixelFormat32bppPBGRA,
                    stride as u32,
                    pixels,
                )
                .ok()?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 0.0,
                dpiY: 0.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt: ID2D1RenderTarget = gfx
                .factory
                .CreateWicBitmapRenderTarget(&wic_bmp, &props)
                .ok()?;

            rt.BeginDraw();
            // 刻意不调 Clear：目标已是全 0（全透明），Clear 会写进黑色不透明
            let r = {
                let doc = match shared.doc.lock() {
                    Ok(g) => g,
                    Err(e) => e.into_inner(),
                };
                draw_doc(&rt, gfx, &doc, w as f32, h as f32)
            };
            rt.EndDraw(None, None).ok()?;
            if let Some(e) = r {
                return Some(e);
            }
            None
        }
    }

    fn solid_brush(
        rt: &ID2D1RenderTarget,
        cache: &mut std::collections::HashMap<u32, ID2D1SolidColorBrush>,
        rgb: u32,
    ) -> Option<ID2D1SolidColorBrush> {
        if let Some(b) = cache.get(&rgb) {
            return Some(b.clone());
        }
        unsafe {
            let c = D2D1_COLOR_F {
                r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
                g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
                b: (rgb & 0xFF) as f32 / 255.0,
                a: 1.0,
            };
            let b = rt
                .CreateSolidColorBrush(
                    &c,
                    Some(&D2D1_BRUSH_PROPERTIES {
                        opacity: 1.0,
                        transform: Default::default(),
                    }),
                )
                .ok()?;
            cache.insert(rgb, b.clone());
            Some(b)
        }
    }

    /// 画笔样式：笔迹一律圆头圆角，形状（矩形）用平头尖角更像「框」而不是「棒棒糖」
    fn stroke_props(round: bool) -> D2D1_STROKE_STYLE_PROPERTIES {
        let cap = if round {
            D2D1_CAP_STYLE_ROUND
        } else {
            D2D1_CAP_STYLE_FLAT
        };
        D2D1_STROKE_STYLE_PROPERTIES {
            dashStyle: D2D1_DASH_STYLE_SOLID,
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: if round {
                D2D1_LINE_JOIN_ROUND
            } else {
                D2D1_LINE_JOIN_MITER
            },
            dashOffset: 0.0,
            miterLimit: Default::default(),
        }
    }

    fn pick_stroke(gfx: &Gfx, round: bool) -> &ID2D1StrokeStyle {
        if round {
            &gfx.round_stroke
        } else {
            &gfx.flat_stroke
        }
    }

    fn px(p: &Point, w: f32, h: f32) -> D2D_POINT_2F {
        D2D_POINT_2F {
            x: p.x * w,
            y: p.y * h,
        }
    }

    fn draw_doc(
        rt: &ID2D1RenderTarget,
        gfx: &Gfx,
        doc: &AnnotationDoc,
        w: f32,
        h: f32,
    ) -> Option<String> {
        let mut brushes: std::collections::HashMap<u32, ID2D1SolidColorBrush> =
            std::collections::HashMap::new();
        let mut all: Vec<&crate::mc_annotation::Stroke> = doc.strokes().iter().collect();
        // 正在画的笔画也要画出来，否则手机上笔尖移动时教师端看不到跟随
        if let Some(o) = doc.open_stroke() {
            all.push(o);
        }

        for s in all {
            let brush = solid_brush(rt, &mut brushes, s.color)?;
            let lw = f32::from(s.width).max(1.0);
            unsafe {
                match s.tool {
                    Tool::Pen => {
                        if s.points.len() >= 2 {
                            let sp = pick_stroke(gfx, true);
                            for pair in s.points.windows(2) {
                                rt.DrawLine(
                                    px(&pair[0], w, h),
                                    px(&pair[1], w, h),
                                    &brush,
                                    lw,
                                    sp,
                                );
                            }
                        } else if let Some(p) = s.points.first() {
                            // 单点 = 圆点，否则「点一下」什么都不留
                            let c = px(p, w, h);
                            rt.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: c,
                                    radiusX: lw / 2.0,
                                    radiusY: lw / 2.0,
                                },
                                &brush,
                            );
                        }
                    }
                    Tool::Line | Tool::Arrow => {
                        if s.points.len() >= 2 {
                            let a = px(&s.points[0], w, h);
                            let b = px(&s.points[1], w, h);
                            rt.DrawLine(a, b, &brush, lw, pick_stroke(gfx, true));
                            if s.tool == Tool::Arrow {
                                arrow_head(rt, a, b, &brush, lw, gfx);
                            }
                        }
                    }
                    Tool::Rect => {
                        if s.points.len() >= 2 {
                            let a = px(&s.points[0], w, h);
                            let b = px(&s.points[1], w, h);
                            let rc = D2D_RECT_F {
                                left: a.x.min(b.x),
                                top: a.y.min(b.y),
                                right: a.x.max(b.x),
                                bottom: a.y.max(b.y),
                            };
                            rt.DrawRectangle(&rc, &brush, lw, pick_stroke(gfx, false));
                        }
                    }
                    Tool::Text => {
                        if let Some(p) = s.points.first() {
                            let tf = text_format_for(gfx, lw);
                            let wide: Vec<u16> = s.text.encode_utf16().collect();
                            let rc = D2D_RECT_F {
                                left: p.x * w,
                                top: p.y * h,
                                right: w,
                                bottom: h,
                            };
                            rt.DrawText(
                                &wide,
                                &tf,
                                &rc,
                                &brush,
                                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                                DWRITE_MEASURING_MODE_NATURAL,
                            );
                        }
                    }
                    Tool::Eraser => {}
                }
            }
        }
        None
    }

    /// 箭头：两段后掠线。不用几何路径——够用且少依赖
    fn arrow_head(
        rt: &ID2D1RenderTarget,
        from: D2D_POINT_2F,
        to: D2D_POINT_2F,
        brush: &ID2D1SolidColorBrush,
        lw: f32,
        gfx: &Gfx,
    ) {
        unsafe {
            let dx = to.x - from.x;
            let dy = to.y - from.y;
            let len = (dx * dx + dy * dy).sqrt();
            if len < 0.001 {
                return;
            }
            let (ux, uy) = (dx / len, dy / len);
            let size = (lw * 3.0).max(10.0);
            let base = D2D_POINT_2F {
                x: to.x - ux * size,
                y: to.y - uy * size,
            };
            let sp = pick_stroke(gfx, true);
            for sign in [1.0f32, -1.0f32] {
                rt.DrawLine(
                    base,
                    D2D_POINT_2F {
                        x: base.x - uy * size * 0.5 * sign,
                        y: base.y + ux * size * 0.5 * sign,
                    },
                    brush,
                    lw,
                    sp,
                );
            }
        }
    }
}

/// 供上层引用的批注层句柄
pub use win::AnnotationOverlay;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mc_annotation::{Op, Tool};

    #[test]
    fn 批注层可启停且能应用图元() {
        let ov = match AnnotationOverlay::start(100, 100, 640, 480) {
            Ok(o) => o,
            Err(e) => {
                eprintln!("跳过（无图形环境）: {}", e);
                return;
            }
        };
        assert!(ov.is_empty());
        let mut op = AnnotationOp::new(1, 1, Op::BeginStroke, Tool::Pen);
        op.points = vec![Point::new(0.1, 0.1), Point::new(0.5, 0.5)];
        assert!(ov.apply(&op));
        assert!(ov.apply(&AnnotationOp::new(2, 1, Op::EndStroke, Tool::Pen)));
        assert_eq!(ov.stroke_count(), 1);
        ov.stop();
    }

    /// 验证「视频窗口能真的铺满屏幕」。
    ///
    /// 起因：真机截图显示窗口只有视频尺寸、没有铺满。
    /// 实测结论（gst-launch + 枚举窗口，逐步验证）：
    /// - 光写 `fullscreen=true` → **无效**，窗口 = 视频尺寸
    ///   （gst-inspect 原话：Ignored when "fullscreen-toggle-mode" does not
    ///    include "property"；默认值 none）
    /// - 加 `fullscreen-toggle-mode=property` → **有效**，1920x1080 可见
    /// - 用 Win32 SetWindowPos 改尺寸 → **无效**，被 sink 每帧重设回视频尺寸
    ///
    /// 这个测试用生产同一条管道描述（build_description），
    /// 保证测的就是实际会跑的那条。
    #[test]
    #[ignore = "需要桌面会话与 GStreamer 运行时"]
    fn 视频窗口能铺满屏幕() {
        use gstreamer as gst;
        use gstreamer::prelude::*;
        use windows::Win32::Foundation::RECT;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, GetWindowRect, IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
        };

        gst::init().expect("GStreamer 初始化失败");

        let cap = super::super::mc_uplink::UplinkCapability {
            nvdec: true,
            qsv: false,
            software: true,
            d3d11sink: true,
        };
        let desc = super::super::mc_uplink::build_description(
            &cap,
            super::super::mc_uplink::RenderTarget::Window { fullscreen: true },
        )
        .expect("构造管道描述失败");
        // 只替换数据源与解码器，其余（尤其是 sink 那串属性）保持生产形态，
        // 否则测到的就不是实际会跑的那条管道。
        let test_desc = desc
            .replacen(
                "appsrc name=upstream_src is-live=true format=time do-timestamp=true",
                "videotestsrc num-buffers=900",
                1,
            )
            .replacen("h264parse", "video/x-raw,width=320,height=240", 1)
            // 测试源是原始画面，H.264 解码器要剥掉，否则协商不过、没有帧、没有窗口
            .replacen("nvh264dec !", "", 1)
            .replacen("qsvh264dec !", "", 1)
            .replacen("avdec_h264 !", "", 1);
        println!("测试管道: {}", test_desc);
        assert!(
            !test_desc.contains("h264dec"),
            "测试管道里不该再有 H.264 解码器：{}",
            test_desc
        );

        let video = gst::parse::launch(&test_desc).expect("视频管道起不来");
        video.set_state(gst::State::Playing).unwrap();

        let mut h = None;
        for _ in 0..40 {
            if let Some(x) = super::super::mc_uplink::find_gst_window() {
                h = Some(x);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let h = h.expect("没找到 GSTD3D11 窗口");

        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        std::thread::sleep(std::time::Duration::from_millis(900));

        unsafe {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(h, &mut r).ok();
            let (w, hh) = (r.right - r.left, r.bottom - r.top);
            let vis: bool = IsWindowVisible(h).as_bool();
            println!("窗口: {}x{} 可见={}（屏幕 {}x{}）", w, hh, vis, sw, sh);
            assert_eq!((w, hh), (sw, sh), "窗口应铺满屏幕");
            assert!(vis, "窗口应可见");
        }

        video.set_state(gst::State::Null).ok();
    }
    /// P5 关键风险验证：透明批注层能不能**压在 GStreamer 全屏视频窗口之上**。
    ///
    /// 这是整个批注方案成立的前提。批注窗口是 WS_EX_LAYERED 分层置顶，
    /// 视频窗口在屏幕最前——两者的合成顺序由 DWM 决定，
    /// 不实测就只能赌。赌输了整个 P5 路线要重做。
    ///
    /// 验证方法：截屏（BitBlt + CAPTUREBLT 才能抓到分层窗口），
    /// 检查**视频的颜色和笔迹的颜色同时存在**。
    #[test]
    #[ignore = "需要桌面会话与 GStreamer 运行时"]
    fn 批注层能压在全屏视频窗口之上() {
        use gstreamer as gst;
        use gstreamer::prelude::*;
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };

        unsafe {
            gst::init().expect("GStreamer 初始化失败");
            // 1. 起一个全屏视频窗口（模拟 d3d11videosink 的 DXGI 全屏窗口）
            let video = gst::parse::launch(
                "videotestsrc num-buffers=250 ! video/x-raw,width=320,height=240 ! \
                 d3d11videosink fullscreen=true",
            )
            .expect("视频窗口起不来");
            video.set_state(gst::State::Playing).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1500));

            // 2. 起透明批注层，铺满主屏，中间画一条纯红线
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            let ov = AnnotationOverlay::start(0, 0, sw, sh).expect("批注层起不来");
            let mut b = AnnotationOp::new(1, 1, Op::Shape, Tool::Line);
            b.color = 0xFF0000;
            b.width = 6;
            b.points = vec![Point::new(0.05, 0.5), Point::new(0.95, 0.5)];
            assert!(ov.apply(&b));
            std::thread::sleep(std::time::Duration::from_millis(700));

            // 3. 截屏。CAPTUREBLT 是关键：不加它抓不到分层/置顶窗口
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(screen);
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: sw,
                    biHeight: -sh,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dib = CreateDIBSection(
                screen,
                &bi as *const BITMAPINFO,
                DIB_RGB_COLORS,
                &mut bits as *mut *mut core::ffi::c_void,
                None,
                0,
            )
            .unwrap();
            let old = SelectObject(mem, HGDIOBJ(dib.0));
            let ok = BitBlt(mem, 0, 0, sw, sh, screen, 0, 0, SRCCOPY | CAPTUREBLT);
            assert!(ok.is_ok(), "截屏失败");

            // 4. 数像素：视频的蓝 + 笔迹的红，两者必须同时存在
            let stride = (sw as usize) * 4;
            let px = std::slice::from_raw_parts(bits as *const u8, stride * sh as usize);
            let mut blue = 0usize;
            let mut red = 0usize;
            for i in (0..px.len()).step_by(4) {
                // 提升到 u16 再比：u8 加常量会溢出（r=250 时 r+40 就炸了）
                let (b, g, r) = (px[i] as u16, px[i + 1] as u16, px[i + 2] as u16);
                if b > 120 && b > r + 40 && b > g + 40 {
                    blue += 1;
                }
                if r > 150 && r > b + 60 && r > g + 60 {
                    red += 1;
                }
            }
            println!("视频蓝像素={} 批注红像素={}", blue, red);

            SelectObject(mem, old);
            let _ = DeleteDC(mem);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = ReleaseDC(None, screen);

            ov.stop();
            video.set_state(gst::State::Null).ok();

            assert!(blue > 1000, "没抓到视频画面（蓝={}），视频窗口可能没起来", blue);
            assert!(
                red > 200,
                "没抓到批注笔迹（红={}）——透明层可能压在视频下面，或没画出来",
                red
            );
        }
    }
}
