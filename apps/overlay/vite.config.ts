import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

const contractsDir = fileURLToPath(new URL("../../contracts", import.meta.url));

export default defineConfig({
  plugins: [react()],
  // Local API phục vụ overlay tại /overlay/.
  base: "./",
  resolve: {
    alias: { "@contracts": contractsDir },
  },
  server: {
    // Schema JSON được import trực tiếp từ contracts/ (nguồn thật), nằm ngoài root của app.
    fs: { allow: [".", contractsDir] },
  },
  build: {
    target: "es2022",
    sourcemap: true,
  },
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.{ts,tsx}"],
  },
});
