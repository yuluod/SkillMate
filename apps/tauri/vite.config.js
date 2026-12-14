import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // 两个桌面客户端独立开发，忽略 NSH 工程和 Rust 编译产物。
      ignored: /(?:apps[\\/]nsh|(?:src-tauri|crates[\\/]skillmate-core)[\\/]target)[\\/]/
    }
  }
});
