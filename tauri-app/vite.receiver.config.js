import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import react from '@vitejs/plugin-react'
import path from 'path'
import { renameSync, existsSync } from 'fs'

export default defineConfig({
  plugins: [
    vue(),
    react(),
    {
      name: 'rename-to-index-html',
      closeBundle() {
        const from = path.resolve(__dirname, 'dist/receiver/index.receiver.html')
        const to = path.resolve(__dirname, 'dist/receiver/index.html')
        if (existsSync(from)) {
          renameSync(from, to)
          console.log('[rename] index.receiver.html -> index.html')
        }
      }
    }
  ],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
      '@oem': path.resolve(__dirname, './src/oem', process.env.VITE_OEM || 'default'),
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
    outDir: 'dist/receiver',
    assetsDir: 'assets',
    emptyOutDir: true,
    rollupOptions: {
      input: path.resolve(__dirname, 'index.receiver.html')
    },
    commonjsOptions: {
      include: [/node_modules/]
    },
    chunkSizeWarningLimit: 10000,
  },
})
