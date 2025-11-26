import "./style.css";
import { invoke } from "@tauri-apps/api/core";

const app = document.querySelector("#app") as HTMLDivElement;
const title = document.createElement("h1");
title.textContent = "企微挂机助手";

const hookLabel = document.createElement("p");
hookLabel.className = "hook-label";

const list = document.createElement("div");
list.className = "process-list";

const errorBox = document.createElement("pre");
errorBox.className = "error-box";

app.append(title, hookLabel, list, errorBox);

async function refresh() {
  try {
    const data = await invoke("get_status");
    hookLabel.textContent = data.hookUrl ? `hook 直达：${data.hookUrl}` : "正在读取 hook...";
    list.innerHTML = "";
    data.processes.forEach((proc: any) => {
      const row = document.createElement("div");
      row.className = "process-row";
      row.textContent = `${proc.name}: ${proc.running ? "运行中" : "已退出"}` + (proc.exitCode !== null ? ` (exit=${proc.exitCode})` : "");
      list.appendChild(row);
    });
    errorBox.textContent = data.errors || "";
  } catch (error) {
    hookLabel.textContent = "读取状态失败";
    errorBox.textContent = String(error);
  }
}

refresh();
setInterval(refresh, 2000);
