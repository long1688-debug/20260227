import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import path from 'path'
import fs from 'fs'

// MediaPipe 路径配置（统一管理）
const MEDIAPIPE_PATHS = {
  hands: path.join(__dirname, 'node_modules', '@mediapipe', 'hands'),
  pose: path.join(__dirname, 'node_modules', '@mediapipe', 'pose'),
  camera_utils: path.join(__dirname, 'node_modules', '@mediapipe', 'camera_utils'),
  drawing_utils: path.join(__dirname, 'node_modules', '@mediapipe', 'drawing_utils'),
}

// 复制文件的辅助函数
function copyDir(src, dest) {
  if (!fs.existsSync(dest)) {
    fs.mkdirSync(dest, { recursive: true })
  }
  const entries = fs.readdirSync(src, { withFileTypes: true })
  for (const entry of entries) {
    const srcPath = path.join(src, entry.name)
    const destPath = path.join(dest, entry.name)
    if (entry.isDirectory()) {
      copyDir(srcPath, destPath)
    } else {
      fs.copyFileSync(srcPath, destPath)
    }
  }
}

// https://vitejs.dev/config/
export default defineConfig({
  plugins: [
    vue(),
    // 开发环境中间件：从项目根目录的 models/ 目录提供 ONNX 模型文件
    // 生产环境通过 Tauri assetProtocol 从 $APPDATA 提供
    {
      name: 'serve-models',
      configureServer(server) {
        server.middlewares.use('/models/', (req, res, next) => {
          const filename = decodeURIComponent(req.url.split('?')[0].slice(1))
          const filePath = path.join(__dirname, 'models', filename)

          if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
            const ext = path.extname(filePath).toLowerCase()
            const mimeTypes = {
              '.onnx': 'application/octet-stream',
              '.bin': 'application/octet-stream',
              '.json': 'application/json',
              '.jinja': 'text/plain',
              '.txt': 'text/plain',
            }
            const mime = mimeTypes[ext] || 'application/octet-stream'
            res.setHeader('Content-Type', mime)
            res.setHeader('Content-Length', fs.statSync(filePath).size)
            res.setHeader('Access-Control-Allow-Origin', '*')
            res.setHeader('Cache-Control', 'public, max-age=31536000')
            fs.createReadStream(filePath).pipe(res)
          } else {
            console.warn('[Models] 文件不存在:', filePath)
            res.statusCode = 404
            res.end('Model file not found')
          }
        })
      }
    },
    // onnxruntime-web WASM 文件中间件
    // 拦截 /ort/ 请求，直接以正确 MIME 类型提供 .mjs/.wasm 文件
    {
      name: 'serve-ort-wasm',
      configureServer(server) {
        server.middlewares.use('/ort/', (req, res, next) => {
          const filename = decodeURIComponent(req.url.split('?')[0].slice(1))
          const filePath = path.join(__dirname, 'public', 'ort', filename)

          if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
            const ext = path.extname(filePath).toLowerCase()
            const mimeMap = {
              '.wasm': 'application/wasm',
              '.mjs': 'application/javascript',
              '.js': 'application/javascript',
            }
            const mime = mimeMap[ext] || 'application/octet-stream'
            res.setHeader('Content-Type', mime)
            res.setHeader('Content-Length', fs.statSync(filePath).size)
            res.setHeader('Cache-Control', 'public, max-age=31536000')
            fs.createReadStream(filePath).pipe(res)
          } else {
            console.warn('[ORT WASM] 文件不存在:', filePath)
            res.statusCode = 404
            res.end('File not found')
          }
        })
      }
    },
    // MediaPipe 文件中间件（仅开发环境）
    {
      name: 'serve-mediapipe',
      configureServer(server) {
        server.middlewares.use('/mediapipe', (req, res, next) => {
          const urlPath = decodeURIComponent(req.url.slice(1))
          const parts = urlPath.split('/')
          if (parts.length < 2) {
            next()
            return
          }

          const libName = parts[0]
          const fileName = parts.slice(1).join('/')
          const basePath = MEDIAPIPE_PATHS[libName]

          if (!basePath) {
            next()
            return
          }

          const filePath = path.join(basePath, fileName)
          if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
            const ext = path.extname(filePath).toLowerCase()
            const mimeMap = {
              '.js': 'application/javascript',
              '.mjs': 'application/javascript',
              '.wasm': 'application/wasm',
              '.bin': 'application/octet-stream',
              '.data': 'application/octet-stream',
              '.tflite': 'application/octet-stream',
              '.txt': 'text/plain',
            }
            const mime = mimeMap[ext] || 'application/octet-stream'
            res.setHeader('Content-Type', mime)
            res.setHeader('Content-Length', fs.statSync(filePath).size)
            fs.createReadStream(filePath).pipe(res)
          } else {
            next()
          }
        })
      }
    },
    // 构建时复制 MediaPipe 文件（独立插件，dev 和 build 都执行）
    {
      name: 'copy-mediapipe-files',
      apply: 'build',  // 仅在构建时执行
      writeBundle() {
        const distDir = path.join(__dirname, 'dist', 'teacher')
        const mediapipeDest = path.join(distDir, 'mediapipe')

        for (const [libName, srcPath] of Object.entries(MEDIAPIPE_PATHS)) {
          if (fs.existsSync(srcPath)) {
            const destPath = path.join(mediapipeDest, libName)
            copyDir(srcPath, destPath)
            console.log(`[MediaPipe] 已复制 ${libName} 到 ${destPath}`)
          }
        }
      }
    }
  ],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
      // OEM 入口：构建期由 VITE_OEM 决定指向 src/oem/<name>，
      // 只打包当前 OEM 的布局/主题/品牌，其余 OEM 目录不进入产物。
      '@oem': path.resolve(__dirname, './src/oem', process.env.VITE_OEM || 'default'),
    },
    // 支持从父目录的 node_modules 解析模块
    modules: [
      path.resolve(__dirname, '../node_modules'),
      'node_modules'
    ]
  },
  optimizeDeps: {
    include: ['@xenova/transformers', 'onnxruntime-web']
  },
  // Worker 配置
  worker: {
    format: 'es'
  },
  server: {
    host: '0.0.0.0',  // 允许外部访问
    port: 5182,  // 修改为5182避免端口冲突
    strictPort: false,  // 允许自动选择下一个可用端口
    historyApiFallback: true,
    proxy: {
      '/api': {
        target: process.env.VUE_APP_API_BASE_URL || 'http://localhost:8080',
        changeOrigin: true,
        secure: false,
        rewrite: (path) => path.replace(/^\/api/, '')  // 移除 /api 前缀，因为后端不需要
      },
      '/index/api': {
        target: 'http://127.0.0.1:801',
        changeOrigin: true,
        secure: false
      },
      '/live': {
        target: 'http://127.0.0.1:801',
        changeOrigin: true,
        secure: false
      },
      '/webrtc': {
        target: process.env.VUE_APP_WS_BASE_URL || 'ws://localhost:8080',
        ws: true,  // 启用 WebSocket 代理
        changeOrigin: true,
        secure: false
      },
      '/remote': {
        target: process.env.VUE_APP_WS_BASE_URL || 'ws://localhost:8080',
        ws: true,  // 启用 WebSocket 代理
        changeOrigin: true,
        secure: false
      }
    }
  },
  build: {
    outDir: 'dist/teacher',
    assetsDir: 'assets',
    emptyOutDir: true,
    // 启用 CSS 代码分割，提升首次加载性能
    cssCodeSplit: true,
    // 启用源代码映射便于调试（生产可考虑关闭）
    sourcemap: false,
    // 多页面入口：主界面 + 桌面批注层
    // toolbar 已改为独立 exe（toolbar-tool），不再由主程序 vite 打包
    rollupOptions: {
      input: {
        main: path.resolve(__dirname, 'index.html'),
        annotation: path.resolve(__dirname, 'annotation.html'),

      },
      // 分包策略：将大体积库独立打包
      output: {
        manualChunks: {
          // Vue 核心
          'vue-vendor': ['vue', 'vue-router', 'pinia'],
          // Element Plus 组件库
          'element-plus': ['element-plus'],
          // 视频相关
          'video-vendor': ['flv.js', 'hls.js'],
          // AI/ML 相关（按需加载）
          'ai-vendor': ['onnxruntime-web', '@xenova/transformers'],
        },
      },
    },
    // 预构建依赖
    commonjsOptions: {
      include: [/node_modules/]
    },
    // 增大 chunk 大小警告阈值，支持大模型文件
    chunkSizeWarningLimit: 10000,
    // 压缩配置
    minify: 'terser',
    terserOptions: {
      compress: {
        drop_console: true,  // 生产环境移除 console
        drop_debugger: true,
      },
    },
  },
})
