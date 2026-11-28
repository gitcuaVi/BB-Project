import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

const contractsDir = fileURLToPath(new URL("../../contracts", import.meta.url));
const contractsTsSrc = fileURLToPath(new URL("../../packages/contracts-ts/src", import.meta.url));
const packagesDir = fileURLToPath(new URL("../../packages", import.meta.url));

export default defineConfig({
  plugins: [react()],
  // Local API phục vụ overlay tại /overlay/.
  base: "./",
  resolve: {
    alias: [
      { find: "@contracts", replacement: contractsDir },
      { find: /^@live-quiz-studio\/contracts-ts\/validators\/(.*)$/, replacement: `${contractsTsSrc}/generated/validators/$1` },
      { find: /^@live-quiz-studio\/contracts-ts\/parse$/, replacement: `${contractsTsSrc}/parse.ts` },
      { find: /^@live-quiz-studio\/contracts-ts$/, replacement: `${contractsTsSrc}/index.ts` },
    ],
  },
  server: {
    // Schema JSON được import trực tiếp từ contracts/ (nguồn thật), nằm ngoài root của app.
    fs: { allow: [".", contractsDir, packagesDir] },
  },
  build: {
    target: "es2022",
    sourcemap: true,
    rolldownOptions: {
      input: {
        overlay: fileURLToPath(new URL("./index.html", import.meta.url)),
        diagnostics: fileURLToPath(new URL("./obs-diagnostics.html", import.meta.url)),
      },
    },
  },
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.{ts,tsx}"],
  },
});
