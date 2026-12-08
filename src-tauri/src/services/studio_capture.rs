use std::{fs, path::Path, sync::OnceLock};

/// 一帧捕获到的 BGRA -> RGBA 图像缓冲。
#[derive(Clone, Debug)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    /// 行优先 RGBA 字节（长度 = width * height * 4）。
    pub rgba: Vec<u8>,
    pub capture_method: String,
    pub non_black_percent: f64,
}

/// 两帧在角色主体区域的像素差异统计。
#[derive(Clone, Copy, Debug)]
pub struct FrameDiffMetrics {
    /// 显著变化像素占比（单通道最大差 > 18 的像素百分比，0.0 ~ 100.0）。
    pub changed_pixel_percent: f64,
}

#[cfg(target_os = "windows")]
mod win_capture {
    use super::CapturedFrame;
    use std::{ffi::c_void, mem, ptr};

    type Hwnd = *mut c_void;
    type Hdc = *mut c_void;
    type Hbitmap = *mut c_void;
    type Hgdiobj = *mut c_void;
    type Bool = i32;

    const PW_CLIENTONLY: u32 = 0x0000_0001;
    const PW_RENDERFULLCONTENT: u32 = 0x0000_0002;
    const SRCCOPY: u32 = 0x00CC_0020;
    const DIB_RGB_COLORS: u32 = 0;
    const BI_RGB: u32 = 0;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    struct EnumState {
        target_pid: u32,
        best_hwnd: Hwnd,
        best_area: i64,
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            lp_enum_func: unsafe extern "system" fn(Hwnd, isize) -> Bool,
            l_param: isize,
        ) -> Bool;
        fn GetWindowThreadProcessId(h_wnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
        fn IsWindowVisible(h_wnd: Hwnd) -> Bool;
        fn IsIconic(h_wnd: Hwnd) -> Bool;
        fn GetClientRect(h_wnd: Hwnd, lp_rect: *mut Rect) -> Bool;
        fn ClientToScreen(h_wnd: Hwnd, lp_point: *mut Point) -> Bool;
        fn GetDC(h_wnd: Hwnd) -> Hdc;
        fn ReleaseDC(h_wnd: Hwnd, h_dc: Hdc) -> i32;
        fn PrintWindow(h_wnd: Hwnd, hdc_blt: Hdc, n_flags: u32) -> Bool;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        fn DeleteDC(hdc: Hdc) -> Bool;
        fn CreateCompatibleBitmap(hdc: Hdc, cx: i32, cy: i32) -> Hbitmap;
        fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
        fn DeleteObject(ho: Hgdiobj) -> Bool;
        fn BitBlt(
            hdc: Hdc,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdc_src: Hdc,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> Bool;
        fn GetDIBits(
            hdc: Hdc,
            hbm: Hbitmap,
            start: u32,
            c_lines: u32,
            lpv_bits: *mut c_void,
            lpbmi: *mut BitmapInfo,
            usage: u32,
        ) -> i32;
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: Hwnd, lparam: isize) -> Bool {
        let state = &mut *(lparam as *mut EnumState);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != state.target_pid {
            return 1;
        }
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut rect = Rect::default();
        if GetClientRect(hwnd, &mut rect) == 0 {
            return 1;
        }
        let w = (rect.right - rect.left) as i64;
        let h = (rect.bottom - rect.top) as i64;
        if w >= 320 && h >= 240 && w * h > state.best_area {
            state.best_area = w * h;
            state.best_hwnd = hwnd;
        }
        1
    }

    fn find_main_window_by_pid(pid: u32) -> Result<Hwnd, String> {
        let mut state = EnumState {
            target_pid: pid,
            best_hwnd: ptr::null_mut(),
            best_area: 0,
        };
        unsafe {
            EnumWindows(enum_windows_proc, &mut state as *mut EnumState as isize);
        }
        if state.best_hwnd.is_null() {
            return Err(format!(
                "未找到 PID {pid} 对应的可见 MHW 主窗口（请确认游戏窗口未最小化）。"
            ));
        }
        unsafe {
            if IsIconic(state.best_hwnd) != 0 {
                return Err("MHW 窗口当前处于最小化状态，请先恢复窗口显示后再抓图。".to_string());
            }
        }
        Ok(state.best_hwnd)
    }

    fn compute_non_black_percent(rgba: &[u8]) -> f64 {
        let pixel_count = rgba.len() / 4;
        if pixel_count == 0 {
            return 0.0;
        }
        // 抽样步长（最多检查 ~65000 像素），既精准又几乎零耗时。
        let step = (pixel_count / 65_536).max(1);
        let mut sampled = 0usize;
        let mut non_black = 0usize;
        for idx in (0..pixel_count).step_by(step) {
            let base = idx * 4;
            sampled += 1;
            if rgba[base] > 6 || rgba[base + 1] > 6 || rgba[base + 2] > 6 {
                non_black += 1;
            }
        }
        (non_black as f64 / sampled.max(1) as f64) * 100.0
    }

    fn read_dib_rgba(
        mem_dc: Hdc,
        bitmap: Hbitmap,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let mut bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: width as i32,
                bi_height: -(height as i32), // top-down DIB
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };

        let mut buf = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = unsafe {
            GetDIBits(
                mem_dc,
                bitmap,
                0,
                height,
                buf.as_mut_ptr() as *mut c_void,
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        if lines == 0 {
            return Err("Win32 GetDIBits 读取窗口像素失败。".to_string());
        }

        // BGRA -> RGBA，并强制 alpha = 255（DX11/GDI 抓图 alpha 通道可能为 0）。
        for chunk in buf.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }
        Ok(buf)
    }

    /// 捕获指定 PID 对应的 MHW 游戏窗口客户区画面。
    ///
    /// 优先使用 `PrintWindow(PW_CLIENTONLY | PW_RENDERFULLCONTENT)`（即使窗口被 AcuMod 遮挡也能截取）；
    /// 若某些独占全屏/驱动环境下返回纯黑帧，则自动回退到桌面 `BitBlt` 抓取客户区屏幕坐标。
    pub fn capture_window_by_pid(pid: u32) -> Result<CapturedFrame, String> {
        let hwnd = find_main_window_by_pid(pid)?;
        let mut rect = Rect::default();
        if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
            return Err("无法读取 MHW 窗口客户区尺寸。".to_string());
        }
        let width = (rect.right - rect.left).max(0) as u32;
        let height = (rect.bottom - rect.top).max(0) as u32;
        if width < 64 || height < 64 {
            return Err(format!("MHW 窗口客户区过小：{width}x{height}。"));
        }

        unsafe {
            let screen_dc = GetDC(ptr::null_mut());
            if screen_dc.is_null() {
                return Err("无法获取屏幕 DC。".to_string());
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err("无法创建内存兼容 DC。".to_string());
            }
            let bitmap = CreateCompatibleBitmap(screen_dc, width as i32, height as i32);
            if bitmap.is_null() {
                DeleteDC(mem_dc);
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err("无法创建兼容位图。".to_string());
            }
            let prev_obj = SelectObject(mem_dc, bitmap);

            // 1. 优先尝试 PrintWindow(PW_CLIENTONLY | PW_RENDERFULLCONTENT)
            let pw_ok = PrintWindow(hwnd, mem_dc, PW_CLIENTONLY | PW_RENDERFULLCONTENT) != 0;
            let mut method = "PrintWindow(PW_RENDERFULLCONTENT)".to_string();
            let mut rgba = if pw_ok {
                read_dib_rgba(mem_dc, bitmap, width, height)?
            } else {
                vec![0u8; (width as usize) * (height as usize) * 4]
            };
            let mut non_black = compute_non_black_percent(&rgba);

            // 2. 若 PrintWindow 失败或返回黑屏（< 0.5% 非黑像素），回退到桌面 BitBlt
            if !pw_ok || non_black < 0.5 {
                let mut origin = Point::default();
                if ClientToScreen(hwnd, &mut origin) != 0 {
                    let blt_ok = BitBlt(
                        mem_dc,
                        0,
                        0,
                        width as i32,
                        height as i32,
                        screen_dc,
                        origin.x,
                        origin.y,
                        SRCCOPY,
                    ) != 0;
                    if blt_ok {
                        if let Ok(fallback_rgba) = read_dib_rgba(mem_dc, bitmap, width, height) {
                            let fb_non_black = compute_non_black_percent(&fallback_rgba);
                            if fb_non_black > non_black {
                                rgba = fallback_rgba;
                                non_black = fb_non_black;
                                method = "ScreenBitBltFallback".to_string();
                            }
                        }
                    }
                }
            }

            SelectObject(mem_dc, prev_obj);
            DeleteObject(bitmap);
            DeleteDC(mem_dc);
            ReleaseDC(ptr::null_mut(), screen_dc);

            Ok(CapturedFrame {
                width,
                height,
                rgba,
                capture_method: method,
                non_black_percent: non_black,
            })
        }
    }
}

/// 捕获指定 PID 的 MHW 游戏窗口帧。
pub fn capture_window_by_pid(pid: u32) -> Result<CapturedFrame, String> {
    #[cfg(target_os = "windows")]
    {
        win_capture::capture_window_by_pid(pid)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
        Err("实机窗口抓图仅支持 Windows 平台。".to_string())
    }
}

/// 比较两帧在画面主体人物区域（横向 25%..85%，纵向 8%..94%）的像素差异。
pub fn compare_frames_center(a: &CapturedFrame, b: &CapturedFrame) -> FrameDiffMetrics {
    compare_frames_region(a, b, 25, 85, 8, 94)
}

/// 仅比较选档界面右侧猎人站立区域（横向 58%..97%，纵向 4%..95%）的帧间运动差异，
/// 屏蔽左侧存档菜单呼吸光效与中间艾露猫动作，用于判断猎人是否处于平稳正面站姿。
pub fn compare_frames_hunter_zone(a: &CapturedFrame, b: &CapturedFrame) -> FrameDiffMetrics {
    compare_frames_region(a, b, 58, 97, 4, 95)
}

fn compare_frames_region(
    a: &CapturedFrame,
    b: &CapturedFrame,
    x0_pct: u32,
    x1_pct: u32,
    y0_pct: u32,
    y1_pct: u32,
) -> FrameDiffMetrics {
    if a.width == 0 || a.height == 0 || a.width != b.width || a.height != b.height {
        return FrameDiffMetrics {
            changed_pixel_percent: 100.0,
        };
    }

    let x0 = (a.width * x0_pct) / 100;
    let x1 = ((a.width * x1_pct) / 100).max(x0 + 1).min(a.width);
    let y0 = (a.height * y0_pct) / 100;
    let y1 = ((a.height * y1_pct) / 100).max(y0 + 1).min(a.height);

    // 抽样加速，保持精确度同时避免 4K 下耗时。
    let step = ((a.width / 480).max(1)) as usize;
    let mut sampled = 0u64;
    let mut changed = 0u64;

    let stride = (a.width as usize) * 4;
    for y in (y0 as usize..y1 as usize).step_by(step) {
        let row_offset = y * stride;
        for x in (x0 as usize..x1 as usize).step_by(step) {
            let i = row_offset + x * 4;
            let dr = (a.rgba[i] as i32 - b.rgba[i] as i32).unsigned_abs();
            let dg = (a.rgba[i + 1] as i32 - b.rgba[i + 1] as i32).unsigned_abs();
            let db = (a.rgba[i + 2] as i32 - b.rgba[i + 2] as i32).unsigned_abs();
            let max_c = dr.max(dg).max(db);
            if max_c > 18 {
                changed += 1;
            }
            sampled += 1;
        }
    }

    if sampled == 0 {
        return FrameDiffMetrics {
            changed_pixel_percent: 0.0,
        };
    }

    let changed_pixel_percent = (changed as f64 / sampled as f64) * 100.0;
    FrameDiffMetrics {
        changed_pixel_percent,
    }
}

/// 检测选档界面右侧猎人上半身区域（`x: 65%..92%`, `y: 12%..72%`，完全避开底部木地板、左侧艾露猫与加载绿圈）的非黑像素占比。
/// 当模型仍在加载中（空黑背景 + 绿色转圈）时，该值通常 `< 1.5%`；猎人模型加载完成后会跃升至 `15% ~ 65%`，
/// 可彻底杜绝在模型尚未出现时提前抓到空地板图。
pub fn measure_hunter_upper_body_coverage(frame: &CapturedFrame) -> f64 {
    let w = frame.width;
    let h = frame.height;
    if w < 64 || h < 64 || frame.rgba.len() < (w as usize) * (h as usize) * 4 {
        return 0.0;
    }
    let x0 = (w * 65) / 100;
    let x1 = ((w * 92) / 100).max(x0 + 1).min(w);
    let y0 = (h * 12) / 100;
    let y1 = ((h * 72) / 100).max(y0 + 1).min(h);
    let step = ((w / 320).max(1)) as usize;
    let stride = (w as usize) * 4;

    let mut sampled = 0u64;
    let mut visible = 0u64;
    for y in (y0 as usize..y1 as usize).step_by(step) {
        let row = y * stride;
        for x in (x0 as usize..x1 as usize).step_by(step) {
            let i = row + x * 4;
            let r = frame.rgba[i];
            let g = frame.rgba[i + 1];
            let b = frame.rgba[i + 2];
            sampled += 1;
            // 排除纯黑背景与 MHW 荧光绿加载转圈像素
            let is_loading_spinner_green = g > 140 && r < 70 && b < 70;
            if !is_loading_spinner_green && (r > 16 || g > 16 || b > 16) {
                visible += 1;
            }
        }
    }
    if sampled == 0 {
        return 0.0;
    }
    (visible as f64 / sampled as f64) * 100.0
}

/// 采样选档界面右侧棚拍外缘（右边缘 `x: 92%..99%, y: 4%..60%` 与顶部右缘 `x: 66%..99%, y: 1%..7%`）的纯黑棚拍背景占比（`0.0 ~ 100.0`）。
///
/// 实测 MHW 选档界面猎人外侧为纯黑棚拍底（RGB 接近 `0,0,0`，占比通常 >= 95%）；
/// 使用 `<= 14` 阈值既容忍轻度滤镜/压缩抬黑，又能精准排除标题界面的深蓝夜空、雪山阴影或据点/仓库背景。
pub fn measure_save_select_backdrop_darkness(frame: &CapturedFrame) -> f64 {
    let w = frame.width;
    let h = frame.height;
    if w < 64 || h < 64 || frame.rgba.len() < (w as usize) * (h as usize) * 4 {
        return 0.0;
    }

    let step = ((w / 320).max(1)) as usize;
    let stride = (w as usize) * 4;
    let regions = [
        // 右侧外缘：避开猎人主体与底部木地板
        (
            (w * 92) / 100,
            ((w * 99) / 100).max((w * 92) / 100 + 1).min(w),
            (h * 4) / 100,
            ((h * 60) / 100).max((h * 4) / 100 + 1).min(h),
        ),
        // 顶部右缘：避开猎人头部与左侧存档栏
        (
            (w * 66) / 100,
            ((w * 99) / 100).max((w * 66) / 100 + 1).min(w),
            (h * 1) / 100,
            ((h * 7) / 100).max((h * 1) / 100 + 1).min(h),
        ),
    ];

    let mut sampled = 0u64;
    let mut dark = 0u64;
    for (x0, x1, y0, y1) in regions {
        for y in (y0 as usize..y1 as usize).step_by(step) {
            let row = y * stride;
            for x in (x0 as usize..x1 as usize).step_by(step) {
                let i = row + x * 4;
                sampled += 1;
                if frame.rgba[i] <= 14 && frame.rgba[i + 1] <= 14 && frame.rgba[i + 2] <= 14 {
                    dark += 1;
                }
            }
        }
    }

    if sampled == 0 {
        return 0.0;
    }
    (dark as f64 / sampled as f64) * 100.0
}

/// 采样选档界面猎人脚下打光木地板区（`x: 64%..90%, y: 84%..95%`）的非黑像素占比（`0.0 ~ 100.0`）。
///
/// 选档界面脚下有聚光灯照亮的木地板（实测通常 60% ~ 95%）；
/// 刚进游戏的黑底 Logo、版权声明、「按任意键」暗场或黑屏加载画面此处几乎为纯黑（< 10%）。
pub fn measure_save_select_floor_coverage(frame: &CapturedFrame) -> f64 {
    let w = frame.width;
    let h = frame.height;
    if w < 64 || h < 64 || frame.rgba.len() < (w as usize) * (h as usize) * 4 {
        return 0.0;
    }
    let x0 = (w * 64) / 100;
    let x1 = ((w * 90) / 100).max(x0 + 1).min(w);
    let y0 = (h * 84) / 100;
    let y1 = ((h * 95) / 100).max(y0 + 1).min(h);
    let step = ((w / 320).max(1)) as usize;
    let stride = (w as usize) * 4;

    let mut sampled = 0u64;
    let mut lit = 0u64;
    for y in (y0 as usize..y1 as usize).step_by(step) {
        let row = y * stride;
        for x in (x0 as usize..x1 as usize).step_by(step) {
            let i = row + x * 4;
            sampled += 1;
            if frame.rgba[i] > 16 || frame.rgba[i + 1] > 16 || frame.rgba[i + 2] > 16 {
                lit += 1;
            }
        }
    }
    if sampled == 0 {
        return 0.0;
    }
    (lit as f64 / sampled as f64) * 100.0
}

/// 四维视觉兜底校验：校验当前画面确实停留在「屏幕右侧显示猎人人物」的选档棚拍界面。
///
/// MHW 在主标题界面（点击「开始游戏」之前）就已在后台预生成了 `Action 1:658` 的预览角色，
/// 仅靠内存动作无法区分「主标题/Logo 界面」与「已进入选档界面」；结合以下 4 项棚拍结构特征可彻底拦截误拍：
/// 1. 非纯黑/最小化帧（`non_black >= 1.5%`）；
/// 2. 外缘纯黑棚拍底（`dark_backdrop >= 72%`，排除标题 3D 场景与仓库/弹窗）；
/// 3. 右侧猎人主体可见（`5.5% <= hunter_coverage <= 92%`，排除空背景与满屏场景）；
/// 4. 猎人脚下打光木地板可见（`floor_coverage >= 22%`，排除黑底 Logo / 加载界面）。
pub fn validate_save_select_studio_frame(frame: &CapturedFrame) -> Result<(), String> {
    if frame.non_black_percent < 1.5 {
        return Err(
            "未能抓取到有效的 MHW 画面（画面接近纯黑）。请确认游戏窗口未最小化，且已设为「无边框窗口」或「窗口化」。"
                .to_string(),
        );
    }
    let dark_backdrop = measure_save_select_backdrop_darkness(frame);
    if dark_backdrop < 72.0 {
        return Err(format!(
            "当前画面不是选档界面的纯黑棚拍背景（外缘纯黑仅 {:.0}%），可能仍停留在游戏标题界面或存在弹窗遮挡。请点击「开始游戏」进入「选择保存资料」界面（屏幕右侧显示猎人人物），并关闭弹窗后再试。",
            dark_backdrop
        ));
    }
    let hunter_coverage = measure_hunter_upper_body_coverage(frame);
    if hunter_coverage < 5.5 || hunter_coverage > 92.0 {
        return Err(
            "未在屏幕右侧检测到猎人人物画面（可能尚未进入选档界面或模型仍在加载）。请点击「开始游戏」进入「选择保存资料」界面，待屏幕右侧清晰显示人物后再拍摄。"
                .to_string(),
        );
    }
    let floor_coverage = measure_save_select_floor_coverage(frame);
    if floor_coverage < 22.0 {
        return Err(
            "未检测到选档界面右侧的人物站立场景（可能停留在启动 Logo、黑屏过渡或主标题界面）。请进入「选择保存资料」界面，确认屏幕右侧已完整显示人物后再拍摄。"
                .to_string(),
        );
    }
    Ok(())
}

/// 从 MHW 选档界面整屏截图中自动裁切右侧猎人全身 2:3 棚拍立绘区域。
///
/// 做法：仅在猎人躯干核心区（`x: 68%..88%`, `y: 12%..88%`）按亮度加权估算人物中心 `center_x`
/// （避免背上长武器或左侧艾露猫拉偏质心），再以 `center_x` 为正中心裁出高 91%、宽高比 2:3 的全身立绘，
/// 兼顾人物严格居中、右侧无多余黑边且艾露猫不入镜。
pub fn crop_hunter_portrait(frame: &CapturedFrame) -> CapturedFrame {
    let w = frame.width;
    let h = frame.height;
    if w < 64 || h < 64 || frame.rgba.len() < (w as usize) * (h as usize) * 4 {
        return frame.clone();
    }

    let crop_h = ((h * 91) / 100).max(64).min(h);
    let crop_w = ((crop_h * 2) / 3).max(48).min(w);
    let y0 = ((h * 4) / 100).min(h.saturating_sub(crop_h));

    // 仅扫描猎人躯干核心区计算水平质心，防止两侧长武器或左侧艾露猫拉偏居中位置。
    let scan_x0 = (w * 68) / 100;
    let scan_x1 = ((w * 88) / 100).max(scan_x0 + 1).min(w);
    let scan_y0 = (h * 12) / 100;
    let scan_y1 = ((h * 88) / 100).max(scan_y0 + 1).min(h);
    let step = ((w / 320).max(1)) as usize;
    let stride = (w as usize) * 4;

    let mut weighted_x = 0u64;
    let mut total_weight = 0u64;
    for y in (scan_y0 as usize..scan_y1 as usize).step_by(step) {
        let row = y * stride;
        for x in (scan_x0 as usize..scan_x1 as usize).step_by(step) {
            let i = row + x * 4;
            let lum = (frame.rgba[i] as u32)
                .max(frame.rgba[i + 1] as u32)
                .max(frame.rgba[i + 2] as u32);
            if lum > 22 {
                let weight = (lum - 22) as u64;
                weighted_x += (x as u64) * weight;
                total_weight += weight;
            }
        }
    }

    let center_x = if total_weight > 0 {
        (weighted_x / total_weight) as u32
    } else {
        (w * 77) / 100
    };

    // 仅阻止越过 59%（左侧艾露猫主体区），2:3 画幅下 `center_x - crop_w/2` 约落在 60%，确保猎人 50% 严格居中。
    let preferred_min_x = (w * 59) / 100;
    let max_x0 = w.saturating_sub(crop_w);
    let min_x0 = preferred_min_x.min(max_x0);
    let desired_x0 = center_x.saturating_sub(crop_w / 2);
    let x0 = desired_x0.clamp(min_x0, max_x0);

    let mut cropped = Vec::with_capacity((crop_w as usize) * (crop_h as usize) * 4);
    let mut non_black = 0usize;
    let total_pixels = (crop_w as usize) * (crop_h as usize);
    for dy in 0..(crop_h as usize) {
        let src_row = ((y0 as usize) + dy) * stride;
        let start = src_row + (x0 as usize) * 4;
        let end = start + (crop_w as usize) * 4;
        cropped.extend_from_slice(&frame.rgba[start..end]);
    }
    let sample_step = (total_pixels / 16_384).max(1);
    let mut sampled = 0usize;
    for idx in (0..total_pixels).step_by(sample_step) {
        let base = idx * 4;
        sampled += 1;
        if cropped[base] > 6 || cropped[base + 1] > 6 || cropped[base + 2] > 6 {
            non_black += 1;
        }
    }

    CapturedFrame {
        width: crop_w,
        height: crop_h,
        rgba: cropped,
        capture_method: frame.capture_method.clone(),
        non_black_percent: (non_black as f64 / sampled.max(1) as f64) * 100.0,
    }
}

/// 等比缩小图像并编码为标准无外部依赖 PNG（RGB 24-bit，RFC 1950 Stored Zlib 块）。
pub fn encode_downscaled_png(frame: &CapturedFrame, max_width: u32) -> Vec<u8> {
    let (dst_w, dst_h, rgb) = downscale_rgba_to_rgb(frame, max_width);
    encode_rgb_png(dst_w, dst_h, &rgb)
}

/// 将 PNG 字节保存到磁盘（自动创建父目录）。
pub fn save_png_file(path: &Path, png_bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("无法创建截图缓存目录 {}：{error}", parent.display()))?;
    }
    fs::write(path, png_bytes)
        .map_err(|error| format!("写入截图文件 {} 失败：{error}", path.display()))
}

/// 将 PNG 字节编码为前端 `<img>` 可直接展示的 Data URL。
pub fn png_to_data_url(png_bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", encode_base64(png_bytes))
}

/// 使用区域盒式平均（Area / Box Filter）等比缩小图像，消除最近邻采样带来的锯齿和模糊。
fn downscale_rgba_to_rgb(frame: &CapturedFrame, max_width: u32) -> (u32, u32, Vec<u8>) {
    let src_w = frame.width.max(1) as usize;
    let src_h = frame.height.max(1) as usize;
    let (dst_w, dst_h) = if src_w <= max_width as usize {
        (src_w, src_h)
    } else {
        let w = (max_width.max(1)) as usize;
        let h = ((src_h as u64 * w as u64) / src_w as u64).max(1) as usize;
        (w, h)
    };

    let mut rgb = Vec::with_capacity(dst_w * dst_h * 3);
    if dst_w == src_w && dst_h == src_h {
        for chunk in frame.rgba.chunks_exact(4) {
            rgb.push(chunk[0]);
            rgb.push(chunk[1]);
            rgb.push(chunk[2]);
        }
        return (dst_w as u32, dst_h as u32, rgb);
    }

    let stride = src_w * 4;
    for dy in 0..dst_h {
        let sy0 = (dy * src_h) / dst_h;
        let sy1 = (((dy + 1) * src_h) / dst_h).max(sy0 + 1).min(src_h);
        for dx in 0..dst_w {
            let sx0 = (dx * src_w) / dst_w;
            let sx1 = (((dx + 1) * src_w) / dst_w).max(sx0 + 1).min(src_w);
            let mut r_sum = 0u32;
            let mut g_sum = 0u32;
            let mut b_sum = 0u32;
            let mut count = 0u32;
            for sy in sy0..sy1 {
                let row = sy * stride;
                for sx in sx0..sx1 {
                    let i = row + sx * 4;
                    r_sum += frame.rgba[i] as u32;
                    g_sum += frame.rgba[i + 1] as u32;
                    b_sum += frame.rgba[i + 2] as u32;
                    count += 1;
                }
            }
            let c = count.max(1);
            rgb.push((r_sum / c) as u8);
            rgb.push((g_sum / c) as u8);
            rgb.push((b_sum / c) as u8);
        }
    }
    (dst_w as u32, dst_h as u32, rgb)
}

fn encode_rgb_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgb.len() + (height as usize) + 128);
    // PNG 签名
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    // IHDR: color_type = 2 (Truecolor RGB), bit_depth = 8
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 2;
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;
    write_png_chunk(&mut out, b"IHDR", &ihdr);

    // 原始扫描线（每行前加 filter_type = 0）
    let row_bytes = (width as usize) * 3;
    let mut raw = Vec::with_capacity((row_bytes + 1) * (height as usize));
    for y in 0..(height as usize) {
        raw.push(0);
        let start = y * row_bytes;
        raw.extend_from_slice(&rgb[start..start + row_bytes]);
    }

    let zlib = wrap_zlib_stored(&raw);
    write_png_chunk(&mut out, b"IDAT", &zlib);
    write_png_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_png(chunk_type, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn wrap_zlib_stored(raw: &[u8]) -> Vec<u8> {
    let max_block = 65_535usize;
    let block_count = (raw.len() + max_block - 1) / max_block.max(1);
    let mut out = Vec::with_capacity(raw.len() + block_count * 5 + 16);
    // Zlib header: CMF=0x78 (DEFLATE, 32K window), FLG=0x01 (no preset dict, FCHECK valid)
    out.push(0x78);
    out.push(0x01);

    let mut offset = 0usize;
    loop {
        let remaining = raw.len().saturating_sub(offset);
        let chunk_len = remaining.min(max_block);
        let is_final = offset + chunk_len >= raw.len();
        out.push(if is_final { 0x01 } else { 0x00 });
        let len16 = chunk_len as u16;
        let nlen16 = !len16;
        out.extend_from_slice(&len16.to_le_bytes());
        out.extend_from_slice(&nlen16.to_le_bytes());
        out.extend_from_slice(&raw[offset..offset + chunk_len]);
        offset += chunk_len;
        if is_final {
            break;
        }
    }

    let adler = adler32(raw);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

/// 使用 256 项预计算查找表加速 CRC32，避免 debug 构建下逐比特循环导致整屏编码耗时过长。
fn crc32_table() -> &'static [u32; 256] {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0u32; 256];
        for (i, slot) in table.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                if c & 1 != 0 {
                    c = (c >> 1) ^ 0xEDB8_8320;
                } else {
                    c >>= 1;
                }
            }
            *slot = c;
        }
        table
    })
}

fn crc32_png(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let table = crc32_table();
    let mut crc = 0xFFFF_FFFFu32;
    for &b in chunk_type.iter().chain(data.iter()) {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// 采用 RFC 1950 标准分块延迟取模（每 5552 字节取模一次，保证 `u32` 不溢出），比逐字节取模快一个数量级。
fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    const NMAX: usize = 5_552;
    let mut a = 1u32;
    let mut b = 0u32;
    for chunk in data.chunks(NMAX) {
        for &byte in chunk {
            a += byte as u32;
            b += a;
        }
        a %= MOD_ADLER;
        b %= MOD_ADLER;
    }
    (b << 16) | a
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((input.len() + 2) / 3) * 4);
    let mut i = 0;
    while i + 3 <= input.len() {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8) | (input[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(n & 0x3F) as usize] as char);
        i += 3;
    }
    let rem = input.len() - i;
    if rem == 1 {
        let n = (input[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push('=');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_png_signature_and_iend() {
        let frame = CapturedFrame {
            width: 4,
            height: 2,
            rgba: vec![200u8; 4 * 2 * 4],
            capture_method: "test".to_string(),
            non_black_percent: 100.0,
        };
        let png = encode_downscaled_png(&frame, 4);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }

    #[test]
    fn encodes_base64_rfc4648() {
        assert_eq!(encode_base64(b"Man"), "TWFu");
        assert_eq!(encode_base64(b"Ma"), "TWE=");
        assert_eq!(encode_base64(b"M"), "TQ==");
    }

    #[test]
    fn compares_identical_and_different_frames() {
        let a = CapturedFrame {
            width: 20,
            height: 20,
            rgba: vec![10u8; 20 * 20 * 4],
            capture_method: "test".to_string(),
            non_black_percent: 100.0,
        };
        let b = CapturedFrame {
            width: 20,
            height: 20,
            rgba: vec![210u8; 20 * 20 * 4],
            capture_method: "test".to_string(),
            non_black_percent: 100.0,
        };
        assert_eq!(compare_frames_center(&a, &a).changed_pixel_percent, 0.0);
        assert!(compare_frames_center(&a, &b).changed_pixel_percent > 99.0);
    }

    #[test]
    fn crops_3_to_4_hunter_portrait_around_right_subject() {
        let w = 640u32;
        let h = 360u32;
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        // 在右侧猎人区（x=480..540, y=40..320）绘制高亮人物块
        for y in 40..320 {
            for x in 480..540 {
                let idx = (y * (w as usize) + x) * 4;
                rgba[idx] = 220;
                rgba[idx + 1] = 200;
                rgba[idx + 2] = 180;
                rgba[idx + 3] = 255;
            }
        }
        let frame = CapturedFrame {
            width: w,
            height: h,
            rgba,
            capture_method: "test".to_string(),
            non_black_percent: 10.0,
        };
        let portrait = crop_hunter_portrait(&frame);
        assert_eq!(portrait.height, (h * 91) / 100);
        assert_eq!(portrait.width, (portrait.height * 2) / 3);
        assert!(portrait.non_black_percent > 15.0);
        assert!(measure_hunter_upper_body_coverage(&frame) > 20.0);

        let empty_frame = CapturedFrame {
            width: w,
            height: h,
            rgba: vec![0u8; (w as usize) * (h as usize) * 4],
            capture_method: "test".to_string(),
            non_black_percent: 0.0,
        };
        assert!(measure_hunter_upper_body_coverage(&empty_frame) < 0.1);
    }

    #[test]
    fn validates_save_select_backdrop_and_rejects_scene_or_black_frames() {
        let w = 640u32;
        let h = 360u32;

        // 1. 合法选档界面：左侧存档菜单亮、右侧猎人亮、脚下木地板亮、右缘与顶缘保持纯黑棚拍背景
        let mut studio_rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for y in 40..310 {
            for x in 20..220 {
                let idx = (y * (w as usize) + x) * 4;
                studio_rgba[idx..idx + 4].copy_from_slice(&[90, 85, 80, 255]);
            }
            for x in 460..540 {
                let idx = (y * (w as usize) + x) * 4;
                studio_rgba[idx..idx + 4].copy_from_slice(&[200, 180, 170, 255]);
            }
        }
        // 脚下聚光灯木地板（y: 84%..95%, x: 64%..90%）
        for y in 302..342 {
            for x in 410..576 {
                let idx = (y * (w as usize) + x) * 4;
                studio_rgba[idx..idx + 4].copy_from_slice(&[110, 82, 52, 255]);
            }
        }
        let studio_frame = CapturedFrame {
            width: w,
            height: h,
            rgba: studio_rgba,
            capture_method: "test".to_string(),
            non_black_percent: 38.0,
        };
        assert!(measure_save_select_backdrop_darkness(&studio_frame) > 95.0);
        assert!(measure_save_select_floor_coverage(&studio_frame) > 90.0);
        assert!(validate_save_select_studio_frame(&studio_frame).is_ok());

        // 2. 深蓝夜空标题界面（RGB 16,22,28）：旧阈值 28 会误过，新纯黑阈值 14 应明确拦截
        let mut night_title_rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for chunk in night_title_rgba.chunks_exact_mut(4) {
            chunk.copy_from_slice(&[16, 22, 28, 255]);
        }
        let night_title_frame = CapturedFrame {
            width: w,
            height: h,
            rgba: night_title_rgba,
            capture_method: "test".to_string(),
            non_black_percent: 100.0,
        };
        assert!(measure_save_select_backdrop_darkness(&night_title_frame) < 5.0);
        assert!(validate_save_select_studio_frame(&night_title_frame).is_err());

        // 3. 黑底启动 Logo / 警告界面（外缘纯黑但右侧无人物/脚下无木地板）应拦截
        let mut logo_rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for y in 140..200 {
            for x in 200..440 {
                let idx = (y * (w as usize) + x) * 4;
                logo_rgba[idx..idx + 4].copy_from_slice(&[210, 210, 210, 255]);
            }
        }
        let logo_frame = CapturedFrame {
            width: w,
            height: h,
            rgba: logo_rgba,
            capture_method: "test".to_string(),
            non_black_percent: 12.0,
        };
        assert!(validate_save_select_studio_frame(&logo_frame).is_err());

        // 4. 据点/仓库/弹窗遮挡画面：右上角菜单与背景墙偏亮
        let mut box_rgba = vec![72u8; (w as usize) * (h as usize) * 4];
        for chunk in box_rgba.chunks_exact_mut(4) {
            chunk[3] = 255;
        }
        let box_frame = CapturedFrame {
            width: w,
            height: h,
            rgba: box_rgba,
            capture_method: "test".to_string(),
            non_black_percent: 100.0,
        };
        assert!(measure_save_select_backdrop_darkness(&box_frame) < 5.0);
        assert!(validate_save_select_studio_frame(&box_frame).is_err());

        // 5. 纯黑/最小化帧应拦截
        let black_frame = CapturedFrame {
            width: w,
            height: h,
            rgba: vec![0u8; (w as usize) * (h as usize) * 4],
            capture_method: "test".to_string(),
            non_black_percent: 0.0,
        };
        assert!(validate_save_select_studio_frame(&black_frame).is_err());
    }
}
