"""
精确计算 toolbar.html 三个状态的布局尺寸。
模拟 CSS box model 计算，考虑 padding/gap/margin/border。
"""

# ===== CSS 常量 =====
TOOLBAR_PAD_X = 16      # .toolbar padding 左右
TOOLBAR_PAD_Y = 10      # .toolbar padding 上下
TOOLBAR_GAP = 8         # .toolbar gap
TOOLBAR_BORDER = 1      # border 不算在 padding 内，但 box-sizing:border-box 下内容区已包含

DRAG_HANDLE_W = 32
DRAG_HANDLE_H = 32

ANNOTATE_PAD_X = 16     # annotate-toggle padding 左右
ANNOTATE_ICON_W = 18   # tool-icon 宽度
ANNOTATE_ICON_GAP = 6   # annotate-toggle 内部 gap
ANNOTATE_FONT = 14      # 字号
ANNOTATE_TEXT_W = 28    # "批注" 2字 × 14px（中文字符等宽约等于字号）
ANNOTATE_H = 36

TOOL_BTN_PAD_X = 14     # tool-btn padding 左右
TOOL_BTN_ICON_W = 18
TOOL_BTN_ICON_GAP = 6
TOOL_BTN_FONT = 14
TOOL_BTN_H = 36

# 各按钮文字宽度（中文字符数 × 字号，字号14px下中文字符实际渲染宽度≈字号本身）
BTN_TEXT_W = {
    '画笔': 2 * 14,      # 28
    '荧光': 2 * 14,      # 28
    '橡皮': 2 * 14,      # 28
    '选择': 2 * 14,      # 28
    '清屏': 2 * 14,      # 28
    '返回': 2 * 14,      # 28
}

DIVIDER_W = 1
DIVIDER_MARGIN_X = 4    # margin: 0 4px → 左右各 4px
DIVIDER_EFFECTIVE_W = DIVIDER_W + DIVIDER_MARGIN_X * 2  # 9

COLOR_GROUP_PAD_X = 4   # padding: 0 4px
COLOR_BTN_W = 24
COLOR_GAP = 8           # .color-group gap
NUM_COLORS = 6

COLLAPSE_BTN_W = 32
COLLAPSE_BTN_COLLAPSED_W = 56   # .toolbar.collapsed .collapse-btn
COLLAPSE_BTN_COLLAPSED_H = 56

# ===== 辅助函数 =====
def btn_width(text):
    """计算一个 tool-btn / annotate-toggle 的宽度"""
    if text == '批注':
        return ANNOTATE_PAD_X * 2 + ANNOTATE_ICON_W + ANNOTATE_ICON_GAP + ANNOTATE_TEXT_W
    return TOOL_BTN_PAD_X * 2 + TOOL_BTN_ICON_W + TOOL_BTN_ICON_GAP + BTN_TEXT_W.get(text, 28)

def color_group_width():
    """颜色选择区宽度 = padding + 所有按钮 + 间隙"""
    btns_total = NUM_COLORS * COLOR_BTN_W
    gaps_total = (NUM_COLORS - 1) * COLOR_GAP
    return COLOR_GROUP_PAD_X * 2 + btns_total + gaps_total

def toolbar_width(elements):
    """
    计算 toolbar 总内容宽度。
    elements: 可见子元素宽度列表
    toolbar 总宽 = padding-left + sum(elements) + gap*(n-1) + padding-right
    """
    n = len(elements)
    content_w = sum(elements)
    gaps = (n - 1) * TOOLBAR_GAP if n > 0 else 0
    return TOOLBAR_PAD_X * 2 + content_w + gaps

def toolbar_height(elements_h):
    """高度 = padding-top + max(子元素高度) + padding-bottom"""
    return TOOLBAR_PAD_Y * 2 + max(elements_h)

# ========== 状态1：收缩态 ==========
# 收缩态 .toolbar.collapsed：padding:0, gap:0, border-radius:50%
# 只显示 collapse-btn: 56×56
# 窗口需要匹配这个圆形按钮
collapsed_w = COLLAPSE_BTN_COLLAPSED_W  # 56
collapsed_h = COLLAPSE_BTN_COLLAPSED_H  # 56
# 但注意 .toolbar.collapsed padding=0, min-height=auto
# 窗口直接显示这个圆形，最小外接矩形就是 56×56
print("=" * 50)
print("状态1：收缩态")
print(f"  可见元素: collapse-btn = {COLLAPSE_BTN_COLLAPSED_W}×{COLLAPSE_BTN_COLLAPSED_H}")
print(f"  工具栏尺寸: {collapsed_w}×{collapsed_h}")
print(f"  建议窗口尺寸: {collapsed_w}×{collapsed_h}")

# ========== 状态2：展开态（无批注，isAnnotating=false） ==========
# 可见元素（从左到右）：
# 1. drag-handle (32)
# 2. annotate-toggle (84 = 16+18+6+28+16)
# 3. divider2 (9 = 1+4+4)
# 4. back-btn (66 = 14+18+6+28+14)
# 5. collapse-btn (32)
# hidden: toolsGroup, colorGroup, divider1, actionGroup

expanded_elements = [
    DRAG_HANDLE_W,               # 32
    btn_width('批注'),            # 84
    DIVIDER_EFFECTIVE_W,         # 9
    btn_width('返回'),            # 66
    COLLAPSE_BTN_W,              # 32
]
expanded_w = toolbar_width(expanded_elements)
expanded_h = toolbar_height([DRAG_HANDLE_H, ANNOTATE_H, TOOL_BTN_H, COLLAPSE_BTN_W])

print()
print("=" * 50)
print("状态2：展开态（无批注）")
print(f"  可见元素: drag(32) + annotate(84) + divider(9) + back(66) + collapse(32)")
print(f"  内容宽度: {sum(expanded_elements)}")
print(f"  gap: {(len(expanded_elements)-1)*TOOLBAR_GAP}")
print(f"  padding: {TOOLBAR_PAD_X*2}")
print(f"  工具栏尺寸: {expanded_w}×{expanded_h}")
print(f"  建议窗口尺寸: {expanded_w}×{expanded_h}")

# ========== 状态3：批注展开态（isAnnotating=true） ==========
# 可见元素（从左到右）：
# 1. drag-handle (32)
# 2. annotate-toggle (84) — 此时文字可能变成"关闭批注"(56px)? 但 id 没变
#    看 JS: label.textContent = '关闭批注' → 4字 × 14 = 56px
#    所以 annotate-toggle 宽 = 16+18+6+56+16 = 112
#    但之前我们按保守值算，先按"关闭批注"算
annotate_closed_w = ANNOTATE_PAD_X * 2 + ANNOTATE_ICON_W + ANNOTATE_ICON_GAP + (4 * 14)  # 112

# 3. divider1 (9)
# 4. tools-group (gap:8, 4个按钮)
#    pen(66) + highlighter(66) + eraser(66) + select(66)
#    tools-group 内部 gap: 8px, 4个按钮 → 3个gap
#    tools-group 宽 = 66+66+66+66 + 3*8 = 264+24 = 288
#    但 tools-group 本身没有 padding/margin
pen_w = btn_width('画笔')
highlighter_w = btn_width('荧光')
eraser_w = btn_width('橡皮')
select_w = btn_width('选择')
tools_group_w = pen_w + highlighter_w + eraser_w + select_w + 3 * TOOL_BTN_PAD_X * 0  # gap在toolbar里
# 等等，tools-group 是 display:flex, gap: 8px（看 CSS: .tools-group 没有定义，父级 .toolbar 有 gap:8px）
# 实际上 tools-group 是 inline-flex 或 flex 子元素，它的子元素之间的 gap 由 .toolbar 的 gap 控制
# 因为 tools-group 的子元素（button）也是 .toolbar 的 flex 子元素
# 所以 4个按钮 + 3个 gap(8) = 66*4 + 24 = 288

# 5. color-group (width = padding + 6*24 + 5*8 = 8 + 144 + 40 = 192)
color_w = color_group_width()  # 192

# 6. divider2 (9)
# 7. actionGroup: clear-btn (66)
clear_w = btn_width('清屏')

# 8. divider2 已经在上面了？等等 HTML 结构：
# <div class="divider hidden" id="divider1"></div> — 批注时 visible
# <div class="tools-group hidden" id="actionGroup"> — 批注时 hidden？不，看 JS
#   actionGroup 包含 clear-btn
# 让我重新看 HTML：
# 批注时：toolsGroup.classList.remove('hidden'), actionGroup.classList.remove('hidden'), divider1.classList.remove('hidden')
# 所以 actionGroup 的 clear-btn 也显示

# 9. back-btn (66)
# 10. collapse-btn (32)

annotating_elements = [
    DRAG_HANDLE_W,        # 32
    annotate_closed_w,    # 112 ("关闭批注" 4字)
    DIVIDER_EFFECTIVE_W,  # 9 (divider1)
    pen_w,                # 66
    highlighter_w,        # 66
    eraser_w,             # 66
    select_w,             # 66
    color_w,              # 192
    DIVIDER_EFFECTIVE_W,  # 9 (divider2)
    clear_w,              # 66
    btn_width('返回'),    # 66
    COLLAPSE_BTN_W,       # 32
]

# 等等，这里有问题。tools-group 的 4个按钮在 flex 容器中，它们和 toolbar 的其他子元素一起排成一行。
# 所以 gap 是在 toolbar 的子元素之间，不是在 tools-group 内部。
# 正确的方式：toolbar 有 12 个子元素（flex item），gap = 11 * 8 = 88
annotating_n = len(annotating_elements)
annotating_content_w = sum(annotating_elements)
annotating_gaps = (annotating_n - 1) * TOOLBAR_GAP
annotating_w = TOOLBAR_PAD_X * 2 + annotating_content_w + annotating_gaps
annotating_h = toolbar_height([DRAG_HANDLE_H, ANNOTATE_H, TOOL_BTN_H, color_group_width() and COLOR_BTN_W, COLLAPSE_BTN_W])

# 实际上 color-group 的 padding 和 height 不影响 toolbar 高度，toolbar 高度由 max(子元素高度) + padding 决定
# color-btn 高 24px，但父级 color-group align-items:center，所以 toolbar 高度由 36px 的按钮决定
annotating_h = TOOLBAR_PAD_Y * 2 + max(36, 32, 24)  # = 10*2 + 36 = 56

print()
print("=" * 50)
print("状态3：批注展开态")
print(f"  可见元素:")
print(f"    drag-handle = {DRAG_HANDLE_W}")
print(f"    annotate-toggle('关闭批注') = {annotate_closed_w}")
print(f"    divider1 = {DIVIDER_EFFECTIVE_W}")
print(f"    pen = {pen_w}, highlighter = {highlighter_w}, eraser = {eraser_w}, select = {select_w}")
print(f"    color-group(6色) = {color_w}")
print(f"    divider2 = {DIVIDER_EFFECTIVE_W}")
print(f"    clear-btn = {clear_w}")
print(f"    back-btn = {btn_width('返回')}")
print(f"    collapse-btn = {COLLAPSE_BTN_W}")
print(f"  内容总宽: {annotating_content_w}")
print(f"  gaps: {annotating_gaps}")
print(f"  padding: {TOOLBAR_PAD_X*2}")
print(f"  工具栏尺寸: {annotating_w}×{annotating_h}")
print(f"  建议窗口尺寸: {annotating_w}×{annotating_h}")

print()
print("=" * 50)
print("【汇总】三个状态建议窗口尺寸:")
print(f"  1. 收缩态:      {collapsed_w}×{collapsed_h}")
print(f"  2. 普通展开态:  {expanded_w}×{expanded_h}")
print(f"  3. 批注展开态:  {annotating_w}×{annotating_h}")
print(f"\n  字体偏差说明: 中文字符实际渲染宽度在不同系统/字体下可能±2-4px")
print(f"  建议窗口尺寸加 20-40px 余量确保不裁切:")
print(f"  1. 收缩态:      {collapsed_w}×{collapsed_h} (精确)")
print(f"  2. 普通展开态:  {expanded_w+20}×{expanded_h}")
print(f"  3. 批注展开态:  {annotating_w+40}×{annotating_h}")
