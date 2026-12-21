import { createApp } from "vue";
import { invoke, isTauri } from "@tauri-apps/api/core";
import App from "./App.vue";
import { buildInfo, type BuildInfo } from "./buildInfo";
import "./style.css";

async function start() {
  const info = isTauri()
    ? await invoke<BuildInfo>("build_info")
    : { releaseVersion: null, googleCalendar: true };
  createApp(App).provide(buildInfo, info).mount("#app");
}

start().catch((error) => {
  console.error("Launchpad startup failed", error);
  document.getElementById("app")!.textContent =
    "Launchpad could not start. Reopen the app to try again.";
});
