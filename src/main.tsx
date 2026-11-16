import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { isTauri } from "./lib/events";
import { SelectionPanel } from "./pages/SelectionPanel";
import { useConfig } from "./store/config";
import "./styles/index.css";

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);

// 划词浮层是独立 webview（label = "selection"）：只渲染极简面板，不加载工作台配置
const panelMode = isTauri() && getCurrentWindow().label === "selection";

if (panelMode) {
  // 浮层窗口是透明的，圆角外要露出桌面；固定暗色不跟随工作台主题
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
  root.render(
    <React.StrictMode>
      <SelectionPanel />
    </React.StrictMode>,
  );
} else {
  // 先把配置读回来、把主题打到 <html> 上，再渲染，避免首帧主题错位
  void useConfig
    .getState()
    .load()
    .finally(() => {
      root.render(
        <React.StrictMode>
          <App />
        </React.StrictMode>,
      );
    });
}
