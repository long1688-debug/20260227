package com.training.mobilecontrol

/**
 * 构建标识。
 *
 * 手机连不上 adb、装的是哪个包全靠人记。以前这个号写死在
 * [ControlActivity] 里（"0929-1540"），于是每个包都报同一个号——
 * 真机联调时根本没法确认手机上装的是新包还是旧包，为此白跑过好几轮
 * （明明手机装的是三小时前的包，浮层报的号却和最新包一模一样）。
 *
 * 现在由 `app/build.gradle` 的 `buildConfigField` 在编译期生成真实
 * 时间戳，并且随心跳上报到教师端控制台，不用拍照也能确认。
 */
object BuildInfo {
    /** 编译期生成，形如 "1009-2030" */
    val stamp: String = BuildConfig.BUILD_STAMP
}
