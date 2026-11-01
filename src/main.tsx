import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { useConfig } from "./store/config";
import "./styles/index.css";

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);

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
