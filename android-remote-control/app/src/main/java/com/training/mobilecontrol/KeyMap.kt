package com.training.mobilecontrol

import android.view.KeyEvent

/** Windows 虚拟键：ext = 是否需要 KEYEVENTF_EXTENDEDKEY */
data class WinKey(val vk: Int, val ext: Boolean = false)

/**
 * Android KeyEvent → Windows 虚拟键码（VK_*）。
 * 无法映射的按键返回 null（调用方可回退为 text 事件或忽略）。
 */
object KeyMap {

    fun map(code: Int): WinKey? = when (code) {
        KeyEvent.KEYCODE_A -> WinKey('A'.code)
        KeyEvent.KEYCODE_B -> WinKey('B'.code)
        KeyEvent.KEYCODE_C -> WinKey('C'.code)
        KeyEvent.KEYCODE_D -> WinKey('D'.code)
        KeyEvent.KEYCODE_E -> WinKey('E'.code)
        KeyEvent.KEYCODE_F -> WinKey('F'.code)
        KeyEvent.KEYCODE_G -> WinKey('G'.code)
        KeyEvent.KEYCODE_H -> WinKey('H'.code)
        KeyEvent.KEYCODE_I -> WinKey('I'.code)
        KeyEvent.KEYCODE_J -> WinKey('J'.code)
        KeyEvent.KEYCODE_K -> WinKey('K'.code)
        KeyEvent.KEYCODE_L -> WinKey('L'.code)
        KeyEvent.KEYCODE_M -> WinKey('M'.code)
        KeyEvent.KEYCODE_N -> WinKey('N'.code)
        KeyEvent.KEYCODE_O -> WinKey('O'.code)
        KeyEvent.KEYCODE_P -> WinKey('P'.code)
        KeyEvent.KEYCODE_Q -> WinKey('Q'.code)
        KeyEvent.KEYCODE_R -> WinKey('R'.code)
        KeyEvent.KEYCODE_S -> WinKey('S'.code)
        KeyEvent.KEYCODE_T -> WinKey('T'.code)
        KeyEvent.KEYCODE_U -> WinKey('U'.code)
        KeyEvent.KEYCODE_V -> WinKey('V'.code)
        KeyEvent.KEYCODE_W -> WinKey('W'.code)
        KeyEvent.KEYCODE_X -> WinKey('X'.code)
        KeyEvent.KEYCODE_Y -> WinKey('Y'.code)
        KeyEvent.KEYCODE_Z -> WinKey('Z'.code)

        KeyEvent.KEYCODE_0 -> WinKey('0'.code)
        KeyEvent.KEYCODE_1 -> WinKey('1'.code)
        KeyEvent.KEYCODE_2 -> WinKey('2'.code)
        KeyEvent.KEYCODE_3 -> WinKey('3'.code)
        KeyEvent.KEYCODE_4 -> WinKey('4'.code)
        KeyEvent.KEYCODE_5 -> WinKey('5'.code)
        KeyEvent.KEYCODE_6 -> WinKey('6'.code)
        KeyEvent.KEYCODE_7 -> WinKey('7'.code)
        KeyEvent.KEYCODE_8 -> WinKey('8'.code)
        KeyEvent.KEYCODE_9 -> WinKey('9'.code)

        // 功能键 F1~F12（131..142 连续）
        in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F12 ->
            WinKey(0x70 + (code - KeyEvent.KEYCODE_F1))

        // 数字小键盘
        in KeyEvent.KEYCODE_NUMPAD_0..KeyEvent.KEYCODE_NUMPAD_9 ->
            WinKey(0x60 + (code - KeyEvent.KEYCODE_NUMPAD_0))
        KeyEvent.KEYCODE_NUMPAD_DIVIDE -> WinKey(0x6F)
        KeyEvent.KEYCODE_NUMPAD_MULTIPLY -> WinKey(0x6A)
        KeyEvent.KEYCODE_NUMPAD_SUBTRACT -> WinKey(0x6D)
        KeyEvent.KEYCODE_NUMPAD_ADD -> WinKey(0x6B)
        KeyEvent.KEYCODE_NUMPAD_DOT -> WinKey(0x6E)
        KeyEvent.KEYCODE_NUMPAD_ENTER -> WinKey(0x0D)
        KeyEvent.KEYCODE_NUMPAD_EQUALS -> WinKey(0xBB)

        // 编辑与导航
        KeyEvent.KEYCODE_ENTER -> WinKey(0x0D)
        KeyEvent.KEYCODE_TAB -> WinKey(0x09)
        KeyEvent.KEYCODE_SPACE -> WinKey(0x20)
        KeyEvent.KEYCODE_DEL -> WinKey(0x08)            // 退格
        KeyEvent.KEYCODE_FORWARD_DEL -> WinKey(0x2E, ext = true)
        KeyEvent.KEYCODE_ESCAPE -> WinKey(0x1B)
        KeyEvent.KEYCODE_INSERT -> WinKey(0x2D, ext = true)
        KeyEvent.KEYCODE_PAGE_UP -> WinKey(0x21, ext = true)
        KeyEvent.KEYCODE_PAGE_DOWN -> WinKey(0x22, ext = true)
        KeyEvent.KEYCODE_MOVE_HOME -> WinKey(0x24, ext = true)
        KeyEvent.KEYCODE_MOVE_END -> WinKey(0x23, ext = true)

        // 方向键
        KeyEvent.KEYCODE_DPAD_UP -> WinKey(0x26, ext = true)
        KeyEvent.KEYCODE_DPAD_DOWN -> WinKey(0x28, ext = true)
        KeyEvent.KEYCODE_DPAD_LEFT -> WinKey(0x25, ext = true)
        KeyEvent.KEYCODE_DPAD_RIGHT -> WinKey(0x27, ext = true)
        KeyEvent.KEYCODE_DPAD_CENTER -> WinKey(0x0D)

        // 修饰键
        KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.KEYCODE_SHIFT_RIGHT -> WinKey(0x10)
        KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.KEYCODE_CTRL_RIGHT -> WinKey(0x11)
        KeyEvent.KEYCODE_ALT_LEFT, KeyEvent.KEYCODE_ALT_RIGHT -> WinKey(0x12)
        KeyEvent.KEYCODE_META_LEFT, KeyEvent.KEYCODE_META_RIGHT -> WinKey(0x5B, ext = true)
        KeyEvent.KEYCODE_CAPS_LOCK -> WinKey(0x14)
        KeyEvent.KEYCODE_NUM_LOCK -> WinKey(0x90)
        KeyEvent.KEYCODE_SCROLL_LOCK -> WinKey(0x91)
        KeyEvent.KEYCODE_FUNCTION -> WinKey(0x5B, ext = true)

        // 标点符号
        KeyEvent.KEYCODE_GRAVE -> WinKey(0xC0)
        KeyEvent.KEYCODE_MINUS -> WinKey(0xBD)
        KeyEvent.KEYCODE_EQUALS -> WinKey(0xBB)
        KeyEvent.KEYCODE_LEFT_BRACKET -> WinKey(0xDB)
        KeyEvent.KEYCODE_RIGHT_BRACKET -> WinKey(0xDD)
        KeyEvent.KEYCODE_BACKSLASH -> WinKey(0xDC)
        KeyEvent.KEYCODE_SEMICOLON -> WinKey(0xBA)
        KeyEvent.KEYCODE_APOSTROPHE -> WinKey(0xDE)
        KeyEvent.KEYCODE_COMMA -> WinKey(0xBC)
        KeyEvent.KEYCODE_PERIOD -> WinKey(0xBE)
        KeyEvent.KEYCODE_SLASH -> WinKey(0xBF)

        // 其它常用
        KeyEvent.KEYCODE_MENU -> WinKey(0x5D, ext = true)
        KeyEvent.KEYCODE_SYSRQ -> WinKey(0x2C, ext = true)   // PrintScreen
        KeyEvent.KEYCODE_BREAK -> WinKey(0x13)               // Pause
        KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> WinKey(0x13)

        else -> null
    }
}
