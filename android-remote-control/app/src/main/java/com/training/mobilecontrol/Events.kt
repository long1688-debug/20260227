package com.training.mobilecontrol

import org.json.JSONObject

/**
 * 输入事件构造。
 *
 * 事件字段与教师端 mobile_control.rs 的 InputEvent 对应：
 *  - move(x, y)          归一化坐标 0~1
 *  - down / up(button)   button: 0 左 / 1 中 / 2 右
 *  - wheel(delta)        Windows 滚轮增量（120 为一格）
 *  - key(vk, down, ext)  Windows 虚拟键码
 *  - text(s)             逐字符输入（ASCII 可打印）
 */
object Events {

    fun move(x: Float, y: Float): JSONObject =
        JSONObject().put("kind", "move").put("x", x.toDouble()).put("y", y.toDouble())

    fun down(button: Int = 0): JSONObject =
        JSONObject().put("kind", "down").put("button", button)

    fun up(button: Int = 0): JSONObject =
        JSONObject().put("kind", "up").put("button", button)

    fun click(button: Int = 0): List<JSONObject> = listOf(down(button), up(button))

    fun wheel(delta: Int): JSONObject =
        JSONObject().put("kind", "wheel").put("delta", delta)

    fun key(vk: Int, down: Boolean, ext: Boolean = false): JSONObject =
        JSONObject()
            .put("kind", "key")
            .put("vk", vk)
            .put("down", down)
            .put("ext", ext)

    fun keyClick(vk: Int, ext: Boolean = false): List<JSONObject> =
        listOf(key(vk, true, ext), key(vk, false, ext))

    fun text(s: String): JSONObject =
        JSONObject().put("kind", "text").put("text", s)
}
