import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

// The JavaScript engine of Safari 16.4 returns wrong values from functions that are made with `call.bind(…)` once they
// have run about a thousand times. pdf.js brings core-js, which makes many of them unless it is told not to.
const NATIVE_BIND = "module.exports = !fails(function () {\n  // eslint-disable-next-line es/no-function-prototype-bind";
const withoutBind = (): Plugin => ({
  name: "without-bind",
  transform(code, id) {
    if (!/pdfjs-dist\/legacy\/build\/pdf(\.worker)?\.mjs$/.test(id)) return;
    if (!code.includes(NATIVE_BIND)) this.error("pdf.js has changed: look for another way to keep core-js from using bind");
    return { code: code.replace(NATIVE_BIND, NATIVE_BIND.replace("!fails", "false && !fails")), map: null };
  },
});

export default defineConfig({
  plugins: [react(), withoutBind()],
  // A test reads the styles.
  test: { css: true },
  // pdf.js starts its worker as a module.
  worker: { format: "es", plugins: () => [withoutBind()] },
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // The web view of macOS 13.3 is that of Safari 16.4.
  build: { target: ["es2022", "safari16.4"], cssTarget: ["chrome123", "safari16.4"] },
});
