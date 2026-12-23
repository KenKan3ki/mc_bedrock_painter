import { defineConfig } from "vite";

// Tauri serves the built files; during `tauri dev` it opens this dev server instead.
// Three pages: the map (index.html), the structure editor window (structure.html) and the
// 3D view's window (view3d.html).
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // The structure editor's block tables travel inside its page as a gzipped file.
  assetsInclude: ["**/*.gz"],
  // three.js alone is about 530 kB; it loads only when the 3D view opens.
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    chunkSizeWarningLimit: 1500,
    assetsInlineLimit: 100_000_000,
    rollupOptions: { input: { main: "index.html", structures: "structure.html", view3d: "view3d.html" } },
  },
});
