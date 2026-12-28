import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  server: {
    // L'interface et l'API partagent ainsi la même origine : pas de CORS à gérer.
    proxy: {
      "/api": {
        target: "http://127.0.0.1:3000",
        rewrite: (chemin) => chemin.replace(/^\/api/, ""),
      },
    },
  },
  test: {
    environment: "jsdom",
    // Fuseau fixe, en avance sur UTC, pour vérifier que la date du jour est bien locale.
    env: { TZ: "Europe/Paris" },
  },
});
