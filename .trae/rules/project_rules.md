# 项目规则与工程记忆

> 本文件是长期有效的工程约定与已验证事实，修改相关代码前请先读。

## 1. 构建与校验命令（Windows / PowerShell）

```powershell
# Rust 编译（注意：所有 [[bin]] 都带 required-features，必须指定角色 feature，
# 否则 cargo 一个 bin 都不编译，只输出 "Finished ... in 0.4s" 的空构建）
cd tauri-app\src-tauri
cargo build --release --features role-teacher --bin training-teaching-system

# 仅做类型检查（快，不改产物）
cargo check --features role-teacher --bin training-teaching-system

# 强制 build.rs 重跑（build.rs 有指纹缓存，改了 build.rs 后若产物没变化就清它）
cargo clean -p training-teaching-system --release

# GStreamer 插件清单一致性校验（提交前必跑）
node scripts/verify-gst-manifest.cjs --quiet      # 等价 npm run gst:verify

# 教师端安装包
cd tauri-app
npm run innosetup:build            # 含依赖检查
npm run innosetup:build:skip-check # 跳过依赖检查，直接 ISCC
```

角色 feature 与 bin 的对应关系：`role-teacher` / `role-student` / `role-receiver` /
`role-license` / `role-vms`，五个 bin 共用 `src/main.rs`。

## 2. GStreamer 插件清单（唯一真源）

`tauri-app/src-tauri/build.rs` 中的 `GST_RUNTIME_PLUGIN_MANIFEST` 是**唯一真源**，
共 74 项。它同时驱动三条复制路径：

1. `copy_gstreamer_dlls_to_target()` → `target/<profile>/lib/gstreamer-1.0`（开发运行）
2. `prune_unlisted_plugins()` → 删除上述目录中不在清单的历史遗留插件
3. `copy_gstreamer_dlls_for_bundle()` → `src-tauri/gstreamer_dlls/`（Tauri bundler 打包通道）

**规则：新增或更换任何 GStreamer 元素后，必须在本清单补上对应插件，然后跑
`node scripts/verify-gst-manifest.cjs`。** 脚本会扫描源码里的
`ElementFactory::make("...")` 与 `parse_launch("...")`，用 `gst-inspect-1.0`
反查插件归属并断言已列入清单。

**动态元素无法静态反查**，其依赖插件必须显式列入：`uridecodebin`、`decodebin`、
`playbin`、`autovideosink`、`autoaudiosink`、`typefind`。

**历史教训**：`gstrtmp.dll` 被 `rtmpsrc` 实际使用，但曾经在三份旧清单
（`RECORDING_PLUGINS` / `GST_MINIMAL_PLUGINS` / `RECORDING_DLLS`）里全部缺失，
属于「功能能跑但推流偶发失败」的隐形坑。`GST_MINIMAL_PLUGINS` 还写过
`gstdecodebin.dll` / `gstvideoconvert.dll` / `gstlamemp3.dll` / `gstfaac.dll`
这类发行版根本不存在文件名，属于无效条目。

`GST_MINIMAL_PLUGINS` 现已无任何调用点（打包复制统一改用真源清单），
保留仅为历史参考。

## 3. 安装包结构规则（5 包）

`installer-teacher.iss` / `installer-student.iss` / `installer-receiver.iss` /
`installer-license.iss` / `installer-patch.iss`

- **教师端不打包文档**：`README.md`、`LICENSE.md` 已从 `[Files]` 整段移除，不要再加回来。
- 可选大体积模型（`ggml-small.bin` 语音、`rtmpose-t.onnx` 姿态、
  `TinyLlama-*.gguf` 问答）已移到 `installer-patch.iss` 扩展补丁包，缺失时功能自动降级。
- 教师端只装 `yolox_s.onnx` + `yolox_nano.onnx`。
- 根目录 `*.dll` 资源排除 onnxruntime 的 cuda / tensorrt provider。

## 4. 体积基线（release，用于回归对比）

构建产物（`tauri-app/target/release`）：

| 项 | 数量 | 体积 |
|---|---|---|
| GStreamer 插件（裁剪前） | 271 | 119.69 MB |
| GStreamer 插件（裁剪后，target） | 74 | 11.88 MB |
| GStreamer 插件（裁剪后，bundler 通道） | 74 | 11.88 MB |
| `training-teaching-system.exe`（教师端） | 1 | 139.44 MB |
| `training-teaching-student.exe`（学生端） | 1 | 91.19 MB |
| `training-teaching-receiver.exe`（接收端） | 1 | 93.92 MB |
| `training-teaching-license.exe`（授权端） | 1 | 26.58 MB |
| `bin/ffmpeg.exe` | 1 | 139.1 MB |
| `bin/ffprobe.exe` | 1 | 138.9 MB |

安装包（仓库根目录）：

| 包 | 体积 |
|---|---|
| `TrainingTeachingSystem-Teacher-Setup-2.0.0.exe` | 552.09 MB |
| `TrainingTeachingSystem-Student-Setup-2.0.0.exe` | 195.63 MB |
| `TrainingTeachingSystem-Receiver-Setup-2.0.0.exe` | 195.90 MB |
| `TrainingTeachingLicense-Setup-2.0.0.exe` | 17.76 MB |
| `TrainingTeachingSystem-Patch-Setup-2.0.0.exe` | 1627.80 MB |

GStreamer 裁剪净省约 108 MB 原始体积（安装包内约省 40–50 MB）。

全量重编译耗时（`cargo clean` 之后）：教师端 15m21s，学生端 4m45s，
接收端 5m10s，授权端 3m14s；`build-multi-installer.cjs` 五包合计约 15 分钟。

### 构建操作注意事项

**不要在构建正在运行的同一个终端里执行其他命令。** 在该终端执行任意命令会
直接杀掉后台构建进程（表现为日志停在 build.rs 输出处、没有 `Finished` 行、
`target` 中缺少对应 exe）。构建期间只应通过状态查询接口轮询，不要另起命令。

## 5. 已知待取证项（未做，勿擅自改）

- 根目录 158 个 DLL 中有一批疑似无关的 GStreamer 附带库：
  `SvtAv1Enc.dll` 15.97 MB、`rsvg-2-2.dll` 11.3 MB、`gtk-4-1.dll` 10.06 MB、
  `vvdec.dll` 2.4 MB，合计约 40 MB。它们由 `copy_dlls_from_dir` 整目录复制带入，
  对应插件均不在清单内。收敛前必须先做「导入表依赖闭包」取证
  （exe + 74 个插件 + 保留 DLL 谁真正 import 了它们），漏判会导致启动崩溃。
- `bin/ffprobe.exe`（138.9 MB）是否真被运行时调用待确认；若只是 ffmpeg 附带品，
  单这一项可再省一个大包。

## 6. 版本库边界

`.gitignore` 已忽略：`training/yolov8n.pt`（ultralytics 自动下载的基础权重）、
`.security/`（IDE 扫描配置）、`server/license_data/keys/*private_key*.pem`（Ed25519 私钥）、
`tauri-app/models/rvm_mobilenetv3_fp32.onnx` 与 `isnet_rmbg.onnx`（GPL/限制商用模型）。
