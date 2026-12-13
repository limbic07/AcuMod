use tauri::Manager;

mod commands;
mod operations;
mod services;
mod storage;

// Windows MSVC 下 tauri-plugin-dialog 会链接 comctl32 v6 的 TaskDialogIndirect。
// tauri-build 仅为正式 bin 嵌入清单，cargo test --lib 生成的测试可执行文件缺少该清单时会触发
// 0xc0000139 (STATUS_ENTRYPOINT_NOT_FOUND)。这里仅在 #[cfg(test)] 下通过 COFF .drectve
// 节向 link.exe 传递 Common-Controls v6 依赖，不影响正式应用 bin 的清单嵌入。
#[cfg(all(test, target_os = "windows", target_env = "msvc"))]
#[used]
#[link_section = ".drectve"]
static WINDOWS_TEST_COMMON_CONTROLS_MANIFEST: [u8; 184] =
    *b" /MANIFEST:EMBED /MANIFESTDEPENDENCY:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\" ";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .manage(operations::OperationCoordinator::default())
        .manage(services::agent::AgentCoordinator::default());

    let builder = builder.plugin(tauri_plugin_dialog::init());

    builder
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                // 部分宿主终端（例如 IDE 内置终端）会向子进程继承 STARTF_USESHOWWINDOW=SW_HIDE，
                // 导致 Windows 首个 ShowWindow(SW_SHOWDEFAULT) 将主窗口保持隐藏；这里显式展示并前置。
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let coordinator = window.state::<operations::OperationCoordinator>();
                if coordinator.is_busy() {
                    // 后台正在复制/删除游戏目录或写 manifest，禁止强行关窗导致半写损坏。
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::agent::cancel_agent_action_plan,
            commands::agent::clear_agent_session,
            commands::agent::confirm_agent_action_plan,
            commands::agent::delete_deepseek_api_key,
            commands::agent::get_agent_settings,
            commands::agent::save_agent_model,
            commands::agent::set_deepseek_api_key,
            commands::agent::start_agent_turn,
            commands::agent::test_agent_connection,
            commands::app::get_app_info,
            commands::game::detect_game_directory,
            commands::game::get_game_directory_status,
            commands::game::get_game_text_settings,
            commands::game::get_ui_language_settings,
            commands::game::launch_game_via_steam,
            commands::game::save_game_directory,
            commands::game::save_game_text_language,
            commands::game::save_ui_language,
            commands::mod_library::analyze_import_sources,
            commands::mod_library::apply_conflict_order,
            commands::mod_library::apply_global_conflict_order,
            commands::mod_library::apply_mod_preset,
            commands::mod_library::apply_mod_remap,
            commands::mod_library::batch_update_mods,
            commands::mod_library::cancel_import_session,
            commands::mod_library::create_mod_category,
            commands::mod_library::create_mod_branch_group,
            commands::mod_library::create_mod_preset,
            commands::mod_library::delete_mod_category,
            commands::mod_library::delete_mod_preset,
            commands::mod_library::disable_mod,
            commands::mod_library::enable_mod,
            commands::mod_library::execute_import_session,
            commands::mod_library::get_mod_conflict_report,
            commands::mod_library::get_mod_library_status,
            commands::mod_library::get_mod_remap_details,
            commands::mod_library::get_mod_workspace_snapshot,
            commands::mod_library::refresh_mod_workspace_snapshot,
            commands::mod_library::install_mod_from_archive,
            commands::mod_library::install_mod_from_candidate,
            commands::mod_library::install_mod_branches,
            commands::mod_library::install_mod_from_folder,
            commands::mod_library::import_legacy_box_mods,
            commands::mod_library::list_installed_mods,
            commands::mod_library::list_mod_categories,
            commands::mod_library::list_mod_presets,
            commands::mod_library::move_conflict_participant,
            commands::mod_library::move_mod_library_item,
            commands::mod_library::move_mod_library_items,
            commands::mod_library::open_installed_mod_folder,
            commands::mod_library::preview_apply_conflict_order,
            commands::mod_library::preview_apply_global_conflict_order,
            commands::mod_library::preview_apply_mod_preset,
            commands::mod_library::preview_disable_mod,
            commands::mod_library::preview_enable_mod,
            commands::mod_library::preview_mod_import,
            commands::mod_library::preview_mod_remap,
            commands::mod_library::preview_restore_all_mods,
            commands::mod_library::preview_uninstall_mod,
            commands::mod_library::rename_mod_category,
            commands::mod_library::rename_mod_branch_group,
            commands::mod_library::rename_mod_preset,
            commands::mod_library::remove_mods_from_branch_group,
            commands::mod_library::replace_mod_library_order,
            commands::mod_library::refresh_game_mod_states,
            commands::mod_library::restore_mod_library_import_order,
            commands::mod_library::restore_all_mods,
            commands::mod_library::scan_legacy_box_mods,
            commands::mod_library::set_mod_preset_include_remaps,
            commands::mod_library::uninstall_mod,
            commands::mod_library::update_mod_metadata,
            commands::mod_library::update_mod_categories,
            commands::mod_library::update_mod_preset_from_current,
            commands::studio_preview::cancel_studio_batch_capture,
            commands::studio_preview::capture_batch_mod_studio_previews,
            commands::studio_preview::capture_mod_studio_preview,
            commands::studio_preview::delete_studio_preview_cover,
            commands::studio_preview::get_studio_plugin_status,
            commands::studio_preview::get_studio_preview_cover_full,
            commands::studio_preview::install_studio_plugin,
            commands::studio_preview::list_studio_preview_covers,
            commands::studio_preview::ping_studio_plugin,
            commands::studio_preview::restore_studio_armor,
            commands::studio_preview::run_studio_pre_b2_diagnostics,
            commands::studio_preview::send_studio_armor_command,
            commands::studio_preview::send_studio_pl_command,
            commands::studio_preview::set_studio_idle_stance_lock,
            commands::studio_preview::studio_diag_step_capture,
            commands::studio_preview::studio_diag_step_cleanup,
            commands::studio_preview::studio_diag_step_hot_load,
            commands::studio_preview::studio_diag_step_same_slot_overwrite,
            commands::studio_preview::studio_diag_step_settle_timing,
            commands::studio_preview::uninstall_studio_plugin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
