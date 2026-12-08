import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vite'

// The Studio server (Rust, RustNX). Override with STUDIO_URL=http://127.0.0.1:3100
const target = process.env.STUDIO_URL ?? 'http://127.0.0.1:3000'

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  build: {
    outDir: '../server/dist',
    emptyOutDir: true,
  },
  server: {
    proxy: { '/api': { target, changeOrigin: false } },
  },
})
