import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { applyPalette } from "./features/ui/themes";
import "./index.css";

applyPalette();
const mac = navigator.userAgent.includes("Mac");
if (mac) document.documentElement.dataset.platform = "mac";

const queryClient = new QueryClient();
const root = document.getElementById("root");
if (!root) throw new Error("index.html is missing #root");

createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      {/* With no title bar of its own, the top strip is what drags the window. */}
      {mac && <div data-tauri-drag-region className="fixed inset-x-0 top-0 z-30 h-6" />}
      <App />
    </QueryClientProvider>
  </StrictMode>,
);
