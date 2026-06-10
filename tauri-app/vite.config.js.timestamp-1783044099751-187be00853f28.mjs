// vite.config.js
import { defineConfig } from "file:///F:/20260227/tauri-app/node_modules/vite/dist/node/index.js";
import vue from "file:///F:/20260227/tauri-app/node_modules/@vitejs/plugin-vue/dist/index.mjs";
import react from "file:///F:/20260227/tauri-app/node_modules/@vitejs/plugin-react/dist/index.js";
import path from "path";
import fs from "fs";
var __vite_injected_original_dirname = "F:\\20260227\\tauri-app";
var vite_config_default = defineConfig({
  plugins: [
    vue(),
    react(),
    // 开发环境中间件：从项目根目录的 models/ 目录提供 ONNX 模型文件
    // 生产环境通过 Tauri assetProtocol 从 $APPDATA 提供
    {
      name: "serve-models",
      configureServer(server) {
        server.middlewares.use("/models", (req, res, next) => {
          const filePath = path.join(__vite_injected_original_dirname, "models", decodeURIComponent(req.url.slice(1) || req.url));
          if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
            const ext = path.extname(filePath).toLowerCase();
            const mimeTypes = { ".onnx": "application/octet-stream", ".bin": "application/octet-stream" };
            res.setHeader("Content-Type", mimeTypes[ext] || "application/octet-stream");
            res.setHeader("Content-Length", fs.statSync(filePath).size);
            fs.createReadStream(filePath).pipe(res);
          } else {
            next();
          }
        });
      }
    },
    // onnxruntime-web WASM 文件中间件
    // 拦截 /ort/ 请求，直接以正确 MIME 类型提供 .mjs/.wasm 文件
    // 避免 Vite 将 .mjs 当作模块导入处理（/public 文件不允许被 import）
    {
      name: "serve-ort-wasm",
      configureServer(server) {
        server.middlewares.use("/ort", (req, res, next) => {
          const filename = decodeURIComponent(req.url.split("?")[0].slice(1) || req.url);
          const filePath = path.join(__vite_injected_original_dirname, "public", "ort", filename);
          if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
            const ext = path.extname(filePath).toLowerCase();
            const mimeMap = {
              ".mjs": "application/javascript",
              ".wasm": "application/wasm",
              ".js": "application/javascript"
            };
            const mime = mimeMap[ext] || "application/octet-stream";
            res.setHeader("Content-Type", mime);
            res.setHeader("Content-Length", fs.statSync(filePath).size);
            fs.createReadStream(filePath).pipe(res);
          } else {
            next();
          }
        });
      }
    }
  ],
  resolve: {
    alias: {
      "@": path.resolve(__vite_injected_original_dirname, "./src")
    },
    // 支持从父目录的 node_modules 解析模块
    modules: [
      path.resolve(__vite_injected_original_dirname, "../node_modules"),
      "node_modules"
    ]
  },
  optimizeDeps: {
    include: ["@xenova/transformers", "onnxruntime-web"]
  },
  // Worker 配置
  worker: {
    format: "es"
  },
  server: {
    host: "0.0.0.0",
    // 允许外部访问
    port: 5181,
    // 修改为5181避免端口冲突
    strictPort: false,
    // 端口被占用时自动选择其他端口
    historyApiFallback: true,
    proxy: {
      "/api": {
        target: process.env.VUE_APP_API_BASE_URL || "http://localhost:8080",
        changeOrigin: true,
        secure: false,
        rewrite: (path2) => path2.replace(/^\/api/, "")
        // 移除 /api 前缀，因为后端不需要
      },
      "/index/api": {
        target: "http://127.0.0.1:801",
        changeOrigin: true,
        secure: false
      },
      "/live": {
        target: "http://127.0.0.1:801",
        changeOrigin: true,
        secure: false
      },
      "/webrtc": {
        target: process.env.VUE_APP_WS_BASE_URL || "ws://localhost:8080",
        ws: true,
        // 启用 WebSocket 代理
        changeOrigin: true,
        secure: false
      },
      "/remote": {
        target: process.env.VUE_APP_WS_BASE_URL || "ws://localhost:8080",
        ws: true,
        // 启用 WebSocket 代理
        changeOrigin: true,
        secure: false
      }
    }
  },
  build: {
    outDir: "dist",
    assetsDir: "assets",
    emptyOutDir: true,
    // 预构建依赖
    commonjsOptions: {
      include: [/node_modules/]
    },
    // 增大 chunk 大小警告阈值，支持大模型文件
    chunkSizeWarningLimit: 1e4
  }
});
export {
  vite_config_default as default
};
//# sourceMappingURL=data:application/json;base64,ewogICJ2ZXJzaW9uIjogMywKICAic291cmNlcyI6IFsidml0ZS5jb25maWcuanMiXSwKICAic291cmNlc0NvbnRlbnQiOiBbImNvbnN0IF9fdml0ZV9pbmplY3RlZF9vcmlnaW5hbF9kaXJuYW1lID0gXCJGOlxcXFwyMDI2MDIyN1xcXFx0YXVyaS1hcHBcIjtjb25zdCBfX3ZpdGVfaW5qZWN0ZWRfb3JpZ2luYWxfZmlsZW5hbWUgPSBcIkY6XFxcXDIwMjYwMjI3XFxcXHRhdXJpLWFwcFxcXFx2aXRlLmNvbmZpZy5qc1wiO2NvbnN0IF9fdml0ZV9pbmplY3RlZF9vcmlnaW5hbF9pbXBvcnRfbWV0YV91cmwgPSBcImZpbGU6Ly8vRjovMjAyNjAyMjcvdGF1cmktYXBwL3ZpdGUuY29uZmlnLmpzXCI7aW1wb3J0IHsgZGVmaW5lQ29uZmlnIH0gZnJvbSAndml0ZSdcclxuaW1wb3J0IHZ1ZSBmcm9tICdAdml0ZWpzL3BsdWdpbi12dWUnXHJcbmltcG9ydCByZWFjdCBmcm9tICdAdml0ZWpzL3BsdWdpbi1yZWFjdCdcclxuaW1wb3J0IHBhdGggZnJvbSAncGF0aCdcclxuaW1wb3J0IGZzIGZyb20gJ2ZzJ1xyXG5cclxuLy8gaHR0cHM6Ly92aXRlanMuZGV2L2NvbmZpZy9cclxuZXhwb3J0IGRlZmF1bHQgZGVmaW5lQ29uZmlnKHtcclxuICBwbHVnaW5zOiBbXHJcbiAgICB2dWUoKSxcclxuICAgIHJlYWN0KCksXHJcbiAgICAvLyBcdTVGMDBcdTUzRDFcdTczQUZcdTU4ODNcdTRFMkRcdTk1RjRcdTRFRjZcdUZGMUFcdTRFQ0VcdTk4NzlcdTc2RUVcdTY4MzlcdTc2RUVcdTVGNTVcdTc2ODQgbW9kZWxzLyBcdTc2RUVcdTVGNTVcdTYzRDBcdTRGOUIgT05OWCBcdTZBMjFcdTU3OEJcdTY1ODdcdTRFRjZcclxuICAgIC8vIFx1NzUxRlx1NEVBN1x1NzNBRlx1NTg4M1x1OTAxQVx1OEZDNyBUYXVyaSBhc3NldFByb3RvY29sIFx1NEVDRSAkQVBQREFUQSBcdTYzRDBcdTRGOUJcclxuICAgIHtcclxuICAgICAgbmFtZTogJ3NlcnZlLW1vZGVscycsXHJcbiAgICAgIGNvbmZpZ3VyZVNlcnZlcihzZXJ2ZXIpIHtcclxuICAgICAgICBzZXJ2ZXIubWlkZGxld2FyZXMudXNlKCcvbW9kZWxzJywgKHJlcSwgcmVzLCBuZXh0KSA9PiB7XHJcbiAgICAgICAgICBjb25zdCBmaWxlUGF0aCA9IHBhdGguam9pbihfX2Rpcm5hbWUsICdtb2RlbHMnLCBkZWNvZGVVUklDb21wb25lbnQocmVxLnVybC5zbGljZSgxKSB8fCByZXEudXJsKSlcclxuICAgICAgICAgIGlmIChmcy5leGlzdHNTeW5jKGZpbGVQYXRoKSAmJiBmcy5zdGF0U3luYyhmaWxlUGF0aCkuaXNGaWxlKCkpIHtcclxuICAgICAgICAgICAgY29uc3QgZXh0ID0gcGF0aC5leHRuYW1lKGZpbGVQYXRoKS50b0xvd2VyQ2FzZSgpXHJcbiAgICAgICAgICAgIGNvbnN0IG1pbWVUeXBlcyA9IHsgJy5vbm54JzogJ2FwcGxpY2F0aW9uL29jdGV0LXN0cmVhbScsICcuYmluJzogJ2FwcGxpY2F0aW9uL29jdGV0LXN0cmVhbScgfVxyXG4gICAgICAgICAgICByZXMuc2V0SGVhZGVyKCdDb250ZW50LVR5cGUnLCBtaW1lVHlwZXNbZXh0XSB8fCAnYXBwbGljYXRpb24vb2N0ZXQtc3RyZWFtJylcclxuICAgICAgICAgICAgcmVzLnNldEhlYWRlcignQ29udGVudC1MZW5ndGgnLCBmcy5zdGF0U3luYyhmaWxlUGF0aCkuc2l6ZSlcclxuICAgICAgICAgICAgZnMuY3JlYXRlUmVhZFN0cmVhbShmaWxlUGF0aCkucGlwZShyZXMpXHJcbiAgICAgICAgICB9IGVsc2Uge1xyXG4gICAgICAgICAgICBuZXh0KClcclxuICAgICAgICAgIH1cclxuICAgICAgICB9KVxyXG4gICAgICB9XHJcbiAgICB9LFxyXG4gICAgLy8gb25ueHJ1bnRpbWUtd2ViIFdBU00gXHU2NTg3XHU0RUY2XHU0RTJEXHU5NUY0XHU0RUY2XHJcbiAgICAvLyBcdTYyRTZcdTYyMkEgL29ydC8gXHU4QkY3XHU2QzQyXHVGRjBDXHU3NkY0XHU2M0E1XHU0RUU1XHU2QjYzXHU3ODZFIE1JTUUgXHU3QzdCXHU1NzhCXHU2M0QwXHU0RjlCIC5tanMvLndhc20gXHU2NTg3XHU0RUY2XHJcbiAgICAvLyBcdTkwN0ZcdTUxNEQgVml0ZSBcdTVDMDYgLm1qcyBcdTVGNTNcdTRGNUNcdTZBMjFcdTU3NTdcdTVCRkNcdTUxNjVcdTU5MDRcdTc0MDZcdUZGMDgvcHVibGljIFx1NjU4N1x1NEVGNlx1NEUwRFx1NTE0MVx1OEJCOFx1ODhBQiBpbXBvcnRcdUZGMDlcclxuICAgIHtcclxuICAgICAgbmFtZTogJ3NlcnZlLW9ydC13YXNtJyxcclxuICAgICAgY29uZmlndXJlU2VydmVyKHNlcnZlcikge1xyXG4gICAgICAgIHNlcnZlci5taWRkbGV3YXJlcy51c2UoJy9vcnQnLCAocmVxLCByZXMsIG5leHQpID0+IHtcclxuICAgICAgICAgIGNvbnN0IGZpbGVuYW1lID0gZGVjb2RlVVJJQ29tcG9uZW50KHJlcS51cmwuc3BsaXQoJz8nKVswXS5zbGljZSgxKSB8fCByZXEudXJsKVxyXG4gICAgICAgICAgY29uc3QgZmlsZVBhdGggPSBwYXRoLmpvaW4oX19kaXJuYW1lLCAncHVibGljJywgJ29ydCcsIGZpbGVuYW1lKVxyXG4gICAgICAgICAgaWYgKGZzLmV4aXN0c1N5bmMoZmlsZVBhdGgpICYmIGZzLnN0YXRTeW5jKGZpbGVQYXRoKS5pc0ZpbGUoKSkge1xyXG4gICAgICAgICAgICBjb25zdCBleHQgPSBwYXRoLmV4dG5hbWUoZmlsZVBhdGgpLnRvTG93ZXJDYXNlKClcclxuICAgICAgICAgICAgY29uc3QgbWltZU1hcCA9IHtcclxuICAgICAgICAgICAgICAnLm1qcyc6ICdhcHBsaWNhdGlvbi9qYXZhc2NyaXB0JyxcclxuICAgICAgICAgICAgICAnLndhc20nOiAnYXBwbGljYXRpb24vd2FzbScsXHJcbiAgICAgICAgICAgICAgJy5qcyc6ICdhcHBsaWNhdGlvbi9qYXZhc2NyaXB0JyxcclxuICAgICAgICAgICAgfVxyXG4gICAgICAgICAgICBjb25zdCBtaW1lID0gbWltZU1hcFtleHRdIHx8ICdhcHBsaWNhdGlvbi9vY3RldC1zdHJlYW0nXHJcbiAgICAgICAgICAgIHJlcy5zZXRIZWFkZXIoJ0NvbnRlbnQtVHlwZScsIG1pbWUpXHJcbiAgICAgICAgICAgIHJlcy5zZXRIZWFkZXIoJ0NvbnRlbnQtTGVuZ3RoJywgZnMuc3RhdFN5bmMoZmlsZVBhdGgpLnNpemUpXHJcbiAgICAgICAgICAgIGZzLmNyZWF0ZVJlYWRTdHJlYW0oZmlsZVBhdGgpLnBpcGUocmVzKVxyXG4gICAgICAgICAgfSBlbHNlIHtcclxuICAgICAgICAgICAgbmV4dCgpXHJcbiAgICAgICAgICB9XHJcbiAgICAgICAgfSlcclxuICAgICAgfVxyXG4gICAgfVxyXG4gIF0sXHJcbiAgcmVzb2x2ZToge1xyXG4gICAgYWxpYXM6IHtcclxuICAgICAgJ0AnOiBwYXRoLnJlc29sdmUoX19kaXJuYW1lLCAnLi9zcmMnKSxcclxuICAgIH0sXHJcbiAgICAvLyBcdTY1MkZcdTYzMDFcdTRFQ0VcdTcyMzZcdTc2RUVcdTVGNTVcdTc2ODQgbm9kZV9tb2R1bGVzIFx1ODlFM1x1Njc5MFx1NkEyMVx1NTc1N1xyXG4gICAgbW9kdWxlczogW1xyXG4gICAgICBwYXRoLnJlc29sdmUoX19kaXJuYW1lLCAnLi4vbm9kZV9tb2R1bGVzJyksXHJcbiAgICAgICdub2RlX21vZHVsZXMnXHJcbiAgICBdXHJcbiAgfSxcclxuICBvcHRpbWl6ZURlcHM6IHtcclxuICAgIGluY2x1ZGU6IFsnQHhlbm92YS90cmFuc2Zvcm1lcnMnLCAnb25ueHJ1bnRpbWUtd2ViJ11cclxuICB9LFxyXG4gIC8vIFdvcmtlciBcdTkxNERcdTdGNkVcclxuICB3b3JrZXI6IHtcclxuICAgIGZvcm1hdDogJ2VzJ1xyXG4gIH0sXHJcbiAgc2VydmVyOiB7XHJcbiAgICBob3N0OiAnMC4wLjAuMCcsICAvLyBcdTUxNDFcdThCQjhcdTU5MTZcdTkwRThcdThCQkZcdTk1RUVcclxuICAgIHBvcnQ6IDUxODEsICAvLyBcdTRGRUVcdTY1MzlcdTRFM0E1MTgxXHU5MDdGXHU1MTREXHU3QUVGXHU1M0UzXHU1MUIyXHU3QTgxXHJcbiAgICBzdHJpY3RQb3J0OiBmYWxzZSwgIC8vIFx1N0FFRlx1NTNFM1x1ODhBQlx1NTM2MFx1NzUyOFx1NjVGNlx1ODFFQVx1NTJBOFx1OTAwOVx1NjJFOVx1NTE3Nlx1NEVENlx1N0FFRlx1NTNFM1xyXG4gICAgaGlzdG9yeUFwaUZhbGxiYWNrOiB0cnVlLFxyXG4gICAgcHJveHk6IHtcclxuICAgICAgJy9hcGknOiB7XHJcbiAgICAgICAgdGFyZ2V0OiBwcm9jZXNzLmVudi5WVUVfQVBQX0FQSV9CQVNFX1VSTCB8fCAnaHR0cDovL2xvY2FsaG9zdDo4MDgwJyxcclxuICAgICAgICBjaGFuZ2VPcmlnaW46IHRydWUsXHJcbiAgICAgICAgc2VjdXJlOiBmYWxzZSxcclxuICAgICAgICByZXdyaXRlOiAocGF0aCkgPT4gcGF0aC5yZXBsYWNlKC9eXFwvYXBpLywgJycpICAvLyBcdTc5RkJcdTk2NjQgL2FwaSBcdTUyNERcdTdGMDBcdUZGMENcdTU2RTBcdTRFM0FcdTU0MEVcdTdBRUZcdTRFMERcdTk3MDBcdTg5ODFcclxuICAgICAgfSxcclxuICAgICAgJy9pbmRleC9hcGknOiB7XHJcbiAgICAgICAgdGFyZ2V0OiAnaHR0cDovLzEyNy4wLjAuMTo4MDEnLFxyXG4gICAgICAgIGNoYW5nZU9yaWdpbjogdHJ1ZSxcclxuICAgICAgICBzZWN1cmU6IGZhbHNlXHJcbiAgICAgIH0sXHJcbiAgICAgICcvbGl2ZSc6IHtcclxuICAgICAgICB0YXJnZXQ6ICdodHRwOi8vMTI3LjAuMC4xOjgwMScsXHJcbiAgICAgICAgY2hhbmdlT3JpZ2luOiB0cnVlLFxyXG4gICAgICAgIHNlY3VyZTogZmFsc2VcclxuICAgICAgfSxcclxuICAgICAgJy93ZWJydGMnOiB7XHJcbiAgICAgICAgdGFyZ2V0OiBwcm9jZXNzLmVudi5WVUVfQVBQX1dTX0JBU0VfVVJMIHx8ICd3czovL2xvY2FsaG9zdDo4MDgwJyxcclxuICAgICAgICB3czogdHJ1ZSwgIC8vIFx1NTQyRlx1NzUyOCBXZWJTb2NrZXQgXHU0RUUzXHU3NDA2XHJcbiAgICAgICAgY2hhbmdlT3JpZ2luOiB0cnVlLFxyXG4gICAgICAgIHNlY3VyZTogZmFsc2VcclxuICAgICAgfSxcclxuICAgICAgJy9yZW1vdGUnOiB7XHJcbiAgICAgICAgdGFyZ2V0OiBwcm9jZXNzLmVudi5WVUVfQVBQX1dTX0JBU0VfVVJMIHx8ICd3czovL2xvY2FsaG9zdDo4MDgwJyxcclxuICAgICAgICB3czogdHJ1ZSwgIC8vIFx1NTQyRlx1NzUyOCBXZWJTb2NrZXQgXHU0RUUzXHU3NDA2XHJcbiAgICAgICAgY2hhbmdlT3JpZ2luOiB0cnVlLFxyXG4gICAgICAgIHNlY3VyZTogZmFsc2VcclxuICAgICAgfVxyXG4gICAgfVxyXG4gIH0sXHJcbiAgYnVpbGQ6IHtcclxuICAgIG91dERpcjogJ2Rpc3QnLFxyXG4gICAgYXNzZXRzRGlyOiAnYXNzZXRzJyxcclxuICAgIGVtcHR5T3V0RGlyOiB0cnVlLFxyXG4gICAgLy8gXHU5ODg0XHU2Nzg0XHU1RUZBXHU0RjlEXHU4RDU2XHJcbiAgICBjb21tb25qc09wdGlvbnM6IHtcclxuICAgICAgaW5jbHVkZTogWy9ub2RlX21vZHVsZXMvXVxyXG4gICAgfSxcclxuICAgIC8vIFx1NTg5RVx1NTkyNyBjaHVuayBcdTU5MjdcdTVDMEZcdThCNjZcdTU0NEFcdTk2MDhcdTUwM0NcdUZGMENcdTY1MkZcdTYzMDFcdTU5MjdcdTZBMjFcdTU3OEJcdTY1ODdcdTRFRjZcclxuICAgIGNodW5rU2l6ZVdhcm5pbmdMaW1pdDogMTAwMDAsXHJcbiAgfSxcclxufSlcclxuIl0sCiAgIm1hcHBpbmdzIjogIjtBQUF1UCxTQUFTLG9CQUFvQjtBQUNwUixPQUFPLFNBQVM7QUFDaEIsT0FBTyxXQUFXO0FBQ2xCLE9BQU8sVUFBVTtBQUNqQixPQUFPLFFBQVE7QUFKZixJQUFNLG1DQUFtQztBQU96QyxJQUFPLHNCQUFRLGFBQWE7QUFBQSxFQUMxQixTQUFTO0FBQUEsSUFDUCxJQUFJO0FBQUEsSUFDSixNQUFNO0FBQUE7QUFBQTtBQUFBLElBR047QUFBQSxNQUNFLE1BQU07QUFBQSxNQUNOLGdCQUFnQixRQUFRO0FBQ3RCLGVBQU8sWUFBWSxJQUFJLFdBQVcsQ0FBQyxLQUFLLEtBQUssU0FBUztBQUNwRCxnQkFBTSxXQUFXLEtBQUssS0FBSyxrQ0FBVyxVQUFVLG1CQUFtQixJQUFJLElBQUksTUFBTSxDQUFDLEtBQUssSUFBSSxHQUFHLENBQUM7QUFDL0YsY0FBSSxHQUFHLFdBQVcsUUFBUSxLQUFLLEdBQUcsU0FBUyxRQUFRLEVBQUUsT0FBTyxHQUFHO0FBQzdELGtCQUFNLE1BQU0sS0FBSyxRQUFRLFFBQVEsRUFBRSxZQUFZO0FBQy9DLGtCQUFNLFlBQVksRUFBRSxTQUFTLDRCQUE0QixRQUFRLDJCQUEyQjtBQUM1RixnQkFBSSxVQUFVLGdCQUFnQixVQUFVLEdBQUcsS0FBSywwQkFBMEI7QUFDMUUsZ0JBQUksVUFBVSxrQkFBa0IsR0FBRyxTQUFTLFFBQVEsRUFBRSxJQUFJO0FBQzFELGVBQUcsaUJBQWlCLFFBQVEsRUFBRSxLQUFLLEdBQUc7QUFBQSxVQUN4QyxPQUFPO0FBQ0wsaUJBQUs7QUFBQSxVQUNQO0FBQUEsUUFDRixDQUFDO0FBQUEsTUFDSDtBQUFBLElBQ0Y7QUFBQTtBQUFBO0FBQUE7QUFBQSxJQUlBO0FBQUEsTUFDRSxNQUFNO0FBQUEsTUFDTixnQkFBZ0IsUUFBUTtBQUN0QixlQUFPLFlBQVksSUFBSSxRQUFRLENBQUMsS0FBSyxLQUFLLFNBQVM7QUFDakQsZ0JBQU0sV0FBVyxtQkFBbUIsSUFBSSxJQUFJLE1BQU0sR0FBRyxFQUFFLENBQUMsRUFBRSxNQUFNLENBQUMsS0FBSyxJQUFJLEdBQUc7QUFDN0UsZ0JBQU0sV0FBVyxLQUFLLEtBQUssa0NBQVcsVUFBVSxPQUFPLFFBQVE7QUFDL0QsY0FBSSxHQUFHLFdBQVcsUUFBUSxLQUFLLEdBQUcsU0FBUyxRQUFRLEVBQUUsT0FBTyxHQUFHO0FBQzdELGtCQUFNLE1BQU0sS0FBSyxRQUFRLFFBQVEsRUFBRSxZQUFZO0FBQy9DLGtCQUFNLFVBQVU7QUFBQSxjQUNkLFFBQVE7QUFBQSxjQUNSLFNBQVM7QUFBQSxjQUNULE9BQU87QUFBQSxZQUNUO0FBQ0Esa0JBQU0sT0FBTyxRQUFRLEdBQUcsS0FBSztBQUM3QixnQkFBSSxVQUFVLGdCQUFnQixJQUFJO0FBQ2xDLGdCQUFJLFVBQVUsa0JBQWtCLEdBQUcsU0FBUyxRQUFRLEVBQUUsSUFBSTtBQUMxRCxlQUFHLGlCQUFpQixRQUFRLEVBQUUsS0FBSyxHQUFHO0FBQUEsVUFDeEMsT0FBTztBQUNMLGlCQUFLO0FBQUEsVUFDUDtBQUFBLFFBQ0YsQ0FBQztBQUFBLE1BQ0g7QUFBQSxJQUNGO0FBQUEsRUFDRjtBQUFBLEVBQ0EsU0FBUztBQUFBLElBQ1AsT0FBTztBQUFBLE1BQ0wsS0FBSyxLQUFLLFFBQVEsa0NBQVcsT0FBTztBQUFBLElBQ3RDO0FBQUE7QUFBQSxJQUVBLFNBQVM7QUFBQSxNQUNQLEtBQUssUUFBUSxrQ0FBVyxpQkFBaUI7QUFBQSxNQUN6QztBQUFBLElBQ0Y7QUFBQSxFQUNGO0FBQUEsRUFDQSxjQUFjO0FBQUEsSUFDWixTQUFTLENBQUMsd0JBQXdCLGlCQUFpQjtBQUFBLEVBQ3JEO0FBQUE7QUFBQSxFQUVBLFFBQVE7QUFBQSxJQUNOLFFBQVE7QUFBQSxFQUNWO0FBQUEsRUFDQSxRQUFRO0FBQUEsSUFDTixNQUFNO0FBQUE7QUFBQSxJQUNOLE1BQU07QUFBQTtBQUFBLElBQ04sWUFBWTtBQUFBO0FBQUEsSUFDWixvQkFBb0I7QUFBQSxJQUNwQixPQUFPO0FBQUEsTUFDTCxRQUFRO0FBQUEsUUFDTixRQUFRLFFBQVEsSUFBSSx3QkFBd0I7QUFBQSxRQUM1QyxjQUFjO0FBQUEsUUFDZCxRQUFRO0FBQUEsUUFDUixTQUFTLENBQUNBLFVBQVNBLE1BQUssUUFBUSxVQUFVLEVBQUU7QUFBQTtBQUFBLE1BQzlDO0FBQUEsTUFDQSxjQUFjO0FBQUEsUUFDWixRQUFRO0FBQUEsUUFDUixjQUFjO0FBQUEsUUFDZCxRQUFRO0FBQUEsTUFDVjtBQUFBLE1BQ0EsU0FBUztBQUFBLFFBQ1AsUUFBUTtBQUFBLFFBQ1IsY0FBYztBQUFBLFFBQ2QsUUFBUTtBQUFBLE1BQ1Y7QUFBQSxNQUNBLFdBQVc7QUFBQSxRQUNULFFBQVEsUUFBUSxJQUFJLHVCQUF1QjtBQUFBLFFBQzNDLElBQUk7QUFBQTtBQUFBLFFBQ0osY0FBYztBQUFBLFFBQ2QsUUFBUTtBQUFBLE1BQ1Y7QUFBQSxNQUNBLFdBQVc7QUFBQSxRQUNULFFBQVEsUUFBUSxJQUFJLHVCQUF1QjtBQUFBLFFBQzNDLElBQUk7QUFBQTtBQUFBLFFBQ0osY0FBYztBQUFBLFFBQ2QsUUFBUTtBQUFBLE1BQ1Y7QUFBQSxJQUNGO0FBQUEsRUFDRjtBQUFBLEVBQ0EsT0FBTztBQUFBLElBQ0wsUUFBUTtBQUFBLElBQ1IsV0FBVztBQUFBLElBQ1gsYUFBYTtBQUFBO0FBQUEsSUFFYixpQkFBaUI7QUFBQSxNQUNmLFNBQVMsQ0FBQyxjQUFjO0FBQUEsSUFDMUI7QUFBQTtBQUFBLElBRUEsdUJBQXVCO0FBQUEsRUFDekI7QUFDRixDQUFDOyIsCiAgIm5hbWVzIjogWyJwYXRoIl0KfQo=
