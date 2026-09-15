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
          header: "#181825",
          surface: "#11111b",
        },
        accent: {
          blue: "#89b4fa",
          green: "#a6e3a1",
          red: "#f38ba8",
          yellow: "#f9e2af",
          purple: "#cba6f7",
          teal: "#94e2d5",
          peach: "#fab387",
        },
        text: {
          primary: "#cdd6f4",
          secondary: "#a6adc8",
          muted: "#6c7086",
        },
      },
      fontFamily: {
        mono: ["JetBrains Mono", "Fira Code", "monospace"],
      },
    },
  },
  plugins: [],
} satisfies Config;
