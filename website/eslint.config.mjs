import { defineConfig, globalIgnores } from "eslint/config";
import nextVitals from "eslint-config-next/core-web-vitals";
import nextTs from "eslint-config-next/typescript";

/**
 * Config flat untuk Next 16. Dua preset dipakai apa adanya supaya aturan
 * core-web-vitals dan TypeScript tetap sinkron dengan versi Next yang terpasang.
 */
export default defineConfig([
  ...nextVitals,
  ...nextTs,
  globalIgnores([".next/**", "out/**", "node_modules/**", "next-env.d.ts"]),
]);
