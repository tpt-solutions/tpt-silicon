import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        panel: {
          bg: "#1e1e2e",
          border: "#313244",
          hover: "#45475a",
          active: "#585b70",
        },
      },
    },
  },
  plugins: [],
} satisfies Config;
