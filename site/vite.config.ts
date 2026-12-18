import { fileURLToPath } from "node:url";
import { defineConfig, normalizePath } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const site = fileURLToPath(new URL(".", import.meta.url));
const docs = normalizePath(fileURLToPath(new URL("../docs", import.meta.url)));

export default defineConfig({
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "pages-assets-in-dev",
      configureServer(server) {
        server.middlewares.use((request, _response, next) => {
          if (request.url?.startsWith("/assets/")) request.url = "/@fs/" + docs + request.url;
          next();
        });
      },
    },
  ],
  base: "./",
  publicDir: false,
  server: { fs: { allow: [site, docs] } },
  build: { outDir: "../docs", emptyOutDir: false, assetsDir: "web" },
});
