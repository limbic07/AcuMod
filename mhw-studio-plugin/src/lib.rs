//! AcuMod MHW 实机预览辅助插件（`acumod_studio.dll`，适用于 Stracker's Loader `nativePC/plugins/`）。
//!
//! 安全与边界约定：
//! 1. Fail-Closed：启动时校验宿主 `MonsterHunterWorld.exe` 的磁盘 SHA-256 以及目标函数字节特征，
//!    任何一项不匹配立即停用，绝不写入任何游戏内存。
//! 2. 零存档修改：仅在内存中修改本地猎人运行时渲染槽位（`player + 0x13754`）并调用原生
//!    `Refresh(player, 1, 0)`，从不写入 `SAVEDATA1000` 或持久化外观字段。
//! 3. 零代码补丁冲突：仅替换 `sTicketManager` 虚表中的 1 个主线程帧回调指针，支持与其他插件链式共存。

#![cfg(all(target_os = "windows", target_arch = "x86_64"))]

use std::{
    ffi::c_void,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    ptr,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

/// MHW: Iceborne Steam 最终版（15.20 / v421652）打包主程序磁盘 SHA-256。
const KNOWN_MHW_EXE_SHA256: &str =
    "C2EBBBD2C49F216D484E31A5219BED419EB1E5E7D206D02CBA040A3AB79D90EA";

/// 已验证的 MHW 15.20 解包内存 RVA。
const RVA_FRAME_TICK: usize = 0x1B8_0F30;
const RVA_FRAME_TICK_SLOT: usize = 0x340_4AB0;
const RVA_REFRESH: usize = 0x204_1700;
const RVA_PLAYER_MANAGER: usize = 0x500_ECA0;

/// 刷新函数序言 32 字节校验。
const REFRESH_PROLOGUE: [u8; 32] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, 0x48, 0x89, 0x6C, 0x24, 0x10, 0x48, 0x89, 0x74, 0x24, 0x18, 0x48,
    0x89, 0x7C, 0x24, 0x20, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x20, 0x8B, 0x81, 0x1C, 0x26, 0x01, 0x00,
];
/// FrameTick 序言与函数体特征（允许前 6 字节已被其他插件 JMP 挂钩，后 10 字节必须匹配）。
const FRAME_TICK_PROLOGUE: [u8; 6] = [0x40, 0x57, 0x48, 0x83, 0xEC, 0x30];
const FRAME_TICK_BODY_OFFSET: usize = 6;
const FRAME_TICK_BODY: [u8; 10] = [0x48, 0x89, 0x5C, 0x24, 0x40, 0x48, 0x8B, 0xF9, 0x48, 0x89];

/// sPlayerManager 与 Player 实例偏移。
const MANAGER_OWNER_OFFSET: usize = 0xAE40;
const PLAYER_RECORD_COUNT: usize = 24;
const PLAYER_RECORD_STRIDE: usize = 0x740;
const RECORD_OWNER_OFFSET: usize = 0x48;
const RECORD_PLAYER_OFFSET: usize = 0x58;
/// 玩家实体上 5 个 u32 运行时防具外观渲染槽位（头、身、手、腰、腿）。
const PLAYER_ACTOR_ARMOR_OFFSET: usize = 0x13754;
/// 玩家实体内联 `cActionController` 偏移及关键字段（核验自 SharpPluginLoader MHW 15.20）。
const PLAYER_ACTION_CONTROLLER_OFFSET: usize = 0x61C8;
const AC_CURRENT_ACTION_OFFSET: usize = 0xAC;
const AC_OWNER_OFFSET: usize = 0x100;
/// 玩家实体 `Model` 动画字段偏移（核验自 SharpPluginLoader `Model.cs` / `AnimationLayerComponent.cs`）。
/// 选档界面 `ActionController` 始终停留在 `1:658`，随机低头/看手/拍衣服是通过切换 `CurrentAnimation`（LMT 动画 ID）驱动的。
const PLAYER_ANIM_LAYER_OFFSET: usize = 0x468;
const PLAYER_CURRENT_ANIM_OFFSET: usize = 0x55B8;
const ANIM_LAYER_OWNER_OFFSET: usize = 0x30;
const ANIM_LAYER_CUR_FRAME_OFFSET: usize = 0x10C;
const ANIM_LAYER_MAX_FRAME_OFFSET: usize = 0x114;

/// `Entity::DoAnimation` 唯一特征字节（命中地址减 20 为函数入口，核验自 SharpPluginLoader `AddressRecords.json`）。
const DO_ANIMATION_PATTERN: [u8; 14] = [
    0x48, 0x8D, 0x68, 0xB9, 0x48, 0x81, 0xEC, 0xB0, 0x00, 0x00, 0x00, 0x0F, 0x28, 0x05,
];
const DO_ANIMATION_PATTERN_OFFSET: usize = 20;
const MODULE_SCAN_LIMIT: usize = 0x340_0000;
/// MHW 选档界面（Action `1:658`）实测核验的正面基准站姿动画 ID：`lmt=3, id=60`（12348）。
/// 同组更高编号（如 12351 / 12352）为看手、看脚、拍衣服等随机小动作。
const SAVE_SELECT_ACTION_SET: i32 = 1;
const SAVE_SELECT_ACTION_ID: i32 = 658;
const SAVE_SELECT_NEUTRAL_IDLE_ANIM_ID: u32 = (3 << 12) | 60; // 12348

const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
const POLL_INTERVAL_MS: u64 = 250;
const STANCE_ENFORCE_INTERVAL_MS: u64 = 40;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ActionInfo {
    action_set: i32,
    action_id: i32,
}

type FrameTickFn = unsafe extern "system" fn(*mut c_void) -> *mut c_void;
type RefreshFn = unsafe extern "system" fn(*mut c_void, i32, i32) -> *mut c_void;
type EntityDoAnimationFn = unsafe extern "system" fn(*mut c_void, u32, f32, u32, u32, f32, i32);

// Win32 FFI 最小声明（避免拉入庞大依赖）
const DLL_PROCESS_ATTACH: u32 = 1;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
const PAGE_READONLY: u32 = 0x02;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_GUARD: u32 = 0x100;
const PAGE_NOACCESS: u32 = 0x01;
const MEM_COMMIT: u32 = 0x1000;

#[repr(C)]
struct MemoryBasicInformation {
    base_address: *mut c_void,
    allocation_base: *mut c_void,
    allocation_protect: u32,
    partition_id: u16,
    _pad: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    mem_type: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateThread(
        thread_attributes: *mut c_void,
        stack_size: usize,
        start_address: unsafe extern "system" fn(*mut c_void) -> u32,
        parameter: *mut c_void,
        creation_flags: u32,
        thread_id: *mut u32,
    ) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetModuleHandleW(module_name: *const u16) -> *mut c_void;
    fn GetModuleFileNameW(module: *mut c_void, filename: *mut u16, size: u32) -> u32;
    fn GetCurrentProcessId() -> u32;
    fn GetTickCount64() -> u64;
    fn VirtualProtect(
        address: *mut c_void,
        size: usize,
        new_protect: u32,
        old_protect: *mut u32,
    ) -> i32;
    fn VirtualQuery(
        address: *const c_void,
        buffer: *mut MemoryBasicInformation,
        length: usize,
    ) -> usize;
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
}

static EXE_BASE: AtomicUsize = AtomicUsize::new(0);
static ORIG_FRAME_TICK: AtomicUsize = AtomicUsize::new(0);
static DO_ANIMATION_FN_ADDR: AtomicUsize = AtomicUsize::new(0);
static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);

/// 主线程独占运行时状态（仅在 `frame_tick_detour` 主线程内访问）。
struct MainThreadState {
    ipc_dir: PathBuf,
    next_poll_ms: u64,
    next_stance_check_ms: u64,
    last_command_id: u64,
    last_command_result: String,
    last_error: String,
    tracked_player: usize,
    original_armor: Option<[u32; 5]>,
    override_active: bool,
    override_slots: [i32; 5],
    refresh_count: u64,
    stance_locked: bool,
    locked_anim_id: Option<u32>,
    /// 记录未锁定期间观察到的 `(anim_id, 出现次数)`，用于非选档场景自动识别基准待机动画 ID。
    anim_histogram: Vec<(u32, u32)>,
}

static mut MAIN_STATE: Option<MainThreadState> = None;

/// DLL 入口：尽快返回，实际校验与挂钩在独立引导线程执行。
#[no_mangle]
pub unsafe extern "system" fn DllMain(
    module: *mut c_void,
    reason: u32,
    _reserved: *mut c_void,
) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        DisableThreadLibraryCalls(module);
        let thread = CreateThread(
            ptr::null_mut(),
            0,
            bootstrap_thread,
            module,
            0,
            ptr::null_mut(),
        );
        if !thread.is_null() {
            CloseHandle(thread);
        }
    }
    1
}

unsafe extern "system" fn bootstrap_thread(param: *mut c_void) -> u32 {
    let plugin_path = match module_disk_path(param) {
        Some(p) => p,
        None => return 0,
    };
    let ipc_dir = plugin_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    write_simple_status(
        &ipc_dir,
        "initializing",
        false,
        "none",
        [0; 5],
        None,
        0,
        "booting",
        "",
    );

    // 1. 校验宿主 MonsterHunterWorld.exe 磁盘 SHA-256
    let host_module = GetModuleHandleW(ptr::null());
    if host_module.is_null() {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            "无法获取主模块句柄",
        );
        return 0;
    }
    let Some(host_path) = module_disk_path(host_module) else {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            "无法获取主程序磁盘路径",
        );
        return 0;
    };
    let sha = match sha256_file_hex(&host_path) {
        Ok(h) => h,
        Err(err) => {
            write_simple_status(
                &ipc_dir,
                "unsupported_build",
                false,
                "none",
                [0; 5],
                None,
                0,
                "error",
                &err,
            );
            return 0;
        }
    };
    if !sha.eq_ignore_ascii_case(KNOWN_MHW_EXE_SHA256) {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            &format!("不支持的游戏版本 SHA-256: {sha}"),
        );
        return 0;
    }

    let base = host_module as usize;
    // 2. 校验 Refresh 与 FrameTick 特征字节（Fail-Closed）
    if !bytes_match(base + RVA_REFRESH, &REFRESH_PROLOGUE) {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            "模型刷新函数特征字节不匹配，已安全中止挂钩",
        );
        return 0;
    }
    let ft_addr = base + RVA_FRAME_TICK;
    let ft_jmp = read_u8_safe(ft_addr) == Some(0xE9);
    let ft_ok = bytes_match(ft_addr + FRAME_TICK_BODY_OFFSET, &FRAME_TICK_BODY)
        && (ft_jmp || bytes_match(ft_addr, &FRAME_TICK_PROLOGUE));
    if !ft_ok {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            "主线程帧回调特征字节不匹配，已安全中止挂钩",
        );
        return 0;
    }

    // 3. 扫描并验证 Entity::DoAnimation（可选能力：仅当唯一命中时启用，绝不影响基础换装）
    if let Some(match_addr) = find_unique_pattern_in_code(base, &DO_ANIMATION_PATTERN) {
        if match_addr >= base + DO_ANIMATION_PATTERN_OFFSET {
            DO_ANIMATION_FN_ADDR.store(match_addr - DO_ANIMATION_PATTERN_OFFSET, Ordering::Release);
        }
    }

    // 4. 初始化主线程状态并挂接 sTicketManager 虚表槽位
    EXE_BASE.store(base, Ordering::Release);
    MAIN_STATE = Some(MainThreadState {
        ipc_dir: ipc_dir.clone(),
        next_poll_ms: 0,
        next_stance_check_ms: 0,
        last_command_id: 0,
        last_command_result: "ready".to_string(),
        last_error: String::new(),
        tracked_player: 0,
        original_armor: None,
        override_active: false,
        override_slots: [-1; 5],
        refresh_count: 0,
        stance_locked: false,
        locked_anim_id: None,
        anim_histogram: Vec::new(),
    });

    let slot_ptr = (base + RVA_FRAME_TICK_SLOT) as *mut usize;
    if !is_readable(slot_ptr as usize, 8) {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            "帧回调虚表槽位不可读",
        );
        return 0;
    }
    let mut old_prot: u32 = 0;
    if VirtualProtect(slot_ptr as *mut c_void, 8, PAGE_READWRITE, &mut old_prot) == 0 {
        write_simple_status(
            &ipc_dir,
            "unsupported_build",
            false,
            "none",
            [0; 5],
            None,
            0,
            "error",
            "修改虚表槽位保护属性失败",
        );
        return 0;
    }
    let prev = ptr::read_volatile(slot_ptr);
    ORIG_FRAME_TICK.store(prev, Ordering::Release);
    ptr::write_volatile(slot_ptr, frame_tick_detour as *const () as usize);
    let mut dummy: u32 = 0;
    let _ = VirtualProtect(slot_ptr as *mut c_void, 8, old_prot, &mut dummy);
    HOOK_ACTIVE.store(true, Ordering::Release);

    write_simple_status(
        &ipc_dir,
        "waiting_for_player",
        false,
        "none",
        [0; 5],
        None,
        0,
        "hook_installed",
        "",
    );
    0
}

/// 游戏主线程每帧回调：低频（每 250ms）轮询指令文件并更新心跳状态；若开启正面站姿锁定，每 80ms 纠正随机待机切出。
unsafe extern "system" fn frame_tick_detour(self_ptr: *mut c_void) -> *mut c_void {
    if HOOK_ACTIVE.load(Ordering::Relaxed) {
        let now = GetTickCount64();
        if let Some(state) = (&mut *ptr::addr_of_mut!(MAIN_STATE)).as_mut() {
            if state.stance_locked && now >= state.next_stance_check_ms {
                state.next_stance_check_ms = now.saturating_add(STANCE_ENFORCE_INTERVAL_MS);
                enforce_locked_stance(state);
            }
            if now >= state.next_poll_ms {
                state.next_poll_ms = now.saturating_add(POLL_INTERVAL_MS);
                poll_studio_ipc(state);
            }
        }
    }

    let orig = ORIG_FRAME_TICK.load(Ordering::Acquire);
    if orig != 0 {
        let func: FrameTickFn = std::mem::transmute(orig);
        func(self_ptr)
    } else {
        ptr::null_mut()
    }
}

unsafe fn poll_studio_ipc(state: &mut MainThreadState) {
    let base = EXE_BASE.load(Ordering::Acquire);
    let (player_opt, source_label) = find_active_player(base);

    let mut current_armor = [0u32; 5];
    let mut player_ready = false;
    let mut current_action: Option<ActionInfo> = None;
    let mut current_anim_id: u32 = 0;
    let mut current_anim_frame: f32 = 0.0;
    let mut max_anim_frame: f32 = 0.0;
    let mut stance_lock_supported = false;

    if let Some(player) = player_opt {
        if let Some(slots) = read_player_armor(player) {
            current_armor = slots;
            player_ready = true;
            if state.tracked_player != player {
                state.tracked_player = player;
                state.original_armor = Some(slots);
                state.override_active = false;
                state.override_slots = [-1; 5];
                state.stance_locked = false;
                state.locked_anim_id = None;
                state.anim_histogram.clear();
            }
            if let Some(ac) = validated_action_controller(player) {
                current_action = read_current_action(ac);
            }
            if let Some(anim_layer) = validated_animation_layer(player) {
                stance_lock_supported = DO_ANIMATION_FN_ADDR.load(Ordering::Acquire) != 0;
                if let Some(anim_id) = read_current_animation_id(player) {
                    current_anim_id = anim_id;
                    if !state.stance_locked && anim_id != 0 {
                        record_anim_sample(&mut state.anim_histogram, anim_id);
                    }
                }
                if let Some((cur_f, max_f)) = read_anim_frames(anim_layer) {
                    current_anim_frame = cur_f;
                    max_anim_frame = max_f;
                }
            }
        }
    } else if state.tracked_player != 0 {
        state.tracked_player = 0;
        state.original_armor = None;
        state.override_active = false;
        state.stance_locked = false;
        state.locked_anim_id = None;
        state.anim_histogram.clear();
    }

    // 检查 AcuMod 发来的命令文件
    let cmd_path = state.ipc_dir.join("acumod_studio_cmd.json");
    if let Ok(raw) = fs::read_to_string(&cmd_path) {
        if let Some(cmd) = parse_studio_command(&raw) {
            if cmd.command_id > state.last_command_id {
                state.last_command_id = cmd.command_id;
                state.last_error.clear();
                match cmd.action.as_str() {
                    "ping" => {
                        state.last_command_result = "pong".to_string();
                    }
                    "apply_armor" => {
                        if let Some(player) = player_opt {
                            if let Some(orig) =
                                state.original_armor.or_else(|| read_player_armor(player))
                            {
                                state.original_armor = Some(orig);
                                let mut target = orig;
                                for i in 0..5 {
                                    if cmd.slots[i] >= 0 {
                                        target[i] = cmd.slots[i] as u32;
                                    }
                                }
                                if write_player_armor(player, target) {
                                    state.override_active = true;
                                    state.override_slots = cmd.slots;
                                    call_refresh(base, player);
                                    state.refresh_count = state.refresh_count.saturating_add(1);
                                    current_armor = read_player_armor(player).unwrap_or(target);
                                    state.last_command_result = "applied".to_string();
                                } else {
                                    state.last_command_result = "error".to_string();
                                    state.last_error = "写入玩家渲染防具槽位失败".to_string();
                                }
                            } else {
                                state.last_command_result = "error".to_string();
                                state.last_error = "无法读取玩家当前防具槽位".to_string();
                            }
                        } else {
                            state.last_command_result = "waiting_for_player".to_string();
                            state.last_error =
                                "当前未检测到可渲染的猎人角色（请进入选档界面或据点）".to_string();
                        }
                    }
                    "restore" => {
                        state.stance_locked = false;
                        state.locked_anim_id = None;
                        if let Some(player) = player_opt {
                            if let Some(orig) = state.original_armor {
                                if write_player_armor(player, orig) {
                                    state.override_active = false;
                                    state.override_slots = [-1; 5];
                                    call_refresh(base, player);
                                    state.refresh_count = state.refresh_count.saturating_add(1);
                                    current_armor = read_player_armor(player).unwrap_or(orig);
                                    state.last_command_result = "restored".to_string();
                                } else {
                                    state.last_command_result = "error".to_string();
                                    state.last_error = "还原玩家防具槽位失败".to_string();
                                }
                            } else {
                                state.last_command_result = "restored".to_string();
                            }
                        } else {
                            state.last_command_result = "restored".to_string();
                        }
                    }
                    "lock_idle_stance" => {
                        if let Some(player) = player_opt {
                            if validated_animation_layer(player).is_some()
                                && DO_ANIMATION_FN_ADDR.load(Ordering::Acquire) != 0
                            {
                                let is_save_select = current_action
                                    == Some(ActionInfo {
                                        action_set: SAVE_SELECT_ACTION_SET,
                                        action_id: SAVE_SELECT_ACTION_ID,
                                    });
                                let target = if cmd.action_id > 0 {
                                    Some(cmd.action_id as u32)
                                } else if is_save_select {
                                    Some(SAVE_SELECT_NEUTRAL_IDLE_ANIM_ID)
                                } else {
                                    pick_baseline_idle_anim(&state.anim_histogram)
                                        .or((current_anim_id != 0).then_some(current_anim_id))
                                };
                                if let Some(anim_target) = target {
                                    state.locked_anim_id = Some(anim_target);
                                    state.stance_locked = true;
                                    call_entity_do_animation(player, anim_target, 0.0, 6.0);
                                    state.last_command_result = "stance_locked".to_string();
                                } else {
                                    state.last_command_result = "stance_unsupported".to_string();
                                }
                            } else {
                                state.last_command_result = "stance_unsupported".to_string();
                            }
                        } else {
                            state.last_command_result = "waiting_for_player".to_string();
                        }
                    }
                    "unlock_idle_stance" => {
                        state.stance_locked = false;
                        state.locked_anim_id = None;
                        state.last_command_result = "stance_unlocked".to_string();
                    }
                    other => {
                        state.last_command_result = "unknown_action".to_string();
                        state.last_error = format!("未知命令：{other}");
                    }
                }
            }
        }
    }

    let status_state = if player_ready {
        "ready"
    } else {
        "waiting_for_player"
    };
    write_full_status(
        &state.ipc_dir,
        status_state,
        player_ready,
        source_label,
        current_armor,
        state.original_armor,
        state.last_command_id,
        &state.last_command_result,
        &state.last_error,
        stance_lock_supported,
        state.stance_locked,
        current_action,
        current_anim_id,
        state.locked_anim_id.unwrap_or(0),
        current_anim_frame,
        max_anim_frame,
    );
}

/// 方案 1（LMT 动画层锁定）：
/// 选档界面的 `ActionController` 始终固定在 `1:658`，随机「低头/看手/看脚/拍衣服」实际是切到更高编号的 LMT 动画（如 12351 / 12352）。
/// 本函数每 40ms 检测一次：只要引擎企图切离基准正面站姿动画（如 `12348`），立即经 `Entity::DoAnimation` 平滑拉回正面呼吸站姿，
/// 基准站姿本身自然循环、不强行重置帧数，发丝与布料物理保持完全自然。
unsafe fn enforce_locked_stance(state: &mut MainThreadState) {
    let Some(target_anim) = state.locked_anim_id else {
        return;
    };
    let player = state.tracked_player;
    if player == 0 || DO_ANIMATION_FN_ADDR.load(Ordering::Acquire) == 0 {
        return;
    }
    if validated_animation_layer(player).is_none() {
        return;
    }
    let Some(cur_anim) = read_current_animation_id(player) else {
        return;
    };
    if cur_anim != target_anim {
        call_entity_do_animation(player, target_anim, 0.0, 6.0);
    }
}

/// 验证 `player + 0x61C8` 确实为当前玩家的 `cActionController`（校验其 `Owner == player`）。
unsafe fn validated_action_controller(player: usize) -> Option<usize> {
    let ac = player.checked_add(PLAYER_ACTION_CONTROLLER_OFFSET)?;
    let owner_addr = ac.checked_add(AC_OWNER_OFFSET)?;
    let owner = read_usize_safe(owner_addr)?;
    if owner == player {
        Some(ac)
    } else {
        None
    }
}

unsafe fn read_current_action(ac: usize) -> Option<ActionInfo> {
    let addr = ac.checked_add(AC_CURRENT_ACTION_OFFSET)?;
    if !is_readable(addr, 8) {
        return None;
    }
    let p = addr as *const i32;
    Some(ActionInfo {
        action_set: ptr::read_volatile(p),
        action_id: ptr::read_volatile(p.add(1)),
    })
}

/// 验证 `*(player + 0x468)` 确实为当前玩家的 `cpAnimationLayer`（校验其 `Owner (+0x30) == player`）。
unsafe fn validated_animation_layer(player: usize) -> Option<usize> {
    let layer_ptr_addr = player.checked_add(PLAYER_ANIM_LAYER_OFFSET)?;
    let anim_layer = read_usize_safe(layer_ptr_addr)?;
    if anim_layer < 0x10000 {
        return None;
    }
    let owner_addr = anim_layer.checked_add(ANIM_LAYER_OWNER_OFFSET)?;
    let owner = read_usize_safe(owner_addr)?;
    if owner == player {
        Some(anim_layer)
    } else {
        None
    }
}

unsafe fn read_current_animation_id(player: usize) -> Option<u32> {
    let addr = player.checked_add(PLAYER_CURRENT_ANIM_OFFSET)?;
    if !is_readable(addr, 4) {
        return None;
    }
    Some(ptr::read_volatile(addr as *const u32))
}

unsafe fn read_anim_frames(anim_layer: usize) -> Option<(f32, f32)> {
    let cur_addr = anim_layer.checked_add(ANIM_LAYER_CUR_FRAME_OFFSET)?;
    let max_addr = anim_layer.checked_add(ANIM_LAYER_MAX_FRAME_OFFSET)?;
    if !is_readable(cur_addr, 4) || !is_readable(max_addr, 4) {
        return None;
    }
    let cur = ptr::read_volatile(cur_addr as *const f32);
    let max = ptr::read_volatile(max_addr as *const f32);
    if cur.is_finite() && max.is_finite() {
        Some((cur, max))
    } else {
        None
    }
}

unsafe fn call_entity_do_animation(
    player: usize,
    anim_id: u32,
    start_frame: f32,
    interp_frame: f32,
) {
    let addr = DO_ANIMATION_FN_ADDR.load(Ordering::Acquire);
    if addr == 0 {
        return;
    }
    let func: EntityDoAnimationFn = std::mem::transmute(addr);
    func(
        player as *mut c_void,
        anim_id,
        start_frame,
        0,
        0xFFFF,
        interp_frame,
        -1,
    );
}

fn record_anim_sample(hist: &mut Vec<(u32, u32)>, anim_id: u32) {
    if let Some((_, count)) = hist.iter_mut().find(|(a, _)| *a == anim_id) {
        *count = count.saturating_add(1);
        return;
    }
    if hist.len() < 16 {
        hist.push((anim_id, 1));
    }
}

/// 选取基准正面待机 LMT 动画 ID：在 MHW LMT 编号规则中，基准站姿通常为同组最小编号，随机小动作（看手/拍衣服）编号更大且时长更长。
fn pick_baseline_idle_anim(hist: &[(u32, u32)]) -> Option<u32> {
    hist.iter().map(|(anim_id, _)| *anim_id).min()
}

/// 在宿主可执行代码段内安全扫描唯一特征字节（逐页 `VirtualQuery` 防越界）；若未命中或命中多于 1 处一律返回 `None`。
unsafe fn find_unique_pattern_in_code(base: usize, pattern: &[u8]) -> Option<usize> {
    if pattern.is_empty() {
        return None;
    }
    let scan_end = base.saturating_add(MODULE_SCAN_LIMIT);
    let mut cursor = base.saturating_add(0x1000);
    let mut found: Option<usize> = None;

    while cursor < scan_end {
        let mut mbi = std::mem::zeroed::<MemoryBasicInformation>();
        if VirtualQuery(
            cursor as *const c_void,
            &mut mbi,
            std::mem::size_of::<MemoryBasicInformation>(),
        ) == 0
        {
            break;
        }
        let region_start = (mbi.base_address as usize).max(cursor);
        let region_end = (mbi.base_address as usize)
            .saturating_add(mbi.region_size)
            .min(scan_end);
        let next_cursor = (mbi.base_address as usize).saturating_add(mbi.region_size);
        let exec_mask = PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
        let readable_exec = mbi.state == MEM_COMMIT
            && (mbi.protect & (PAGE_GUARD | PAGE_NOACCESS)) == 0
            && (mbi.protect & exec_mask) != 0;

        if readable_exec && region_end > region_start {
            let len = region_end - region_start;
            if len >= pattern.len() {
                let slice = std::slice::from_raw_parts(region_start as *const u8, len);
                let mut offset = 0usize;
                while offset + pattern.len() <= slice.len() {
                    if &slice[offset..offset + pattern.len()] == pattern {
                        let addr = region_start + offset;
                        if found.is_some() {
                            return None;
                        }
                        found = Some(addr);
                    }
                    offset += 1;
                }
            }
        }

        if next_cursor <= cursor {
            break;
        }
        cursor = next_cursor;
    }
    found
}

/// 定位当前活跃的本地猎人实体（优先按 owner 匹配，其次扫描 24 槽位首个有效玩家指针以兼容选档预览界面）。
unsafe fn find_active_player(base: usize) -> (Option<usize>, &'static str) {
    let Some(manager) = read_usize_safe(base + RVA_PLAYER_MANAGER) else {
        return (None, "none");
    };
    if manager == 0 {
        return (None, "none");
    }

    if let Some(owner) = read_u64_safe(manager + MANAGER_OWNER_OFFSET) {
        if owner != 0 {
            for i in 0..PLAYER_RECORD_COUNT {
                let record = manager + i * PLAYER_RECORD_STRIDE;
                if read_u64_safe(record + RECORD_OWNER_OFFSET) == Some(owner) {
                    if let Some(player) = read_usize_safe(record + RECORD_PLAYER_OFFSET) {
                        if player != 0 && read_player_armor(player).is_some() {
                            return (Some(player), "localOwner");
                        }
                    }
                }
            }
        }
    }

    // 选档界面可能尚未分配联机 owner，回退检查首个有效玩家实体记录。
    for i in 0..PLAYER_RECORD_COUNT {
        let record = manager + i * PLAYER_RECORD_STRIDE;
        if let Some(player) = read_usize_safe(record + RECORD_PLAYER_OFFSET) {
            if player != 0 && read_player_armor(player).is_some() {
                return (Some(player), "firstSlot");
            }
        }
    }

    (None, "none")
}

unsafe fn read_player_armor(player: usize) -> Option<[u32; 5]> {
    let addr = player.checked_add(PLAYER_ACTOR_ARMOR_OFFSET)?;
    if !is_readable(addr, 20) {
        return None;
    }
    let ptr = addr as *const u32;
    let mut slots = [0u32; 5];
    for i in 0..5 {
        slots[i] = ptr::read_volatile(ptr.add(i));
    }
    Some(slots)
}

unsafe fn write_player_armor(player: usize, slots: [u32; 5]) -> bool {
    let Some(addr) = player.checked_add(PLAYER_ACTOR_ARMOR_OFFSET) else {
        return false;
    };
    if !is_writable(addr, 20) {
        return false;
    }
    let ptr = addr as *mut u32;
    for i in 0..5 {
        ptr::write_volatile(ptr.add(i), slots[i]);
    }
    true
}

unsafe fn call_refresh(base: usize, player: usize) {
    let refresh: RefreshFn = std::mem::transmute(base + RVA_REFRESH);
    let _ = refresh(player as *mut c_void, 1, 0);
}

// ============================================================================
// 内存安全读写工具
// ============================================================================

unsafe fn is_readable(addr: usize, len: usize) -> bool {
    if addr < 0x10000 || len == 0 {
        return false;
    }
    let mut mbi = std::mem::zeroed::<MemoryBasicInformation>();
    if VirtualQuery(
        addr as *const c_void,
        &mut mbi,
        std::mem::size_of::<MemoryBasicInformation>(),
    ) == 0
    {
        return false;
    }
    if mbi.state != MEM_COMMIT {
        return false;
    }
    if (mbi.protect & (PAGE_GUARD | PAGE_NOACCESS)) != 0 {
        return false;
    }
    let readable_mask = PAGE_READONLY
        | PAGE_READWRITE
        | PAGE_WRITECOPY
        | PAGE_EXECUTE_READ
        | PAGE_EXECUTE_READWRITE
        | PAGE_EXECUTE_WRITECOPY;
    if (mbi.protect & readable_mask) == 0 {
        return false;
    }
    let region_end = (mbi.base_address as usize).saturating_add(mbi.region_size);
    addr.saturating_add(len) <= region_end
}

unsafe fn is_writable(addr: usize, len: usize) -> bool {
    if !is_readable(addr, len) {
        return false;
    }
    let mut mbi = std::mem::zeroed::<MemoryBasicInformation>();
    if VirtualQuery(
        addr as *const c_void,
        &mut mbi,
        std::mem::size_of::<MemoryBasicInformation>(),
    ) == 0
    {
        return false;
    }
    let writable_mask =
        PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    (mbi.protect & writable_mask) != 0
}

unsafe fn read_u8_safe(addr: usize) -> Option<u8> {
    if !is_readable(addr, 1) {
        return None;
    }
    Some(ptr::read_volatile(addr as *const u8))
}

unsafe fn read_u64_safe(addr: usize) -> Option<u64> {
    if !is_readable(addr, 8) {
        return None;
    }
    Some(ptr::read_volatile(addr as *const u64))
}

unsafe fn read_usize_safe(addr: usize) -> Option<usize> {
    if !is_readable(addr, std::mem::size_of::<usize>()) {
        return None;
    }
    Some(ptr::read_volatile(addr as *const usize))
}

unsafe fn bytes_match(addr: usize, expected: &[u8]) -> bool {
    if !is_readable(addr, expected.len()) {
        return false;
    }
    let slice = std::slice::from_raw_parts(addr as *const u8, expected.len());
    slice == expected
}

unsafe fn module_disk_path(module: *mut c_void) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let len = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..len]);
    Some(PathBuf::from(s))
}

// ============================================================================
// 极简 JSON IPC（零第三方依赖，保持插件体积 ~120KB）
// ============================================================================

struct StudioCommand {
    command_id: u64,
    action: String,
    slots: [i32; 5],
    action_id: i32,
}

fn parse_studio_command(raw: &str) -> Option<StudioCommand> {
    let command_id = extract_json_u64(raw, "\"commandId\"")?;
    let action = extract_json_string(raw, "\"action\"")?;
    let slots = extract_json_i32_array5(raw, "\"slots\"").unwrap_or([-1; 5]);
    let action_id = extract_json_i32(raw, "\"actionId\"").unwrap_or(-1);
    Some(StudioCommand {
        command_id,
        action,
        slots,
        action_id,
    })
}

fn extract_json_i32(raw: &str, key: &str) -> Option<i32> {
    let pos = raw.find(key)? + key.len();
    let rest = raw[pos..].trim_start().strip_prefix(':')?.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<i32>().ok()
}

fn extract_json_u64(raw: &str, key: &str) -> Option<u64> {
    let pos = raw.find(key)? + key.len();
    let rest = raw[pos..].trim_start().strip_prefix(':')?.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u64>().ok()
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let pos = raw.find(key)? + key.len();
    let rest = raw[pos..].trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_json_i32_array5(raw: &str, key: &str) -> Option<[i32; 5]> {
    let pos = raw.find(key)? + key.len();
    let rest = raw[pos..].trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('[')?;
    let end = rest.find(']')?;
    let mut out = [-1i32; 5];
    for (idx, part) in rest[..end].split(',').take(5).enumerate() {
        out[idx] = part.trim().parse::<i32>().unwrap_or(-1);
    }
    Some(out)
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn write_simple_status(
    ipc_dir: &Path,
    state: &str,
    player_found: bool,
    player_source: &str,
    current_armor: [u32; 5],
    original_armor: Option<[u32; 5]>,
    last_command_id: u64,
    last_command_result: &str,
    last_error: &str,
) {
    write_full_status(
        ipc_dir,
        state,
        player_found,
        player_source,
        current_armor,
        original_armor,
        last_command_id,
        last_command_result,
        last_error,
        false,
        false,
        None,
        0,
        0,
        0.0,
        0.0,
    );
}

#[allow(clippy::too_many_arguments)]
fn write_full_status(
    ipc_dir: &Path,
    state: &str,
    player_found: bool,
    player_source: &str,
    current_armor: [u32; 5],
    original_armor: Option<[u32; 5]>,
    last_command_id: u64,
    last_command_result: &str,
    last_error: &str,
    stance_lock_supported: bool,
    stance_locked: bool,
    current_action: Option<ActionInfo>,
    current_anim_id: u32,
    locked_anim_id: u32,
    current_anim_frame: f32,
    max_anim_frame: f32,
) {
    let pid = unsafe { GetCurrentProcessId() };
    let tick_ms = unsafe { GetTickCount64() };
    let orig_json = match original_armor {
        Some(a) => format!("[{},{},{},{},{}]", a[0], a[1], a[2], a[3], a[4]),
        None => "null".to_string(),
    };
    let (cur_set, cur_id) = current_action
        .map(|a| (a.action_set, a.action_id))
        .unwrap_or((-1, -1));
    let json = format!(
        "{{\n  \"pluginVersion\": \"{PLUGIN_VERSION}\",\n  \"pid\": {pid},\n  \"tickMs\": {tick_ms},\n  \"state\": \"{state}\",\n  \"playerFound\": {player_found},\n  \"playerSource\": \"{player_source}\",\n  \"currentArmorIds\": [{},{},{},{},{}],\n  \"originalArmorIds\": {orig_json},\n  \"stanceLockSupported\": {stance_lock_supported},\n  \"stanceLocked\": {stance_locked},\n  \"currentActionSet\": {cur_set},\n  \"currentActionId\": {cur_id},\n  \"currentAnimId\": {current_anim_id},\n  \"lockedAnimId\": {locked_anim_id},\n  \"currentAnimFrame\": {current_anim_frame:.1},\n  \"maxAnimFrame\": {max_anim_frame:.1},\n  \"lastCommandId\": {last_command_id},\n  \"lastCommandResult\": \"{}\",\n  \"lastError\": \"{}\"\n}}\n",
        current_armor[0],
        current_armor[1],
        current_armor[2],
        current_armor[3],
        current_armor[4],
        escape_json(last_command_result),
        escape_json(last_error),
    );
    let tmp = ipc_dir.join("acumod_studio_status.json.tmp");
    let dst = ipc_dir.join("acumod_studio_status.json");
    if fs::write(&tmp, json.as_bytes()).is_ok() {
        let _ = fs::rename(&tmp, &dst).or_else(|_| fs::write(&dst, json.as_bytes()));
    }
}

// ============================================================================
// 零依赖纯 Rust SHA-256（仅用于启动校验 MonsterHunterWorld.exe 完整性）
// ============================================================================

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("打开主程序失败: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("读取主程序失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02X}"));
    }
    Ok(hex)
}

struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let zeros = [0u8; 64];
            let pad = 64 - self.buf_len;
            self.update(&zeros[..pad]);
        }
        let zeros = [0u8; 56];
        let pad = 56 - self.buf_len;
        self.update(&zeros[..pad]);
        self.update(&bit_len.to_be_bytes());
        let mut out = [0u8; 32];
        for (i, w) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_abc_vector() {
        let mut h = Sha256::new();
        h.update(b"abc");
        let digest = h.finalize();
        let mut hex = String::with_capacity(64);
        for b in digest {
            hex.push_str(&format!("{b:02X}"));
        }
        assert_eq!(
            hex,
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
    }

    #[test]
    fn parses_apply_armor_command_json() {
        let raw = r#"{"commandId":1700000123,"action":"apply_armor","slots":[105,105,-1,105,105]}"#;
        let cmd = parse_studio_command(raw).expect("应成功解析命令 JSON");
        assert_eq!(cmd.command_id, 1700000123);
        assert_eq!(cmd.action, "apply_armor");
        assert_eq!(cmd.slots, [105, 105, -1, 105, 105]);
    }

    #[test]
    fn parses_restore_command_without_slots() {
        let raw = r#"{"commandId":42,"action":"restore"}"#;
        let cmd = parse_studio_command(raw).expect("应成功解析 restore 命令");
        assert_eq!(cmd.command_id, 42);
        assert_eq!(cmd.action, "restore");
        assert_eq!(cmd.slots, [-1; 5]);
        assert_eq!(cmd.action_id, -1);
    }

    #[test]
    fn picks_lowest_id_baseline_idle_anim_over_longer_fidgets() {
        let mut hist = Vec::new();
        let idle = SAVE_SELECT_NEUTRAL_IDLE_ANIM_ID; // 12348
        let fidget = 12351u32;
        record_anim_sample(&mut hist, idle);
        for _ in 0..8 {
            record_anim_sample(&mut hist, fidget);
        }
        assert_eq!(pick_baseline_idle_anim(&hist), Some(idle));
    }
}
