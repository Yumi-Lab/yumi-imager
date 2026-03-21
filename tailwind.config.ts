import type { Config } from "tailwindcss";
import defaultTheme from "tailwindcss/defaultTheme";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      fontFamily: {
        sans: ["Inter", ...defaultTheme.fontFamily.sans],
      },
      colors: {
        yumi: {
          bg: "#0A0A0F",
          surface: "#12121A",
          elevated: "#1A1A26",
          border: "#2A2A3A",
          primary: "#FF6B35",
          accent: "#10B981",
          danger: "#EF4444",
          text: "#E8E8ED",
          muted: "#6B6B80",
          glow: "rgba(255, 107, 53, 0.15)",
        },
      },
      borderRadius: {
        card: "16px",
        button: "12px",
      },
      boxShadow: {
        card: "0 4px 24px rgba(0, 0, 0, 0.3)",
        "card-hover": "0 8px 40px rgba(0, 0, 0, 0.4)",
        glow: "0 0 20px rgba(255, 107, 53, 0.15)",
        "glow-strong": "0 0 40px rgba(255, 107, 53, 0.3)",
      },
      backdropBlur: {
        glass: "16px",
      },
      animation: {
        shimmer: "shimmer 2s linear infinite",
        float: "float 3s ease-in-out infinite",
        "glow-pulse": "glow-pulse 2s ease-in-out infinite",
        "fade-in": "fade-in 0.3s ease-out",
        "slide-up": "slide-up 0.3s ease-out",
        shake: "shake 0.5s ease-in-out",
        "slide-down": "slide-down 0.3s ease-out",
        "dash-rotate": "dash-rotate 12s linear infinite",
        "check-scale": "check-scale 0.4s ease-out",
        "particle-burst": "particle-burst 0.8s ease-out forwards",
      },
      keyframes: {
        shimmer: {
          "0%": { transform: "translateX(-100%)" },
          "100%": { transform: "translateX(100%)" },
        },
        float: {
          "0%, 100%": { transform: "translateY(0)" },
          "50%": { transform: "translateY(-6px)" },
        },
        "glow-pulse": {
          "0%, 100%": { boxShadow: "0 0 20px rgba(255, 107, 53, 0.15)" },
          "50%": { boxShadow: "0 0 40px rgba(255, 107, 53, 0.3)" },
        },
        "fade-in": {
          "0%": { opacity: "0" },
          "100%": { opacity: "1" },
        },
        "slide-up": {
          "0%": { opacity: "0", transform: "translateY(12px)" },
          "100%": { opacity: "1", transform: "translateY(0)" },
        },
        "slide-down": {
          "0%": { opacity: "0", transform: "translateY(-12px)" },
          "100%": { opacity: "1", transform: "translateY(0)" },
        },
        shake: {
          "0%, 100%": { transform: "translateX(0)" },
          "20%": { transform: "translateX(-4px)" },
          "40%": { transform: "translateX(4px)" },
          "60%": { transform: "translateX(-4px)" },
          "80%": { transform: "translateX(4px)" },
        },
        "dash-rotate": {
          "0%": { strokeDashoffset: "0" },
          "100%": { strokeDashoffset: "-200" },
        },
        "check-scale": {
          "0%": { transform: "scale(0)", opacity: "0" },
          "60%": { transform: "scale(1.2)" },
          "100%": { transform: "scale(1)", opacity: "1" },
        },
        "particle-burst": {
          "0%": { transform: "translate(0, 0) scale(1)", opacity: "1" },
          "100%": { transform: "var(--particle-end)", opacity: "0" },
        },
      },
    },
  },
  plugins: [],
} satisfies Config;
