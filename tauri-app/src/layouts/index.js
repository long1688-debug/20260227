// 布局入口
// 构建期通过 vite 别名 @oem 指向 src/oem/<VITE_OEM>，因此这里只引入"当前 OEM"
// 的布局与品牌信息，其余 OEM 目录不会被打包。
// 切换 OEM：设置环境变量 VITE_OEM=default|oem1|oem2|oem3（或用对应 build 脚本），无需改代码。
import '@oem/theme.scss'
import Layout from '@oem/Layout.vue'
import brand from '@oem/brand.js'

export const resolveLayout = () => Layout

export default Layout
export { brand }
