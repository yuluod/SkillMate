import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // 避免 Vite 监听两个 Rust 工程的产物，尤其是 Windows 编译时锁定的文件。
      ignored: /(?:src-tauri|crates[\\/]skillmate-core)[\\/]target[\\/]/
    }
  }
});
