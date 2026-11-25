import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import react from '@vitejs/plugin-react'
import path from 'path'
import { renameSync, existsSync } from 'fs'

export default defineConfig({
  publicDir: 'public-license',
  plugins: [
    vue(),
    react(),
    {
      name: 'rename-to-index-html',
      closeBundle() {
        const from = path.resolve(__dirname, 'dist/license/index.license.html')
        const to = path.resolve(__dirname, 'dist/license/index.html')
        if (existsSync(from)) {
          renameSync(from, to)
          console.log('[rename] index.license.html -> index.html')
        }
      }
    }
  ],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
    modules: [
      path.resolve(__dirname, '../node_modules'),
      'node_modules'
    ]
  },
  optimizeDeps: {
    include: ['@xenova/transformers', 'onnxruntime-web']
  },
  worker: {
    format: 'es'
  },
  server: {
    host: '0.0.0.0',
    port: 5181,
    strictPort: true,
    historyApiFallback: true,
  },
  build: {
    outDir: 'dist/license',
    assetsDir: 'assets',
    emptyOutDir: true,
    rollupOptions: {
      input: path.resolve(__dirname, 'index.license.html')
    },
    commonjsOptions: {
      include: [/node_modules/]
    },
    chunkSizeWarningLimit: 10000,
  },
})
