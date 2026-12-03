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

## 7. 仓库瘦身（2026-12-03 已完成并推送）

### 问题
本地对象库曾达 **13.1 GiB**，与远端 `main` 无共同祖先，必须整包推送全部历史。
GitHub 有 **单文件 100 MB 硬限制**（pre-receive 钩子直接拒绝，与仓库总大小无关），
历史中有 22 个 >100 MB 的 blob，合计 4984.74 MB，导致 `git push` 一律被断连
（`Connection closed by remote host`）。注意：`git push --dry-run` 同样会走上传
协商，所以 dry-run 失败不能证明是网络问题。

### 取证方法（可复用）
```powershell
git rev-list --objects --all > _allobj.txt
Get-Content _allobj.txt | git cat-file --batch-check='%(objecttype)|%(objectsize)|%(rest)' > _objinfo.txt
# 注意：PowerShell 里 -split '|' 是正则分支符，必须写 -split '\|'
```

### 结论
历史 9.3 GB 全是**构建产物 / 依赖缓存 / 模型权重 / 厂商二进制**，不是真源码：

| 来源 | 体积 |
|---|---|
| `tauri-app/src-tauri/target-student` | 2345 MB |
| `tauri-app/python-inference-service/packages` | 1040 MB |
| `node_modules` 各层 | 约 410 MB |
| 模型（TinyLlama gguf / ggml-small / onnx） | 约 1800 MB |
| `cuda-files/`（CUDA/cuDNN） | 约 1700 MB |
| `tauri-app/src-tauri/bin`（ffmpeg/ffprobe/ollama） | 305 MB |

只保留源码后：**240.87 MB / 3823 blob / 62 提交**，最大单文件 79.7 MB，可正常推送。

### 执行方式
用 Git 内置 `filter-branch --index-filter`（环境无 git-filter-repo）：

```powershell
$env:FILTER_BRANCH_SQUELCH_WARNING='1'
git filter-branch --force --index-filter "git rm -r --cached --ignore-unmatch -- 'path1' 'path2'" -- --branches
```

**关键坑：`:(glob)**/target-*` 这类 pathspec 在 index-filter 里不生效**，
第一遍用了 glob 写法的路径（node_modules、target-*）全部没被删掉，必须写**显式完整路径**。

`--index-filter` **不会动工作区**（`checkout-index` 只在 `--tree-filter` 分支里执行），
所以磁盘上的模型、ffmpeg、node_modules 都原样保留，仅影响历史。

### 现在的状态
- 分支 `feature/oem-themes` 已推送到远端，跟踪 `origin/feature/oem-themes`。
- `.gitignore` 新增一整段规则，把上述目录永久排除（`**/target-*/` 用来覆盖
  `target-student` / `target-license` / `target-server`，`**/target/` 匹配不到它们）。
- **完整旧历史备份在 `refs/backup/pre-slim-20261203`**（提交 `1252922`）。
  该 ref 存在期间对象库仍占 11.87 GiB；确认无需回溯后可执行
  `git update-ref -d refs/backup/pre-slim-20261203` + `git reflog expire --expire=now --all` +
  `git gc --prune=now --aggressive` 回收约 11 GB。
- 新克隆的仓库**不含**模型 / ffmpeg / CUDA / node_modules，需要按安装包或补丁包补齐。
