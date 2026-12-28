import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // Older targets have `light-dark()` worked out once for the whole window. White pages in a dark window would then get dark colours.
  build: { target: "es2022", cssTarget: ["chrome123", "safari17.5"] },
});
