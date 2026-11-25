# ONVIF 命令注册修复（教师端与服务端）

## 任务要求

### 用户原始 QUERY
> 继续修复：把 get_onvif_device_info 和 get_onvif_profiles 注册到教师端与服务端两处命令列表。

### 明确调整
无

### 需求清单
- r1（must）：`get_onvif_device_info` 注册到教师端命令列表（main.rs `role-teacher` 分支 `generate_handler!`）。
- r2（must）：`get_onvif_device_info` 注册到服务端命令列表（main.rs `role-server` 分支 `generate_handler!`）。
- r3（must）：`get_onvif_profiles` 同时注册到上述两处列表。
- r4（must）：注册后前端调用参数与命令签名一致，不因注册产生 `ip`/`address` 参数不匹配。

## 环境理解
- 项目：`F:\20260227\tauri-app`（Tauri v2 + Vue3 + Rust）。
- 命令列表位于 `src-tauri/src/main.rs`：教师端 `generate_handler!` L730–1088，服务端 L1169–1362（学生端 1091、接收端 1365 等不涉及）。
- 同名命令有两份实现：
  - `src-tauri/src/onvif_discovery.rs`：`get_onvif_device_info(ip, port, username, password) -> OnvifDeviceInfo`、`get_onvif_profiles(ip, port, username, password) -> Vec<OnvifProfile>`（同一套 `ip` 参数，前端 `useRtspPlayer.js` 已按此调用）。
  - `src-tauri/src/ptz_commands.rs`（L4081）：同名 `get_onvif_device_info(address, ...)`，返回 `{success, device_info, onvif_url}`，当前未被注册。
- 前端调用点：`useRtspPlayer.js`（`ip` 参数，取 `manufacturer` 等字段）、`AddSourceDialog.vue`（L2325 传 `address`）。
- 两处列表目前均未注册这两个命令（也无 `get_onvif_profiles`），故前端报 command not found。

## 规划及进度
### 当前计划
- [x] 定位两份实现与前端调用点，确认参数口径
- [x] 教师端列表注册 `onvif_discovery::get_onvif_device_info` / `onvif_discovery::get_onvif_profiles`（main.rs L842-843）
- [x] 服务端列表注册同名两命令（main.rs L1281-1282）
- [x] 删除 `ptz_commands.rs` 中同名重复命令（48 行），解决 `tauri::command` 宏命名冲突导致的 E0428
- [x] 移除服务端列表中 `reload_tracker_model` / `set_tracker_conf_threshold`（属 `ptz-ai-track`，role-server 未启用，注册即编译失败）
- [x] 对齐 `AddSourceDialog.vue` 参数名（`address` → `ip`）
- [x] `cargo check` 校验教师端与服务端两个 feature 组合均通过

### 未解决项与下一步
- 无阻塞项。设备实测（真实摄像机 ONVIF 设备信息/流配置拉取）尚未执行，需接设备后在「添加信号源」与 RTSP 发现流程中验证。

## 关键证据及证据分析
- `grep -n onvif main.rs`：教师端仅 `onvif_discovery::test_rtsp_connection`（L1028）与 `onvif_discover_devices`（L1027），服务端无 `onvif_discovery::*` 注册。
- `useRtspPlayer.js` L241/L253/L308 均以 `{ip, port, username, password}` 调用，`get_onvif_profiles` 仅 `onvif_discovery.rs` 有实现 → 应注册该模块版本，保证两个命令参数口径一致。
- 首次编译 `role-teacher` 报 `E0428: __cmd__get_onvif_device_info 与 __tauri_command_name_get_onvif_device_info 被重复定义`，定位为 `ptz_commands.rs` 的同名 `#[tauri::command]`；删除该未注册实现后 teacher 编译通过（macOS/Win 下 Tauri 宏生成的命令辅助宏在全 crate 宏命名空间唯一）。
- 服务端编译另报 `cannot find macro __cmd__reload_tracker_model`（既存缺陷，非本次改动引入，`git diff` 仅 4 行新增）：两命令带 `#[cfg(feature = "ptz-ai-track")]`，而 role-server feature 列表不含 ptz-ai-track；`package.json` 的 `build:server` 也仅用 `--features role-server`，故从服务端列表移除这两条。
- 最终 `cargo check --features role-teacher` 通过（4m06s）、`cargo check --features role-server` 通过（3m17s）。
- `onvif_discovery.rs` 中两命令为真实 SOAP 实现（GetDeviceInformation / GetProfiles），非占位。

## 工具使用与问题反馈
- 待补充。

## 中间产物与文档
- 无