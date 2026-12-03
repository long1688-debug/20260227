# AI 手势弹窗渲染错误修复

## 任务要求

### 用户原始 QUERY
> AI手势打不开：TeacherWindow.vue:891 [TeacherWindow] 子组件渲染错误: TypeError: Cannot read properties of undefined (reading '_withKeys')
>     at AiGestureDialog.vue:33:21
>     at dialog.vue:70:15
>     at Proxy.<anonymous> (dialog-content.vue:25:7)
> TeacherWindow.vue:892 [TeacherWindow] 错误信息: render function
> TeacherWindow.vue:893 [TeacherWindow] 错误组件: ElDialogContent

### 明确调整
无

### 需求清单
- r1（must / content_quality）：定位 `_withKeys is undefined` 的根因，使 AI 手势弹窗能正常打开并渲染，不再抛渲染错误。
- r2（ideal / content_quality）：修复只针对根因，不破坏弹窗既有功能（手势列表/开关等）。

## 环境理解
- 项目：`F:\20260227\tauri-app`（Vue 3.3.11 + Element Plus 2.4.4 + Tauri v2）。
- 报错栈：`AiGestureDialog.vue:33:21` → `dialog.vue:70` → `dialog-content.vue:25`，错误组件为 `ElDialogContent`，说明 el-dialog 渲染默认插槽内容时执行 AiGestureDialog 的 render 函数。
- `_withKeys` 是 Vue 2 模板编译器为按键修饰符（如 `@keyup.enter`）生成的 helper 名称；Vue 3 运行时没有该变量，出现该错误通常意味着模板被 Vue 2 编译器编译，或组件走运行时模板编译且混用了两套 Vue。
- 运行方式：tauri dev，devUrl `http://127.0.0.1:5182`，frontendDist `../dist/teacher`。

## 规划及进度

### 当前计划
- [x] 定位 AiGestureDialog.vue 第 33 行及模板中的按键修饰符/编译异常
- [x] 确认是否存在 Vue 2/3 编译器或运行时混用（均 3.5.31，withKeys 正常导出，排除）
- [x] 实施最小修复并校验
- [x] 重建 dist/teacher

### 修复结果
- AiGestureDialog.vue:28-41「场景切换摄像头」：`v-model` 由未定义的 `newWakeWord` 改为已有的 `selectedCameraId`，占位文案改为「选择场景切换摄像头」，删除 `@keyup.enter="updateWakeWord"`（目标方法未定义，且摄像头选择不需要回车提交）。
- 校验：静态扫描模板 `_ctx.*` 未定义引用从 2 个降为 0（仅保留 `$slots/$attrs/$refs/$emit/$props/$el` 白名单）；渲染代码不再出现 newWakeWord/updateWakeWord；SFC parse+compileScript+compileTemplate 均通过。
- `npx vite build` 成功（1m26s），新主包 `dist/teacher/assets/main-DrGCiBFf.js`，产物中无旧字段残留。
- 未在真实窗口实测点击 AI 手势入口，需用户刷新窗口验证。

## 关键证据及证据分析
- 实际安装版本：vue / @vue/compiler-sfc / runtime-core 均 3.5.31（package.json 写 ^3.3.11）；`@vue/runtime-dom` 已导出 `withKeys`，预构建 `node_modules/.vite/deps/vue.js` 也包含该导出，排除版本缺失与缓存陈旧。
- `@vue/runtime-dom/dist/runtime-dom.esm-bundler.js:1842-1843`：`const withKeys = (fn, modifiers) => { const cache = fn._withKeys || (fn._withKeys = {}); ... }` —— 报错读取 `_withKeys` 实际是 **`fn` 为 undefined**，不是 helper 变量缺失。
- AiGestureDialog.vue:28-41 的「场景切换摄像头」块用 `v-model="newWakeWord"` 与 `@keyup.enter="updateWakeWord"`，但组件内 `newWakeWord`、`updateWakeWord` 均无定义（rg 仅命中第 29/33 行模板引用，script 无声明），编译后为 `withKeys(_ctx.updateWakeWord, ["enter"])`，`fn` 为 undefined → `fn._withKeys` 抛错，弹窗 render 失败。
- 该段代码与 `src/components/teacher-window/panels/SubtitlePanel.vue:482` 的唤醒词输入框写法雷同，属复制后未适配：此处控件应为摄像头选择，应绑定已有的 `selectedCameraId`（283 行声明），不应使用唤醒词字段。
- 其它组件（LayoutPanel、SubtitlePanel、PlaybackDialog 等）同用按键修饰符但目标方法均存在，故仅本组件崩。

## 工具使用与问题反馈
- 无

## 中间产物与文档
- 无